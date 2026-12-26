package main

import (
	"fmt"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"testing"
	"time"
)

func TestDatabase_ProjectTimestampIndexIsRecreatedAndUsed(t *testing.T) {
	dbPath := filepath.Join(t.TempDir(), "project-index.db")
	db, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("create database: %v", err)
	}
	if _, err := db.db.Exec("DROP INDEX idx_api_calls_project_timestamp"); err != nil {
		t.Fatalf("drop project index: %v", err)
	}
	if _, err := db.db.Exec("ALTER TABLE api_calls DROP COLUMN project_path"); err != nil {
		t.Fatalf("remove legacy-missing project column fixture: %v", err)
	}
	if err := db.Close(); err != nil {
		t.Fatalf("close database: %v", err)
	}

	db, err = NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("reopen existing database: %v", err)
	}
	defer func() { _ = db.Close() }()

	rows, err := db.db.Query(`
		EXPLAIN QUERY PLAN
		SELECT provider, COUNT(*), MAX(timestamp)
		FROM api_calls
		WHERE project_path = ? AND timestamp >= ?
		GROUP BY provider
	`, "/repo", "2026-01-01T00:00:00Z")
	if err != nil {
		t.Fatalf("explain repo aggregate: %v", err)
	}
	defer func() { _ = rows.Close() }()

	var details []string
	for rows.Next() {
		var id, parent, unused int
		var detail string
		if err := rows.Scan(&id, &parent, &unused, &detail); err != nil {
			t.Fatalf("scan query plan: %v", err)
		}
		details = append(details, detail)
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("query plan rows: %v", err)
	}
	plan := strings.Join(details, " | ")
	if !strings.Contains(plan, "idx_api_calls_project_timestamp") {
		t.Fatalf("repo aggregate did not use project index: %s", plan)
	}
}

func TestNewDatabase(t *testing.T) {
	// Create temp directory for test
	tmpDir := t.TempDir()
	dbPath := filepath.Join(tmpDir, "test.db")

	db, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("Failed to create database: %v", err)
	}
	defer func() { _ = db.Close() }()

	// Verify file was created
	if _, err := os.Stat(dbPath); os.IsNotExist(err) {
		t.Error("Database file was not created")
	}

	// Verify we can ping it
	if err := db.Ping(); err != nil {
		t.Errorf("Database ping failed: %v", err)
	}
}

func TestSQLiteDSNPreservesExistingQuery(t *testing.T) {
	got := sqliteDSN("file:test.db?mode=rwc")
	want := "file:test.db?mode=rwc&_pragma=busy_timeout(5000)"
	if got != want {
		t.Fatalf("sqliteDSN() = %q, want %q", got, want)
	}
}

func TestNewDatabase_InvalidPath(t *testing.T) {
	// Try to create DB in non-existent deep directory
	_, err := NewDatabase("/nonexistent/deep/path/test.db")
	if err == nil {
		t.Error("Expected error for invalid path")
	}
}

func TestDatabase_InsertAndRetrieve(t *testing.T) {
	tmpDir := t.TempDir()
	dbPath := filepath.Join(tmpDir, "test.db")

	db, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("Failed to create database: %v", err)
	}
	defer func() { _ = db.Close() }()

	// Insert a test record
	now := time.Now().UTC()
	record := &APICallRecord{
		SessionID:    "test-session-123",
		Provider:     ProviderAnthropic,
		Model:        "claude-3-5-sonnet",
		Endpoint:     "/v1/messages",
		InputTokens:  IntPointer(100),
		OutputTokens: IntPointer(50),
		LatencyMs:    250,
		StatusCode:   200,
		CostUSD:      FloatPointer(0.001),
		Timestamp:    now,
	}

	err = db.InsertAPICall(record)
	if err != nil {
		t.Fatalf("Failed to insert record: %v", err)
	}

	// Retrieve it
	records, err := db.GetRecentCalls(10)
	if err != nil {
		t.Fatalf("Failed to get recent calls: %v", err)
	}

	if len(records) != 1 {
		t.Fatalf("Expected 1 record, got %d", len(records))
	}

	r := records[0]
	if r.SessionID != "test-session-123" {
		t.Errorf("SessionID mismatch: got %s", r.SessionID)
	}
	if r.Provider != ProviderAnthropic {
		t.Errorf("Provider mismatch: got %s", r.Provider)
	}
	if r.Model != "claude-3-5-sonnet" {
		t.Errorf("Model mismatch: got %s", r.Model)
	}
	if IntValue(r.InputTokens) != 100 {
		t.Errorf("InputTokens mismatch: got %d", IntValue(r.InputTokens))
	}
	if IntValue(r.OutputTokens) != 50 {
		t.Errorf("OutputTokens mismatch: got %d", IntValue(r.OutputTokens))
	}
}

