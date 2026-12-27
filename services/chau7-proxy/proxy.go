package main

import (
	"bytes"
	"crypto/tls"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"
)

// ProxyHandler handles incoming requests and forwards them to upstream providers
type ProxyHandler struct {
	config      *Config
	db          *Database
	ipc         *IPCNotifier
	taskManager *TaskManager
	aethyme     *AethymeClient
	mockup      *MockupClient // v1.2
	injector    *Injector
	client      *http.Client
	attribution *AttributionDiagnostics
	tokenUsage  *TokenEstimateDiagnostics
}

// NewProxyHandler creates a new proxy handler
func NewProxyHandler(config *Config, db *Database, ipc *IPCNotifier, taskManager *TaskManager, aethyme *AethymeClient, mockup *MockupClient, injector *Injector) *ProxyHandler {
	return &ProxyHandler{
		config:      config,
		db:          db,
		ipc:         ipc,
		taskManager: taskManager,
		aethyme:     aethyme,
		mockup:      mockup,
		injector:    injector,
		attribution: &AttributionDiagnostics{},
		tokenUsage:  &TokenEstimateDiagnostics{},
		client:      newUpstreamHTTPClient(),
	}
}

// newUpstreamHTTPClient deliberately has no total request timeout. Provider
// inference can legitimately take longer than five minutes before headers or
// while streaming a response. The inbound request context remains the owner of
// cancellation, so disconnecting Claude still stops the upstream operation.
func newUpstreamHTTPClient() *http.Client {
	return &http.Client{
		Transport: &http.Transport{
			MaxIdleConns:        100,
			MaxIdleConnsPerHost: 10,
			IdleConnTimeout:     90 * time.Second,
		},
	}
}

// Limit the initial reservation from untrusted Content-Length headers. Larger
// and chunked bodies keep the existing read-to-EOF path without a size limit.
const maxBodyReservation = 1 << 20

func readProxyRequest(r *http.Request) ([]byte, error) {
	if r.ContentLength <= bytes.MinRead || r.ContentLength > maxBodyReservation {
		return io.ReadAll(r.Body)
	}
	var body bytes.Buffer
	// ReadFrom needs MinRead bytes free to check EOF without growing again.
	body.Grow(int(r.ContentLength) + bytes.MinRead)
	_, err := body.ReadFrom(r.Body)
	return body.Bytes(), err
}

