package main

import (
	"bytes"
	"net/http"
	"strings"
)

// Provider represents an LLM API provider
type Provider string

const (
	ProviderAnthropic Provider = "anthropic"
	ProviderOpenAI    Provider = "openai"
	ProviderGemini    Provider = "gemini"
	ProviderUnknown   Provider = "unknown"
)

// ProviderConfig holds the routing configuration for each provider
type ProviderConfig struct {
	BaseURL     string
	ContentType string
}

// ProviderConfigs maps providers to their configurations
var ProviderConfigs = map[Provider]ProviderConfig{
	ProviderAnthropic: {
		BaseURL:     "https://api.anthropic.com",
		ContentType: "application/json",
	},
	ProviderOpenAI: {
		BaseURL:     "https://api.openai.com",
		ContentType: "application/json",
	},
	ProviderGemini: {
		BaseURL:     "https://generativelanguage.googleapis.com",
		ContentType: "application/json",
	},
}

func isAnthropicPath(path string) bool {
	return strings.HasPrefix(path, "/v1/messages") || strings.HasPrefix(path, "/v1/complete")
}

func isGeminiGeneration(path string) bool {
	return strings.Contains(path, "generateContent") || strings.Contains(path, "streamGenerateContent")
}

func isOpenAIPath(path string) bool {
	path = strings.TrimPrefix(path, "/v1")
	return strings.HasPrefix(path, "/chat/completions") ||
		strings.HasPrefix(path, "/completions") ||
		strings.HasPrefix(path, "/embeddings") ||
		strings.HasPrefix(path, "/responses")
}

// IsTokenBillableEndpoint reports whether a path returns model output that
// costs tokens, and may therefore be estimated when a provider omits usage
// from an otherwise successful response.
//
// Estimation used to run on every 200. That silently wrecked cost analytics:
// /v1/models is a catalog listing with no model field and no usage, but Codex
// polls it every few seconds and its ~360 KB body estimated to ~90k output
// tokens per call — 99.8% of all recorded output tokens and most of the
// reported spend.
//
// This is an allowlist rather than a denylist of known-free routes, so it fails
// closed: an endpoint nobody has classified yet records no usage instead of
// inventing some. Genuine completion endpoints report real usage anyway, so the
// estimator only ever covered the fallback case.
func IsTokenBillableEndpoint(provider Provider, path string) bool {
	// Token counting prices nothing — it returns a count, not a completion.
	if strings.HasSuffix(path, "/count_tokens") || strings.Contains(path, "countTokens") {
		return false
	}

	switch provider {
	case ProviderAnthropic:
		return isAnthropicPath(path)
	case ProviderOpenAI:
		return isOpenAIPath(path)
	case ProviderGemini:
		return isGeminiGeneration(path)
	default:
		return false
	}
}

// DetectProvider prioritizes recognized paths over header hints.
func DetectProvider(r *http.Request) Provider {
	path := r.URL.Path
	switch {
	case isAnthropicPath(path):
		return ProviderAnthropic
	case isOpenAIPath(path):
		return ProviderOpenAI
	case strings.Contains(path, "/models/") && (isGeminiGeneration(path) || strings.Contains(path, "countTokens")):
		return ProviderGemini
	case r.Header.Get("X-Api-Key") != "" && r.Header.Get("Anthropic-Version") != "":
		return ProviderAnthropic
	case r.Header.Get("X-Goog-Api-Key") != "":
		return ProviderGemini
	default:
		return ProviderOpenAI
	}
}

// GetUpstreamURL constructs the full upstream URL for a request.
// For OpenAI, it detects subscription (ChatGPT OAuth) vs API-key auth
// and routes to the correct backend.
func GetUpstreamURL(provider Provider, r *http.Request) string {
	cfg, ok := ProviderConfigs[provider]
	if !ok {
		cfg = ProviderConfigs[ProviderOpenAI]
	}

	path := r.URL.Path

	base := cfg.BaseURL
	if provider == ProviderOpenAI {
		if isSubscriptionAuth(r) {
			base = "https://chatgpt.com/backend-api/codex"
			path = strings.TrimPrefix(path, "/v1")
		} else if !strings.HasPrefix(path, "/v1/") {
			path = "/v1" + path
		}
	}
	if r.URL.RawQuery != "" {
		return base + path + "?" + r.URL.RawQuery
	}
	return base + path
}

// Subscription tokens are opaque. Only the sk- prefix identifies API keys.
func isSubscriptionAuth(r *http.Request) bool {
	token, bearer := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
	return bearer && !strings.HasPrefix(token, "sk-")
}

// IsStreamingRequest checks if the request expects a streaming response
func IsStreamingRequest(provider Provider, body []byte) bool {
	if provider != ProviderAnthropic && provider != ProviderOpenAI {
		return false
	}
	// Keep both accepted spellings and keep looking after an earlier false.
	for {
		_, rest, found := bytes.Cut(body, []byte(`"stream":`))
		if !found {
			return false
		}
		if bytes.HasPrefix(rest, []byte("true")) || bytes.HasPrefix(rest, []byte(" true")) {
			return true
		}
		body = rest
	}
}