func TestDatabase_MultipleRecords(t *testing.T) {
	tmpDir := t.TempDir()
	dbPath := filepath.Join(tmpDir, "test.db")

	db, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("Failed to create database: %v", err)
	}
	defer func() { _ = db.Close() }()

	// Insert multiple records
	now := time.Now().UTC()
	for i := 0; i < 5; i++ {
		record := &APICallRecord{
			SessionID:    "session-" + string(rune('A'+i)),
			Provider:     ProviderOpenAI,
			Model:        "gpt-4o",
			Endpoint:     "/v1/chat/completions",
			InputTokens:  IntPointer(100 * (i + 1)),
			OutputTokens: IntPointer(50 * (i + 1)),
			LatencyMs:    int64(100 * (i + 1)),
			StatusCode:   200,
			CostUSD:      FloatPointer(0.001 * float64(i+1)),
			Timestamp:    now.Add(time.Duration(i) * time.Second),
		}
		if err := db.InsertAPICall(record); err != nil {
			t.Fatalf("Failed to insert record %d: %v", i, err)
		}
	}

	// Retrieve with limit
	records, err := db.GetRecentCalls(3)
	if err != nil {
		t.Fatalf("Failed to get recent calls: %v", err)
	}

	if len(records) != 3 {
		t.Errorf("Expected 3 records, got %d", len(records))
	}

	// Verify order (most recent first)
	if records[0].SessionID != "session-E" {
		t.Errorf("Expected most recent record first, got %s", records[0].SessionID)
	}
}

func TestDatabase_GetDailyStats(t *testing.T) {
	tmpDir := t.TempDir()
	dbPath := filepath.Join(tmpDir, "test.db")

	db, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("Failed to create database: %v", err)
	}
	defer func() { _ = db.Close() }()

	// Insert records for today
	now := time.Now().UTC()
	records := []*APICallRecord{
		{
			SessionID:    "s1",
			Provider:     ProviderAnthropic,
			Model:        "claude-3-sonnet",
			Endpoint:     "/v1/messages",
			InputTokens:  IntPointer(100),
			OutputTokens: IntPointer(200),
			LatencyMs:    100,
			StatusCode:   200,
			CostUSD:      FloatPointer(0.01),
			Timestamp:    now,
		},
		{
			SessionID:    "s2",
			Provider:     ProviderOpenAI,
			Model:        "gpt-4o",
			Endpoint:     "/v1/chat/completions",
			InputTokens:  IntPointer(150),
			OutputTokens: IntPointer(300),
			LatencyMs:    200,
			StatusCode:   200,
			CostUSD:      FloatPointer(0.02),
			Timestamp:    now,
		},
		{
			SessionID:    "s3",
			Provider:     ProviderGemini,
			Model:        "gemini-pro",
			Endpoint:     "/v1/models/gemini-pro:generateContent",
			InputTokens:  IntPointer(50),
			OutputTokens: IntPointer(100),
			LatencyMs:    150,
			StatusCode:   200,
			CostUSD:      FloatPointer(0.005),
			Timestamp:    now,
		},
	}

	for _, r := range records {
		if err := db.InsertAPICall(r); err != nil {
			t.Fatalf("Failed to insert record: %v", err)
		}
	}

	// Get daily stats
	stats, err := db.GetDailyStats()
	if err != nil {
		t.Fatalf("Failed to get daily stats: %v", err)
	}

	// Verify counts
	if stats.CallCount != 3 {
		t.Errorf("Expected 3 calls, got %d", stats.CallCount)
	}

	// Verify token totals
	expectedInput := 100 + 150 + 50
	if stats.TotalInputTokens != expectedInput {
		t.Errorf("Expected %d input tokens, got %d", expectedInput, stats.TotalInputTokens)
	}

	expectedOutput := 200 + 300 + 100
	if stats.TotalOutputTokens != expectedOutput {
		t.Errorf("Expected %d output tokens, got %d", expectedOutput, stats.TotalOutputTokens)
	}

	// Verify cost
	expectedCost := 0.01 + 0.02 + 0.005
	if stats.TotalCost < expectedCost-0.001 || stats.TotalCost > expectedCost+0.001 {
		t.Errorf("Expected cost ~%.3f, got %.3f", expectedCost, stats.TotalCost)
	}

	// Verify average latency
	expectedAvg := float64(100+200+150) / 3.0
	if stats.AvgLatencyMs < expectedAvg-1 || stats.AvgLatencyMs > expectedAvg+1 {
		t.Errorf("Expected avg latency ~%.1f, got %.1f", expectedAvg, stats.AvgLatencyMs)
	}
}

