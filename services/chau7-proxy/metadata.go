package main

import (
	"bytes"
	"encoding/json"
	"strings"
)

// RequestMetadata contains metadata extracted from the request
type RequestMetadata struct {
	Model        string
	MessageCount int
	MaxTokens    int
}

// ResponseMetadata contains metadata extracted from the response
type ResponseMetadata struct {
	CacheCreationReported    bool
	CacheReadReported        bool
	Model                    string
	InputTokens              int
	OutputTokens             int
	CacheCreationInputTokens int
	CacheReadInputTokens     int
	ReasoningOutputTokens    int
	FinishReason             string
}

// ExtractRequestMetadata extracts metadata from a request body
func ExtractRequestMetadata(provider Provider, body []byte) RequestMetadata {
	switch provider {
	case ProviderAnthropic:
		return extractAnthropicRequest(body)
	case ProviderOpenAI:
		return extractOpenAIRequest(body)
	case ProviderGemini:
		return extractGeminiRequest(body)
	default:
		return RequestMetadata{}
	}
}

// ExtractResponseMetadata extracts metadata from a response body
// For streaming responses, this should be called on the final accumulated response
func ExtractResponseMetadata(provider Provider, body []byte) ResponseMetadata {
	switch provider {
	case ProviderAnthropic:
		return extractAnthropicResponse(body)
	case ProviderOpenAI:
		return extractOpenAIResponse(body)
	case ProviderGemini:
		return extractGeminiResponse(body)
	default:
		return ResponseMetadata{}
	}
}

// json.Unmarshal validates syntax before decoding. Request accounting only
// needs the number of array entries, including primitives and multipart items.
type countedItem struct{}

func (*countedItem) UnmarshalJSON([]byte) error { return nil }

// Anthropic request/response parsing
// Reference: https://docs.anthropic.com/en/api/messages

type anthropicRequest struct {
	Model     string        `json:"model"`
	Messages  []countedItem `json:"messages"`
	MaxTokens int           `json:"max_tokens"`
}

type anthropicResponse struct {
	Model      string         `json:"model"`
	Usage      anthropicUsage `json:"usage"`
	StopReason string         `json:"stop_reason"`
}

type anthropicUsage struct {
	InputTokens              int  `json:"input_tokens"`
	OutputTokens             int  `json:"output_tokens"`
	CacheCreationInputTokens *int `json:"cache_creation_input_tokens"`
	CacheReadInputTokens     *int `json:"cache_read_input_tokens"`
}

func extractAnthropicRequest(body []byte) RequestMetadata {
	var req anthropicRequest
	if err := json.Unmarshal(body, &req); err != nil {
		return RequestMetadata{}
	}
	return RequestMetadata{
		Model:        req.Model,
		MessageCount: len(req.Messages),
		MaxTokens:    req.MaxTokens,
	}
}

func extractAnthropicResponse(body []byte) ResponseMetadata {
	var resp anthropicResponse
	if err := json.Unmarshal(body, &resp); err != nil {
		return ResponseMetadata{}
	}
	return ResponseMetadata{
		Model:                    resp.Model,
		InputTokens:              resp.Usage.InputTokens,
		OutputTokens:             resp.Usage.OutputTokens,
		CacheCreationInputTokens: counterValue(resp.Usage.CacheCreationInputTokens),
		CacheCreationReported:    resp.Usage.CacheCreationInputTokens != nil,
		CacheReadInputTokens:     counterValue(resp.Usage.CacheReadInputTokens),
		CacheReadReported:        resp.Usage.CacheReadInputTokens != nil,
		FinishReason:             resp.StopReason,
	}
}

// OpenAI request/response parsing
// Reference: https://platform.openai.com/docs/api-reference/chat

type openAIRequest struct {
	Model           string          `json:"model"`
	Messages        []countedItem   `json:"messages"`
	Input           json.RawMessage `json:"input"`
	MaxTokens       int             `json:"max_tokens"`
	MaxOutputTokens int             `json:"max_output_tokens"`
}

type openAIResponse struct {
	Model    string          `json:"model"`
	Usage    openAIUsage     `json:"usage"`
	Choices  []openAIChoice  `json:"choices"`
	Status   string          `json:"status"`
	Response *openAIResponse `json:"response"`
}

type openAIUsage struct {
	PromptTokens        int                      `json:"prompt_tokens"`
	CompletionTokens    int                      `json:"completion_tokens"`
	InputTokens         int                      `json:"input_tokens"`
	OutputTokens        int                      `json:"output_tokens"`
	PromptTokensDetails *openAIPromptDetails     `json:"prompt_tokens_details"`
	CompletionDetails   *openAICompletionDetails `json:"completion_tokens_details"`
	InputTokensDetails  *openAIPromptDetails     `json:"input_tokens_details"`
	OutputTokensDetails *openAICompletionDetails `json:"output_tokens_details"`
}

type openAIPromptDetails struct {
	CachedTokens *int `json:"cached_tokens"`
}