// ServeHTTP handles incoming HTTP requests
func (p *ProxyHandler) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	if err := applyPathCorrelation(r); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}

	// WebSocket upgrade: tunnel bidirectionally instead of request-response proxy.
	// Codex CLI uses WebSocket transport for the Responses API; stripping the
	// Upgrade header forces a fallback to HTTPS POST which may fail auth checks
	// for ChatGPT-OAuth tokens that lack api.responses.write scope.
	if isWebSocketUpgrade(r) {
		p.handleWebSocket(w, r)
		return
	}

	startTime := time.Now()

	// Extract correlation headers
	headers := ExtractCorrelationHeaders(r)

	// Read request body
	bodyBytes, err := readProxyRequest(r)
	if err != nil {
		http.Error(w, "Failed to read request body", http.StatusBadRequest)
		return
	}
	_ = r.Body.Close()

	// Inject per-project content into the request body before forwarding.
	// This must happen before prompt preview extraction so that the preview
	// reflects the injected content and before the upstream request is built.
	provider := DetectProvider(r)
	if p.injector != nil && headers.Project != "" {
		bodyBytes = p.injector.InjectContent(provider, bodyBytes, headers.Project, headers)
	}

	promptPreview, model := requestDetails(provider, bodyBytes, p.config.LogPrompts)

	// Process through task manager to get task ID
	taskID, pending, taskErr := p.taskManager.ProcessAPICall(headers, promptPreview)
	if taskErr != nil {
		// Tracking is secondary to forwarding the upstream request.
		reportTaskError("ProcessAPICall", taskErr)
		taskID = ""
	}

	// Handle candidate: prefix (provisional assignment during grace period)
	actualTaskID := taskID
	if pending != nil {
		// During grace period, track the call for potential reassignment
		actualTaskID = "" // Will be updated when candidate is confirmed/dismissed
	}

	upstreamURL := GetUpstreamURL(provider, r)
	if provider == ProviderGemini {
		model = ExtractModelFromPath(r.URL.Path)
	}

	// Log the request (if debug)
	if p.config.LogLevel == "debug" {
		diagnosticLogf("[DEBUG] %s %s (provider: %s, model: %s, task: %s)",
			r.Method, r.URL.Path, provider, model, taskID)
	}

	// Create upstream request
	upstream, err := http.NewRequestWithContext(r.Context(), r.Method, upstreamURL, bytes.NewReader(bodyBytes))
	if err != nil {
		p.logError(headers, provider, model, r.URL.Path, providerLogError(err).Error(), startTime)
		http.Error(w, "Failed to create upstream request", http.StatusInternalServerError)
		return
	}

	// Copy headers, but strip X-Chau7-* headers before forwarding
	copyHeaders(r.Header, upstream.Header, true)

	// Forward the request
	resp, err := p.client.Do(upstream) // #nosec G704 -- GetUpstreamURL fixes the origin to the configured provider table or chatgpt.com; incoming path/query cannot select a host
	if err != nil {
		detail := providerLogError(err).Error()
		p.logError(headers, provider, model, r.URL.Path, detail, startTime)
		http.Error(w, "Upstream request failed: "+detail, http.StatusBadGateway)
		return
	}
	defer func() { _ = resp.Body.Close() }()

	// Copy response headers
	copyHeaders(resp.Header, w.Header(), false)
	w.WriteHeader(resp.StatusCode)

	// Stream response while capturing metadata. The observer only counts
	// generated text deltas; it never stores or forwards response content.
	isStreaming := strings.HasPrefix(strings.ToLower(resp.Header.Get("Content-Type")), "text/event-stream") ||
		IsStreamingRequest(provider, bodyBytes)
	var responseBuffer bytes.Buffer
	fbr := &firstByteReader{reader: resp.Body, start: startTime}
	var streamingMetadata *streamingMetadataObserver
	capture := io.Writer(&responseBuffer)
	if isStreaming {
		streamingMetadata = &streamingMetadataObserver{provider: provider}
		capture = streamingMetadata
		if headers.TabID != "" && headers.TabID != "default" && p.ipc != nil && p.ipc.socketPath != "" {
			streamingMetadata.rate = &streamingRateObserver{provider: provider, tabID: headers.TabID, model: model, notifier: p.ipc}
		}
	} else if resp.Body != http.NoBody && resp.ContentLength > 0 && resp.ContentLength <= maxBodyReservation {
		responseBuffer.Grow(int(resp.ContentLength))
	}
	tee := io.TeeReader(fbr, capture)

	// Copy response body to the client. Active SSE responses must flush every
	// upstream read so provider events and keepalives reach the CLI immediately.
	// Without this wrapper, net/http may buffer small chunks long enough for the
	// provider client to declare an otherwise healthy stream stalled.
	destination := io.Writer(w)
	if isStreaming {
		destination = streamingResponseWriter{response: w}
	}
	bytesWritten, err := io.Copy(destination, tee)
	if err != nil {
		diagnosticLogf("[WARN] Error copying response: %v", err)
	}

	// Calculate latencies
	latencyMs := time.Since(startTime).Milliseconds()
	ttftMs := fbr.ttftMs()

	// Extract response metadata
	respBodyBytes := responseBuffer.Len()
	var respMeta ResponseMetadata

	if isStreaming {
		respMeta = streamingMetadata.finish()
		respBodyBytes = streamingMetadata.totalBytes
	} else {
		respMeta = ExtractResponseMetadata(provider, responseBuffer.Bytes())
	}

	// Use model from response if not already set
	if respMeta.Model != "" {
		model = respMeta.Model
	}

	// Warn and estimate when metadata extraction fails on successful responses.
	//
	// Restricted to endpoints that actually bill for model output. A catalog
	// listing has no model and no usage by definition, so warning about the
	// absence was noise (97% of all log lines) and estimating from its body
	// length was worse: it booked phantom tokens and cost against every poll.
	usedTokenEstimate := false
	if resp.StatusCode == 200 && IsTokenBillableEndpoint(provider, r.URL.Path) {
		if model == "" {
			diagnosticLogf("[WARN] %s %s: model not extracted (streaming=%v, bodyLen=%d)",
				provider, r.URL.Path, isStreaming, respBodyBytes)
		}
		if respMeta.InputTokens == 0 && respMeta.OutputTokens == 0 {
			// Estimate tokens from body sizes (~4 chars per token).
			// For streaming, apply 0.6x to account for SSE framing overhead.
			estimatedInput := len(bodyBytes) / 4
			estimatedOutput := respBodyBytes / 4
			if isStreaming && estimatedOutput > 0 {
				estimatedOutput = estimatedOutput * 6 / 10
			}
			if estimatedInput > 0 || estimatedOutput > 0 {
				respMeta.InputTokens = estimatedInput
				respMeta.OutputTokens = estimatedOutput
				usedTokenEstimate = true
			}
		}
		key := string(provider) + " " + r.URL.Path
		if summary, shouldReport := p.tokenUsage.Observe(key, usedTokenEstimate, time.Now()); shouldReport {
			diagnosticLogf("[WARN] token usage extraction summary: provider=%s endpoint=%s total=%d estimated=%d estimated_pct=%.1f streaming=%v req_bytes=%d resp_bytes=%d",
				provider, r.URL.Path, summary.Total, summary.Estimated, summary.EstimatedPercent(), isStreaming, len(bodyBytes), respBodyBytes)
		}
	}
	usagePresent := respMeta.InputTokens > 0 ||
		respMeta.OutputTokens > 0 ||
		respMeta.CacheCreationInputTokens > 0 ||
		respMeta.CacheReadInputTokens > 0 ||
		respMeta.ReasoningOutputTokens > 0

	// Calculate cost (includes cache and reasoning token pricing) only when usage is known.
	var cost *float64
	if usagePresent {
		calculatedCost := CalculateFullCostForCall(provider, model, respMeta)
		cost = FloatPointer(calculatedCost)
	}

	// Do not attribute estimated usage or shorter responses to compression.
	var baseline *BaselineEstimate
	if resp.StatusCode == 200 && usagePresent && !usedTokenEstimate {
		baseline = p.aethyme.contextBaseline(r.Header.Get("X-Chau7-Context-Pack"), respMeta.InputTokens, respMeta.OutputTokens)
	}

	// Create record
	record := &APICallRecord{
		SessionID:                headers.SessionID,
		Provider:                 provider,
		Model:                    model,
		Endpoint:                 r.URL.Path,
		InputTokens:              nil,
		OutputTokens:             nil,
		OutputTokensEstimated:    usedTokenEstimate,
		IsStreaming:              isStreaming,
		CacheCreationInputTokens: nil,
		CacheReadInputTokens:     nil,
		ReasoningOutputTokens:    nil,
		LatencyMs:                latencyMs,
		TTFTMs:                   ttftMs,
		StatusCode:               resp.StatusCode,
		CostUSD:                  cost,
		PricingVersion:           PricingTableVersion,
		Timestamp:                startTime,
	}
	if usagePresent {
		record.InputTokens = IntPointer(respMeta.InputTokens)
		record.OutputTokens = IntPointer(respMeta.OutputTokens)
		if respMeta.CacheCreationReported {
			record.CacheCreationInputTokens = IntPointer(respMeta.CacheCreationInputTokens)
		}
		if respMeta.CacheReadReported {
			record.CacheReadInputTokens = IntPointer(respMeta.CacheReadInputTokens)
		}
		record.ReasoningOutputTokens = IntPointer(respMeta.ReasoningOutputTokens)
	}

	// Log to database with task correlation and baseline (v1.2)
	var callID int64
	if baseline != nil {
		callID, err = p.db.InsertAPICallWithBaseline(record, actualTaskID, headers.TabID, headers.Project, baseline)
	} else {
		callID, err = p.db.InsertAPICallWithTask(record, actualTaskID, headers.TabID, headers.Project)
	}
	if err != nil {
		// Reached only after the busy retries are exhausted, so this is a real
		// dropped call: it will be missing from every analytics surface.
		diagnosticLogf("[WARN] Dropped API call record after retries (%s %s): %v",
			provider, r.URL.Path, err)
	} else {
		p.recordAttribution(headers.Project)
	}

	// If this call was made during candidate grace period, track it for potential reassignment
	if pending != nil && err == nil && callID > 0 {
		actualTaskID, taskErr = p.taskManager.finishPendingCall(pending, strconv.FormatInt(callID, 10))
		reportTaskError("FinishPendingCall", taskErr)
	}

	// Notify host application via IPC with task context
	if err := p.ipc.NotifyAPICallWithTask(record, actualTaskID, headers.TabID, headers.Project); err != nil {
		// Don't log IPC errors too frequently
		if p.config.LogLevel == "debug" {
			diagnosticLogf("[DEBUG] IPC notification failed: %v", err)
		}
	}

	// v1.2: Forward event to Mockup analytics
	if p.mockup != nil {
		if err := p.mockup.SendAPICallEvent(record, actualTaskID, baseline, headers); err != nil {
			if p.config.LogLevel == "debug" {
				diagnosticLogf("[DEBUG] Mockup forwarding failed: %v", err)
			}
		}
	}

	// Log summary
	savedInfo := ""
	if baseline != nil {
		savedInfo = fmt.Sprintf(" | saved:%d", baseline.TokensSaved)
	}
	cacheInfo := ""
	if respMeta.CacheCreationInputTokens > 0 || respMeta.CacheReadInputTokens > 0 {
		cacheInfo = fmt.Sprintf(" | cache:+%d/%d", respMeta.CacheCreationInputTokens, respMeta.CacheReadInputTokens)
	}
	if respMeta.ReasoningOutputTokens > 0 {
		cacheInfo += fmt.Sprintf(" | reasoning:%d", respMeta.ReasoningOutputTokens)
	}
	diagnosticLogf("[INFO] %s %s: %d | %s | in:%d out:%d | %dms (ttft:%dms) | $%.4f | task:%s%s%s",
		r.Method, r.URL.Path, resp.StatusCode, model,
		respMeta.InputTokens, respMeta.OutputTokens, latencyMs, ttftMs, FloatValue(cost), actualTaskID, cacheInfo, savedInfo)

	_ = bytesWritten // Silence unused variable warning
}