func TestDatabase_EmptyStats(t *testing.T) {
	tmpDir := t.TempDir()
	dbPath := filepath.Join(tmpDir, "test.db")

	db, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("Failed to create database: %v", err)
	}
	defer func() { _ = db.Close() }()

	// Get stats from empty database
	stats, err := db.GetDailyStats()
	if err != nil {
		t.Fatalf("Failed to get daily stats: %v", err)
	}

	if stats.CallCount != 0 {
		t.Errorf("Expected 0 calls, got %d", stats.CallCount)
	}
	if stats.TotalInputTokens != 0 {
		t.Errorf("Expected 0 input tokens, got %d", stats.TotalInputTokens)
	}
	if stats.TotalCost != 0 {
		t.Errorf("Expected 0 cost, got %.4f", stats.TotalCost)
	}
}

func TestDatabase_ErrorRecord(t *testing.T) {
	tmpDir := t.TempDir()
	dbPath := filepath.Join(tmpDir, "test.db")

	db, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("Failed to create database: %v", err)
	}
	defer func() { _ = db.Close() }()

	// Insert error record
	record := &APICallRecord{
		SessionID:    "error-session",
		Provider:     ProviderAnthropic,
		Model:        "claude-3-opus",
		Endpoint:     "/v1/messages",
		StatusCode:   502,
		LatencyMs:    50,
		Timestamp:    time.Now().UTC(),
		ErrorMessage: "upstream connection failed",
	}

	err = db.InsertAPICall(record)
	if err != nil {
		t.Fatalf("Failed to insert error record: %v", err)
	}

	// Retrieve and verify error message
	records, err := db.GetRecentCalls(1)
	if err != nil {
		t.Fatalf("Failed to get recent calls: %v", err)
	}

	if len(records) != 1 {
		t.Fatalf("Expected 1 record, got %d", len(records))
	}

	if records[0].ErrorMessage != "upstream connection failed" {
		t.Errorf("ErrorMessage mismatch: got %q", records[0].ErrorMessage)
	}
	if records[0].StatusCode != 502 {
		t.Errorf("StatusCode mismatch: got %d", records[0].StatusCode)
	}
}

