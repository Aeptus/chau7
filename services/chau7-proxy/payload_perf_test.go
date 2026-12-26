package main

import (
	"bytes"
	"io"
	"log"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"
	"testing/iotest"
	"time"
)

type measuredRequestBody struct {
	io.Reader
	reads   int
	largest int
}

func (b *measuredRequestBody) Read(buf []byte) (int, error) {
	b.reads++
	b.largest = max(b.largest, len(buf))
	return b.Reader.Read(buf)
}

func TestProxyRequestBuffers(t *testing.T) {
	proxy, _ := setupTestProxy(t)
	payload := []byte(`{"model":"test","input":"` + strings.Repeat("x", 512<<10) + `"}`)
	proxy.client.Transport = roundTripFunc(func(r *http.Request) (*http.Response, error) {
		got, err := io.ReadAll(r.Body)
		if err != nil || !bytes.Equal(got, payload) {
			t.Fatalf("forwarded %d bytes, want %d: %v", len(got), len(payload), err)
		}
		return &http.Response{StatusCode: http.StatusOK, Body: http.NoBody}, nil
	})
	for _, length := range []int64{int64(len(payload)), 1024, -1, 1 << 60} {
		body := &measuredRequestBody{Reader: bytes.NewReader(payload)}
		req := httptest.NewRequest(http.MethodPost, "/v1/responses", body)
		req.ContentLength = length
		w := httptest.NewRecorder()
		proxy.ServeHTTP(w, req)
		if w.Code != http.StatusOK || body.largest > 2<<20 {
			t.Fatalf("content length %d: status %d, largest read %d", length, w.Code, body.largest)
		}
		if length == int64(len(payload)) && body.reads > 2 {
			t.Errorf("known-size body took %d reads, want a single payload buffer plus EOF", body.reads)
		}
	}
}

func TestProxyRejectsIncompleteRequest(t *testing.T) {
	proxy, _ := setupTestProxy(t)
	proxy.client.Transport = roundTripFunc(func(*http.Request) (*http.Response, error) {
		t.Fatal("incomplete body was sent upstream")
		return nil, io.ErrUnexpectedEOF
	})
	body := io.MultiReader(strings.NewReader("{}"), iotest.ErrReader(io.ErrUnexpectedEOF))
	req := httptest.NewRequest(http.MethodPost, "/v1/responses", body)
	req.ContentLength = 1024
	w := httptest.NewRecorder()
	proxy.ServeHTTP(w, req)
	if w.Code != http.StatusBadRequest {
		t.Fatalf("incomplete request returned status %d", w.Code)
	}
}

// Serve both response types through one real HTTP/1.1 provider connection.
func TestProxyReusesUpstreamConnection(t *testing.T) {
	addresses := make(chan string, 2)
	mockUpstream(t, ProviderAnthropic, func(w http.ResponseWriter, r *http.Request) {
		addresses <- r.RemoteAddr
		w.Header().Set("Content-Type", r.Header.Get("Accept"))
		_, _ = io.WriteString(w, "{}")
	})
	proxy, _ := setupTestProxy(t)
	for _, kind := range []string{"text/event-stream", "application/json"} {
		req := httptest.NewRequest(http.MethodPost, "/v1/messages", strings.NewReader("{}"))
		req.Header.Set("Accept", kind)
		req.Header.Set("anthropic-version", "2023-06-01")
		w := httptest.NewRecorder()
		proxy.ServeHTTP(w, req)
		if w.Code != http.StatusOK || w.Body.String() != "{}" {
			t.Fatalf("unexpected %s response: %d %q", kind, w.Code, w.Body)
		}
	}
	if len(addresses) != 2 {
		t.Fatalf("provider received %d requests, want 2", len(addresses))
	}
	first, second := <-addresses, <-addresses
	if first != second {
		t.Fatal("proxy did not reuse the provider connection after consuming the response")
	}
}

// Time the actual forwarding and accounting path with in-memory transport.
// Prebuild both JSON payloads so allocation measurements exclude the fixture.
func BenchmarkProxyPayload(b *testing.B) {
	original := log.Writer()
	log.SetOutput(io.Discard)
	b.Cleanup(func() { log.SetOutput(original) })
	db, err := NewDatabase(filepath.Join(b.TempDir(), "proxy.db"))
	if err != nil {
		b.Fatal(err)
	}
	b.Cleanup(func() { _ = db.Close() })
	ipc := streamIPC(b)
	tasks := NewTaskManager(db, ipc, time.Hour, time.Hour)
	b.Cleanup(tasks.Close)
	proxy := NewProxyHandler(&Config{}, db, ipc, tasks, nil, nil, nil)
	request := []byte(`{"model":"test","input":"` + strings.Repeat("x", 512<<10) + `"}`)
	response := []byte(`{"output":"` + strings.Repeat("y", 512<<10) + `","usage":{"input_tokens":8,"output_tokens":16}}`)
	proxy.client.Transport = roundTripFunc(func(r *http.Request) (*http.Response, error) {
		return &http.Response{StatusCode: 200, ContentLength: int64(len(response)), Body: io.NopCloser(bytes.NewReader(response))}, nil
	})
	b.ReportAllocs()
	b.SetBytes(int64(len(request) + len(response)))
	for b.Loop() {
		req := httptest.NewRequest(http.MethodPost, "/v1/responses", bytes.NewReader(request))
		out := &discardStreamResponse{header: make(http.Header)}
		proxy.ServeHTTP(out, req)
		if out.status != 200 || out.bytes != len(response) {
			b.Fatalf("incomplete response: status=%d bytes=%d", out.status, out.bytes)
		}
	}
}