// streamingResponseWriter preserves ordinary ResponseWriter semantics while
// making each copied SSE chunk visible to the downstream client immediately.
type streamingResponseWriter struct {
	response http.ResponseWriter
}

func (w streamingResponseWriter) Write(chunk []byte) (int, error) {
	written, err := w.response.Write(chunk)
	if err != nil {
		return written, err
	}
	if flusher, ok := w.response.(http.Flusher); ok {
		flusher.Flush()
	}
	return written, nil
}

// logError logs an error and stores it in the database
func (p *ProxyHandler) logError(headers *CorrelationHeaders, provider Provider, model, endpoint, errMsg string, startTime time.Time) {
	diagnosticLogf("[ERROR] %s %s: %s", provider, endpoint, errMsg)

	record := &APICallRecord{
		SessionID:    headers.SessionID,
		Provider:     provider,
		Model:        model,
		Endpoint:     endpoint,
		StatusCode:   502,
		LatencyMs:    time.Since(startTime).Milliseconds(),
		Timestamp:    startTime,
		ErrorMessage: errMsg,
	}

	if _, err := p.db.InsertAPICallWithTask(record, "", headers.TabID, headers.Project); err != nil {
		diagnosticLogf("[WARN] Failed to log error: %v", err)
	} else {
		p.recordAttribution(headers.Project)
	}
}