func TestDatabase_CloseAndReopen(t *testing.T) {
	tmpDir := t.TempDir()
	dbPath := filepath.Join(tmpDir, "test.db")

	// Create and insert
	db1, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("Failed to create database: %v", err)
	}

	record := &APICallRecord{
		SessionID:    "persist-test",
		Provider:     ProviderAnthropic,
		Model:        "claude-3-haiku",
		Endpoint:     "/v1/messages",
		InputTokens:  IntPointer(10),
		OutputTokens: IntPointer(20),
		StatusCode:   200,
		Timestamp:    time.Now().UTC(),
	}
	_ = db1.InsertAPICall(record)
	_ = db1.Close()

	// Reopen and verify data persisted
	db2, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("Failed to reopen database: %v", err)
	}
	defer func() { _ = db2.Close() }()

	records, err := db2.GetRecentCalls(10)
	if err != nil {
		t.Fatalf("Failed to get records: %v", err)
	}

	if len(records) != 1 {
		t.Errorf("Expected 1 persisted record, got %d", len(records))
	}
	if records[0].SessionID != "persist-test" {
		t.Errorf("Data not persisted correctly: got session %s", records[0].SessionID)
	}
}

func TestDatabase_ConcurrentWrites(t *testing.T) {
	tmpDir := t.TempDir()
	dbPath := filepath.Join(tmpDir, "test.db")

	db, err := NewDatabase(dbPath)
	if err != nil {
		t.Fatalf("Failed to create database: %v", err)
	}
	defer func() { _ = db.Close() }()

	const writeCount = 10
	var wg sync.WaitGroup
	errors := make(chan error, writeCount)

	for i := 0; i < writeCount; i++ {
		wg.Add(1)
		go func(idx int) {
			defer wg.Done()
			time.Sleep(time.Duration(idx) * time.Millisecond)

			record := &APICallRecord{
				SessionID:  fmt.Sprintf("concurrent-%d", idx),
				Provider:   ProviderOpenAI,
				Model:      "gpt-4o-mini",
				Endpoint:   "/v1/chat/completions",
				StatusCode: 200,
				Timestamp:  time.Now().UTC(),
			}
			if err := db.InsertAPICall(record); err != nil {
				errors <- err
			}
		}(i)
	}

	wg.Wait()
	close(errors)
	for err := range errors {
		t.Errorf("concurrent insert: %v", err)
	}

	// Verify records were written
	records, err := db.GetRecentCalls(20)
	if err != nil {
		t.Fatalf("Failed to get records: %v", err)
	}

	if len(records) != writeCount {
		t.Errorf("Expected %d concurrent records, got %d", writeCount, len(records))
	}
}

func TestBatchCallReassignment(t *testing.T) {
	db := testDB(t)
	if _, err := db.db.Exec("INSERT INTO api_calls(id,provider,endpoint) VALUES (1,'a','/'),(2,'a','/'),(3,'a','/')"); err != nil {
		t.Fatal(err)
	}
	ids := []string{"1", "3", "3", "2 OR 1=1"}
	for i := 4; i < 1100; i++ {
		ids = append(ids, fmt.Sprint(i))
	}
	if err := db.updateCallTasks(ids, "selected"); err != nil {
		t.Fatal(err)
	}
	var count int
	if err := db.db.QueryRow("SELECT COUNT(*) FROM api_calls WHERE task_id='selected' AND id IN (1,3)").Scan(&count); err != nil || count != 2 {
		t.Fatalf("rows %d: %v", count, err)
	}
	if err := db.db.QueryRow("SELECT COUNT(*) FROM api_calls WHERE id=2 AND task_id IS NULL").Scan(&count); err != nil || count != 1 {
		t.Fatal("unrelated call was changed")
	}
}

func TestPageBoundsBeforeQuery(t *testing.T) {
	db := testDB(t)
	for _, limit := range []int{-1, 0, 1, 200, 201} {
		invalid := limit < 0 || limit > 200
		if _, _, err := db.GetEvents(limit, 0); (err != nil) != invalid {
			t.Fatalf("events %d: %v", limit, err)
		}
		if _, err := db.GetRecentCalls(limit); (err != nil) != invalid {
			t.Fatalf("calls %d: %v", limit, err)
		}
	}
}