type openAICompletionDetails struct {
	ReasoningTokens int `json:"reasoning_tokens"`
}

type openAIChoice struct {
	FinishReason string `json:"finish_reason"`
}

func extractOpenAIRequest(body []byte) RequestMetadata {
	var req openAIRequest
	if err := json.Unmarshal(body, &req); err != nil {
		return RequestMetadata{}
	}
	messageCount := len(req.Messages)
	if messageCount == 0 && len(req.Input) > 0 && string(req.Input) != "null" {
		var inputs []countedItem
		if json.Unmarshal(req.Input, &inputs) == nil {
			messageCount = len(inputs)
		} else {
			messageCount = 1
		}
	}
	maxTokens := req.MaxTokens
	if maxTokens == 0 {
		maxTokens = req.MaxOutputTokens
	}
	return RequestMetadata{
		Model:        req.Model,
		MessageCount: messageCount,
		MaxTokens:    maxTokens,
	}
}

func extractOpenAIResponse(body []byte) ResponseMetadata {
	var resp openAIResponse
	if err := json.Unmarshal(body, &resp); err != nil {
		return ResponseMetadata{}
	}
	return openAIResponseMetadata(resp.payload())
}

func (resp openAIResponse) payload() openAIResponse {
	if resp.Response != nil {
		return *resp.Response
	}
	return resp
}

func openAIResponseMetadata(resp openAIResponse) ResponseMetadata {
	finishReason := ""
	if len(resp.Choices) > 0 {
		finishReason = resp.Choices[0].FinishReason
	} else if resp.Status != "" {
		finishReason = resp.Status
	}

	meta := ResponseMetadata{
		Model:        resp.Model,
		InputTokens:  firstPositive(resp.Usage.InputTokens, resp.Usage.PromptTokens),
		OutputTokens: firstPositive(resp.Usage.OutputTokens, resp.Usage.CompletionTokens),
		FinishReason: finishReason,
	}
	if d := firstNonNil(resp.Usage.InputTokensDetails, resp.Usage.PromptTokensDetails); d != nil {
		meta.CacheReadInputTokens = counterValue(d.CachedTokens)
		meta.CacheReadReported = d.CachedTokens != nil
	}
	if d := firstNonNil(resp.Usage.OutputTokensDetails, resp.Usage.CompletionDetails); d != nil {
		meta.ReasoningOutputTokens = d.ReasoningTokens
	}
	return meta
}

func firstPositive(values ...int) int {
	for _, value := range values {
		if value > 0 {
			return value
		}
	}
	return 0
}

func firstNonNil[T any](values ...*T) *T {
	for _, value := range values {
		if value != nil {
			return value
		}
	}
	return nil
}

func mergeResponseMetadata(target *ResponseMetadata, update ResponseMetadata) {
	if update.Model != "" {
		target.Model = update.Model
	}
	if update.InputTokens > 0 {
		target.InputTokens = update.InputTokens
	}
	if update.OutputTokens > 0 {
		target.OutputTokens = update.OutputTokens
	}
	if update.CacheCreationReported {
		target.CacheCreationReported = true
		target.CacheCreationInputTokens = update.CacheCreationInputTokens
	}
	if update.CacheReadReported {
		target.CacheReadReported = true
		target.CacheReadInputTokens = update.CacheReadInputTokens
	}
	if update.ReasoningOutputTokens > 0 {
		target.ReasoningOutputTokens = update.ReasoningOutputTokens
	}
	if update.FinishReason != "" {
		target.FinishReason = update.FinishReason
	}
}

// Gemini request/response parsing
// Reference: https://ai.google.dev/api/generate-content

type geminiRequest struct {
	Contents         []countedItem           `json:"contents"`
	GenerationConfig *geminiGenerationConfig `json:"generationConfig"`
}

type geminiGenerationConfig struct {
	MaxOutputTokens int `json:"maxOutputTokens"`
}

type geminiResponse struct {
	Candidates    []geminiCandidate `json:"candidates"`
	UsageMetadata geminiUsage       `json:"usageMetadata"`
	ModelVersion  string            `json:"modelVersion"`
}

type geminiCandidate struct {
	FinishReason string `json:"finishReason"`
}

type geminiUsage struct {
	PromptTokenCount        int  `json:"promptTokenCount"`
	CandidatesTokenCount    int  `json:"candidatesTokenCount"`
	TotalTokenCount         int  `json:"totalTokenCount"`
	CachedContentTokenCount *int `json:"cachedContentTokenCount"`
}

func extractGeminiRequest(body []byte) RequestMetadata {
	var req geminiRequest
	if err := json.Unmarshal(body, &req); err != nil {
		return RequestMetadata{}
	}

	maxTokens := 0
	if req.GenerationConfig != nil {
		maxTokens = req.GenerationConfig.MaxOutputTokens
	}

	return RequestMetadata{
		Model:        "", // Gemini model is in the URL path
		MessageCount: len(req.Contents),
		MaxTokens:    maxTokens,
	}
}