func (p *ProxyHandler) recordAttribution(projectPath string) {
	snapshot, shouldReport := p.attribution.Record(projectPath)
	if !shouldReport {
		return
	}

	message := fmt.Sprintf(
		"proxy attribution: attributed=%d unattributed=%d total=%d ratio=%.1f%%",
		snapshot.Attributed,
		snapshot.Unattributed,
		snapshot.Total,
		snapshot.Ratio()*100,
	)
	if snapshot.Unattributed > 0 {
		diagnosticLogf("[WARN] %s", message)
	} else {
		diagnosticLogf("[INFO] %s", message)
	}
}

// Copy end-to-end headers. Only upstream requests strip local correlation.
func copyHeaders(src, dst http.Header, stripCorrelation bool) {
	for name, values := range src {
		key := http.CanonicalHeaderKey(name)
		if len(values) == 0 || isHopByHopHeader(key) || (stripCorrelation && IsCorrelationHeader(key)) {
			continue
		}
		dst[key] = append(dst[key], values...)
	}
}

func isHopByHopHeader(header string) bool {
	switch header {
	case "Connection", "Keep-Alive", "Proxy-Authenticate", "Proxy-Authorization",
		"Te", "Trailers", "Transfer-Encoding", "Upgrade":
		return true
	}
	return false
}