func TestRecentCallTimestampFormats(t *testing.T) {
	db := testDB(t)
	want := time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)
	if err := db.InsertAPICall(&APICallRecord{Timestamp: want}); err != nil {
		t.Fatal(err)
	}
	for _, stamp := range []string{"2026-01-02T04:04:05+01:00", "2026-01-02 03:04:05", "invalid"} {
		if _, err := db.db.Exec("UPDATE api_calls SET timestamp = ?", stamp); err != nil {
			t.Fatal(err)
		}
		calls, err := db.GetRecentCalls(1)
		if stamp == "invalid" {
			if err == nil || calls != nil {
				t.Error("malformed timestamp returned as a successful call")
			}
		} else if err != nil || len(calls) != 1 || !calls[0].Timestamp.Equal(want) {
			t.Errorf("timestamp %q: calls=%v err=%v", stamp, calls, err)
		}
	}
}

func TestEventHistoryCorruption(t *testing.T) {
	db := testDB(t)
	if err := db.InsertEvent("valid", []byte("null")); err != nil {
		t.Fatal(err)
	}
	if events, total, err := db.GetEvents(10, 0); err != nil || total != 1 || len(events) != 1 || events[0].Data != nil {
		t.Fatalf("valid null payload: events=%v total=%d err=%v", events, total, err)
	}
	for _, update := range []string{
		"UPDATE events SET data = 'private-invalid-json'",
		"UPDATE events SET data = '{}', timestamp = NULL",
	} {
		if _, err := db.db.Exec(update); err != nil {
			t.Fatal(err)
		}
		if events, total, err := db.GetEvents(10, 0); err == nil || events != nil || total != 0 {
			t.Errorf("corrupt event returned as success: %s", update)
		}
		rec := httptest.NewRecorder()
		NewTaskEndpoints(nil, db).HandleGetEvents(rec, httptest.NewRequest(http.MethodGet, "/events", nil))
		if rec.Code != http.StatusInternalServerError || !strings.Contains(rec.Body.String(), "db_error") || strings.Contains(rec.Body.String(), "private") {
			t.Errorf("expected sanitized db_error, got %d %s", rec.Code, rec.Body.String())
		}
	}
}

func TestCallInsertVariants(t *testing.T) {
	db := testDB(t)
	// Distinguish an omitted baseline from an explicit NULL.
	if _, err := db.db.Exec(`
		ALTER TABLE api_calls DROP COLUMN baseline_method;
		ALTER TABLE api_calls ADD COLUMN baseline_method TEXT DEFAULT 'old';
	`); err != nil {
		t.Fatal(err)
	}
	r := &APICallRecord{}
	check := func(id int64, err error, tab, method, saved any) {
		t.Helper()
		if err != nil || r.RequestID == "" {
			t.Fatalf("insert: id=%q err=%v", r.RequestID, err)
		}
		var matches int
		err = db.db.QueryRow(`SELECT COUNT(*) FROM api_calls WHERE id=? AND request_id=?
			AND tab_id IS ? AND baseline_method IS ? AND tokens_saved IS ? AND input_tokens IS NULL`,
			id, r.RequestID, tab, method, saved).Scan(&matches)
		if err != nil || matches != 1 {
			t.Fatalf("row %d: matches=%d err=%v", id, matches, err)
		}
	}
	check(1, db.InsertAPICall(r), nil, "old", nil)
	r.RequestID = "known"
	id, err := db.InsertAPICallWithTask(r, "", "", "")
	check(id, err, "", "old", nil)
	id, err = db.InsertAPICallWithBaseline(r, "task", "tab", "/", &BaselineEstimate{Method: "pack"})
	check(id, err, "tab", "pack", 0)
	id, err = db.InsertAPICallWithBaseline(r, "task", "tab", "/", nil)
	check(id, err, "tab", nil, nil)
	if r.RequestID != "known" {
		t.Fatal("request ID replaced")
	}
}