func extractGeminiResponse(body []byte) ResponseMetadata {
	var resp geminiResponse
	if err := json.Unmarshal(body, &resp); err != nil {
		return ResponseMetadata{}
	}

	finishReason := ""
	if len(resp.Candidates) > 0 {
		finishReason = resp.Candidates[0].FinishReason
	}

	return ResponseMetadata{
		Model:                resp.ModelVersion,
		InputTokens:          resp.UsageMetadata.PromptTokenCount,
		OutputTokens:         resp.UsageMetadata.CandidatesTokenCount,
		CacheReadInputTokens: counterValue(resp.UsageMetadata.CachedContentTokenCount),
		CacheReadReported:    resp.UsageMetadata.CachedContentTokenCount != nil,
		FinishReason:         finishReason,
	}
}

// ExtractModelFromPath extracts the model name from a Gemini API path
// e.g., /v1beta/models/gemini-pro:generateContent -> gemini-pro
func ExtractModelFromPath(path string) string {
	// Find "models/" in the path
	idx := strings.Index(path, "models/")
	if idx == -1 {
		return ""
	}

	// Extract the part after "models/"
	rest := path[idx+7:]

	// Find the end (either ":" or "/" or end of string)
	for i, c := range rest {
		if c == ':' || c == '/' {
			return rest[:i]
		}
	}

	return rest
}

// ParseStreamingChunks parses SSE streaming response to extract usage metadata.
// Providers embed usage info differently in streaming:
//   - Anthropic: message_start has model + input_tokens; message_delta has output_tokens
//   - OpenAI: final chunk has usage (prompt_tokens, completion_tokens) if stream_options.include_usage
//   - Gemini: usageMetadata appears in the final chunk
func ParseStreamingChunks(provider Provider, chunks []byte) ResponseMetadata {
	observer := streamingMetadataObserver{provider: provider}
	_, _ = observer.Write(chunks)
	return observer.finish()
}

// Anthropic accounting fields start with M (model or message) or U (usage).
// Treat escaped initials and either case as candidates, then let encoding/json
// decide. False positives only cost a decode, including keys nested in text.
func mayHaveAnthropicUsage(data []byte) bool {
	for {
		quote := bytes.IndexByte(data, '"')
		if quote < 0 || quote+1 == len(data) {
			return false
		}
		data = data[quote+1:]
		switch data[0] {
		case 'm', 'M', 'u', 'U', '\\':
			return true
		}
	}
}

// Each complete SSE data line updates the same cumulative accounting projection.
func mergeStreamingData(provider Provider, data []byte, result *ResponseMetadata) {
	switch provider {
	case ProviderAnthropic:
		// Anthropic streams as typed events:
		//   message_start → { message: { model, usage: { input_tokens, cache_* } } }
		//   content_block_delta → { delta: { text } }  (no usage)
		//   message_delta → { usage: { output_tokens } }
		if !mayHaveAnthropicUsage(data) {
			return
		}
		var envelope struct {
			Type    string `json:"type"`
			Model   string `json:"model"`
			Message struct {
				Model string         `json:"model"`
				Usage anthropicUsage `json:"usage"`
			} `json:"message"`
			Usage anthropicUsage `json:"usage"`
		}
		if err := json.Unmarshal(data, &envelope); err != nil {
			return
		}
		if envelope.Model != "" {
			result.Model = envelope.Model
		}
		if envelope.Message.Model != "" {
			result.Model = envelope.Message.Model
		}
		// Usage fields are cumulative in Anthropic events. Accept them
		// wherever present so SSE-compatible gateways that omit or rewrite
		// the event type cannot erase otherwise authoritative accounting.
		for _, usage := range []anthropicUsage{envelope.Message.Usage, envelope.Usage} {
			if usage.InputTokens > 0 {
				result.InputTokens = usage.InputTokens
			}
			if usage.CacheCreationInputTokens != nil {
				result.CacheCreationReported = true
				result.CacheCreationInputTokens = *usage.CacheCreationInputTokens
			}
			if usage.CacheReadInputTokens != nil {
				result.CacheReadReported = true
				result.CacheReadInputTokens = *usage.CacheReadInputTokens
			}
		}
		if envelope.Usage.OutputTokens > 0 {
			result.OutputTokens = envelope.Usage.OutputTokens
		}

	case ProviderOpenAI:
		// OpenAI puts usage in the final chunk (when stream_options.include_usage is set),
		// or the model in every chunk. Scan all chunks, keep the last non-zero values.
		var chunk openAIResponse
		if err := json.Unmarshal(data, &chunk); err != nil {
			return
		}
		mergeResponseMetadata(result, openAIResponseMetadata(chunk.payload()))

	case ProviderGemini:
		// Gemini non-streaming only (streaming detected by path, not here).
		// If called, fall back to full-response parser on last chunk.
		meta := extractGeminiResponse(data)
		if meta.InputTokens > 0 || meta.OutputTokens > 0 {
			*result = meta
		}
	}
}

func counterValue(value *int) int {
	if value == nil {
		return 0
	}
	return *value
}