// Project the two fields used during forwarding in one pass. In particular,
// Responses inputs can contain the entire conversation and tool outputs.
func requestDetails(provider Provider, body []byte, verbose bool) (preview, model string) {
	type promptFields struct {
		Prompt   string `json:"prompt"`
		Messages []struct {
			Role    string `json:"role"`
			Content string `json:"content"`
		} `json:"messages"`
	}
	var req struct {
		promptFields
		Model           string `json:"model"`
		MaxTokens       int    `json:"max_tokens"`
		MaxOutputTokens int    `json:"max_output_tokens"`
	}
	if err := json.Unmarshal(body, &req); err != nil {
		// A multipart message suppresses the preview, but its model still
		// matters for billing. Conversely a bad token limit needn't hide a prompt.
		mismatch, ok := err.(*json.UnmarshalTypeError)
		if !ok {
			return "", ""
		}
		model = ExtractRequestMetadata(provider, body).Model
		if strings.HasPrefix(mismatch.Field, "messages") || mismatch.Field == "prompt" {
			return "", model
		}
		var fields promptFields
		if json.Unmarshal(body, &fields) != nil {
			return "", model
		}
		req.promptFields = fields
	} else if provider == ProviderAnthropic || provider == ProviderOpenAI {
		model = req.Model
	}
	preview = req.Prompt
	for i := len(req.Messages) - 1; i >= 0; i-- {
		if req.Messages[i].Role == "user" {
			preview = req.Messages[i].Content
			break
		}
	}
	limit := 200
	if verbose {
		limit = 500
	}
	return preview[:min(len(preview), limit)], model
}

// isWebSocketUpgrade returns true when the request is an HTTP/1.1 WebSocket handshake.
func isWebSocketUpgrade(r *http.Request) bool {
	return strings.EqualFold(r.Header.Get("Upgrade"), "websocket") &&
		strings.Contains(strings.ToLower(r.Header.Get("Connection")), "upgrade")
}

