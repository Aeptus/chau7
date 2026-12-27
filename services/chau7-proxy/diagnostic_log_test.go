package main

import (
	"bytes"
	"errors"
	"log"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func TestDiagnosticLogEscapesUntrustedControls(t *testing.T) {
	for _, message := range []string{"model\nFAKE ENTRY", "endpoint\rFAKE ENTRY", "\x1b[2J", "\x00", "unicode\u2028separator\u2029", string([]byte{0xff})} {
		got := diagnosticLogLine(message)
		if strings.ContainsAny(got, "\n\r\x1b\x00\u2028\u2029") {
			t.Fatalf("control character remained in %q", got)
		}
	}
	if got := diagnosticLogLine("provider model: 42 requests"); got != "provider model: 42 requests" {
		t.Fatal(got)
	}
	var buffer bytes.Buffer
	previous := log.Writer()
	log.SetOutput(&buffer)
	defer log.SetOutput(previous)
	diagnosticLogf("provider=%s error=%s", "model\nFAKE", "failed\rSPOOF")
	if strings.Count(buffer.String(), "\n") != 1 || !strings.Contains(buffer.String(), `model\nFAKE`) || !strings.Contains(buffer.String(), `failed\rSPOOF`) {
		t.Fatalf("unsafe log record: %q", buffer.String())
	}
}

func TestProxyKeepsSignedQueriesOutOfDiagnostics(t *testing.T) {
	proxy, db := setupTestProxy(t)
	proxy.config.LogLevel = "debug"
	const marker = "private-query-marker"
	proxy.client.Transport = roundTripFunc(func(r *http.Request) (*http.Response, error) {
		if r.URL.Query().Get("signature") != marker {
			t.Fatal("upstream query missing")
		}
		return nil, errors.New("connection failed")
	})
	var diagnostics bytes.Buffer
	previous := log.Writer()
	log.SetOutput(&diagnostics)
	defer log.SetOutput(previous)
	w := httptest.NewRecorder()
	req := httptest.NewRequest(http.MethodPost, "/v1/responses?signature="+marker, strings.NewReader("{}"))
	proxy.ServeHTTP(w, req)
	if w.Code != http.StatusBadGateway || !strings.HasPrefix(w.Body.String(), "Upstream request failed: ") {
		t.Errorf("wrong upstream failure status or format: %d", w.Code)
	}
	calls, err := db.GetRecentCalls(1)
	if err != nil || len(calls) != 1 || calls[0].ErrorMessage != "provider request failed" {
		t.Fatal("expected a classified failure in call history")
	}
	if strings.Contains(diagnostics.String(), marker) || strings.Contains(w.Body.String(), marker) {
		t.Fatal("upstream query appeared in an error report")
	}
}
