package main

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"testing"
	"time"
)

func TestContextBaseline(t *testing.T) {
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/api/v1/context-packs/missing" {
			http.NotFound(w, r)
			return
		}
		_ = json.NewEncoder(w).Encode(ContextPack{ID: "pack", TokensSaved: 42})
	}))
	defer server.Close()
	client, err := NewAethymeClient(server.URL, "test")
	if err != nil {
		t.Fatal(err)
	}
	for _, id := range []string{"", "missing", "wrong"} {
		if got := client.contextBaseline(id, 100, 1); got != nil {
			t.Errorf("%q received speculative savings: %+v", id, got)
		}
	}
	for _, out := range []int{1, 1000} {
		got := client.contextBaseline("pack", 100, out)
		if got == nil || got.TokensSaved != 42 || got.OutputTokens != out || got.TotalTokens != 142+out {
			t.Fatalf("incorrect measured baseline: %+v", got)
		}
	}
}

func TestMeasuredTaskTotalsExcludeLegacyEstimates(t *testing.T) {
	db, err := NewDatabase(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = db.Close() }()
	for _, b := range []*BaselineEstimate{
		nil,
		{Method: "historical_avg", Version: "1.0.0", TokensSaved: 600, TotalTokens: 1000},
		{Method: BaselineMethodContextPack, Version: "1.0.0", TokensSaved: 800, TotalTokens: 1200},
		{Method: BaselineMethodContextPack, Version: BaselineVersion, TokensSaved: 42, TotalTokens: 442},
	} {
		record := &APICallRecord{Provider: ProviderAnthropic, Model: "test", Endpoint: "/messages", StatusCode: 200, Timestamp: time.Now(), InputTokens: IntPointer(100), OutputTokens: IntPointer(300)}
		if _, err := db.InsertAPICallWithBaseline(record, "task", "tab", "", b); err != nil {
			t.Fatal(err)
		}
	}
	m, err := db.GetTaskBaselineMetrics("task")
	if err != nil || m.TokensSaved != 42 || m.BaselineTotalTokens != 442 || m.BaselineCallCount != 1 {
		t.Fatalf("unexpected metrics: %+v (%v)", m, err)
	}
}