// handleWebSocket tunnels a WebSocket upgrade request to the upstream provider.
// It hijacks the client connection, dials the upstream over TLS, replays the
// upgrade request verbatim, and then pipes bytes bidirectionally.
func (p *ProxyHandler) handleWebSocket(w http.ResponseWriter, r *http.Request) {
	provider := DetectProvider(r)
	upstreamURL := GetUpstreamURL(provider, r)

	diagnosticLogf("[INFO] WebSocket upgrade: %s (provider: %s)", r.URL.Path, provider)

	// Parse upstream URL to get host:port for TLS dial
	upstreamParsed, err := url.Parse(upstreamURL)
	if err != nil {
		diagnosticLogf("[ERROR] WebSocket: bad upstream URL: %v", providerLogError(err))
		http.Error(w, "Bad upstream URL", http.StatusBadGateway)
		return
	}
	upgradeRequest, err := buildWebSocketUpgradeRequest(r, upstreamParsed)
	if err != nil {
		diagnosticLogf("[ERROR] WebSocket: failed to build upgrade request: %v", providerLogError(err))
		http.Error(w, "Failed to build upgrade", http.StatusBadGateway)
		return
	}

	host := upstreamParsed.Hostname()
	port := upstreamParsed.Port()
	if port == "" {
		if upstreamParsed.Scheme == "https" || upstreamParsed.Scheme == "wss" {
			port = "443"
		} else {
			port = "80"
		}
	}

	// Connect to upstream over TLS
	dialer := tls.Dialer{
		NetDialer: &net.Dialer{Timeout: 30 * time.Second},
		Config:    &tls.Config{ServerName: host},
	}
	tlsConn, err := dialer.DialContext(r.Context(), "tcp", net.JoinHostPort(host, port))
	if err != nil {
		diagnosticLogf("[ERROR] WebSocket: TLS dial failed: %v", err)
		http.Error(w, "Upstream connection failed", http.StatusBadGateway)
		return
	}
	defer func() { _ = tlsConn.Close() }()

	if _, err := tlsConn.Write(upgradeRequest); err != nil {
		diagnosticLogf("[ERROR] WebSocket: failed to write upgrade request: %v", err)
		http.Error(w, "Failed to send upgrade", http.StatusBadGateway)
		return
	}

	// Hijack the client connection
	hijacker, ok := w.(http.Hijacker)
	if !ok {
		diagnosticLogf("[ERROR] WebSocket: response writer does not support hijacking")
		http.Error(w, "WebSocket not supported", http.StatusInternalServerError)
		return
	}
	clientConn, _, err := hijacker.Hijack()
	if err != nil {
		diagnosticLogf("[ERROR] WebSocket: hijack failed: %v", err)
		return
	}
	defer func() { _ = clientConn.Close() }()

	// Bidirectional pipe: client <-> upstream
	done := make(chan struct{}, 2)
	go func() {
		_, _ = io.Copy(clientConn, tlsConn)
		done <- struct{}{}
	}()
	go func() {
		_, _ = io.Copy(tlsConn, clientConn)
		done <- struct{}{}
	}()
	<-done
}

// buildWebSocketUpgradeRequest retargets a client upgrade request to the
// selected upstream while preserving authentication and WebSocket negotiation
// headers. Chau7 correlation metadata is intentionally consumed locally.
func buildWebSocketUpgradeRequest(r *http.Request, upstream *url.URL) ([]byte, error) {
	request := r.Clone(r.Context())
	request.URL = &url.URL{
		Path:     upstream.Path,
		RawPath:  upstream.RawPath,
		RawQuery: upstream.RawQuery,
	}
	request.Host = upstream.Host
	request.RequestURI = ""
	request.Header = r.Header.Clone()
	StripCorrelationHeaders(request.Header)
	request.Body = nil
	request.GetBody = nil
	request.ContentLength = 0
	request.TransferEncoding = nil

	var buf bytes.Buffer
	if err := request.Write(&buf); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

// firstByteReader wraps an io.Reader and records the timestamp of the first
// Read() call that returns data. This measures Time-to-First-Token (TTFT) —
// the latency between sending the request and receiving the first response byte.
type firstByteReader struct {
	reader    io.Reader
	start     time.Time
	firstByte time.Time
	gotFirst  bool
}

func (f *firstByteReader) Read(p []byte) (int, error) {
	n, err := f.reader.Read(p)
	if n > 0 && !f.gotFirst {
		f.firstByte = time.Now()
		f.gotFirst = true
	}
	return n, err
}

func (f *firstByteReader) ttftMs() int64 {
	if !f.gotFirst {
		return 0
	}
	return f.firstByte.Sub(f.start).Milliseconds()
}
