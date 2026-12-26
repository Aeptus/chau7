package main

import (
	"crypto/rand"
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"strings"
	"time"

	_ "modernc.org/sqlite"
)

const sqliteBusyTimeout = "5000"

// Retry budget for writes that lose the WAL write lock.
//
// busy_timeout already makes a contending writer wait, so reaching SQLITE_BUSY
// means the lock was held for the entire timeout — most plausibly a WAL
// checkpoint on a database that has grown into the hundreds of megabytes. The
// previous behaviour logged the error and dropped the row, which is the worst
// outcome available: the API call silently vanishes from the analytics the user
// reads, and nothing downstream can tell that it is missing.
//
// Writes are recorded after the client response has already been streamed, so
// retrying costs the user nothing.
const (
	sqliteBusyRetries    = 3
	sqliteBusyRetryDelay = 250 * time.Millisecond
)

// isBusyError reports whether an error is SQLite's "locked/busy" family.
//
// The driver surfaces these as text rather than a typed, comparable error, so
// this matches on the documented substrings. Both spellings appear: SQLITE_BUSY
// for a contended write lock, SQLITE_LOCKED for a table-level conflict.
func isBusyError(err error) bool {
	if err == nil {
		return false
	}
	message := err.Error()
	return strings.Contains(message, "SQLITE_BUSY") ||
		strings.Contains(message, "database is locked") ||
		strings.Contains(message, "database table is locked")
}

// retryOnBusy runs a write, retrying while SQLite reports the database locked.
// Non-busy errors return immediately: they are not transient and retrying them
// would only delay the caller.
func retryOnBusy(operation func() error) error {
	var err error
	for attempt := 0; attempt <= sqliteBusyRetries; attempt++ {
		if err = operation(); !isBusyError(err) {
			return err
		}
		if attempt < sqliteBusyRetries {
			time.Sleep(sqliteBusyRetryDelay * time.Duration(attempt+1))
		}
	}
	return err
}

// APICallRecord represents a single API call to be stored in the database
type APICallRecord struct {
	RequestID                string
	SessionID                string
	Provider                 Provider
	Model                    string
	Endpoint                 string
	InputTokens              *int
	OutputTokens             *int
	OutputTokensEstimated    bool
	IsStreaming              bool
	CacheCreationInputTokens *int
	CacheReadInputTokens     *int
	ReasoningOutputTokens    *int
	LatencyMs                int64
	TTFTMs                   int64 // Time-to-first-token (ms from request start to first response byte)
	StatusCode               int
	CostUSD                  *float64
	PricingVersion           string
	Timestamp                time.Time
	ErrorMessage             string
}

// Database wraps SQLite operations
type Database struct {
	db *sql.DB
}

// NewDatabase creates and initializes the SQLite database
func NewDatabase(dbPath string) (*Database, error) {
	db, err := sql.Open("sqlite", sqliteDSN(dbPath))
	if err != nil {
		return nil, err
	}

	// Enable WAL mode for better concurrent access
	if _, err := db.Exec("PRAGMA journal_mode=WAL"); err != nil {
		_ = db.Close()
		return nil, err
	}

	// The pool is deliberately left unbounded. WAL exists so readers and writers
	// proceed concurrently; capping at one connection would serialize the large
	// analytics reads (hundreds of thousands of rows) ahead of call inserts,
	// trading a handled wait for new latency coupling.

	// Create tables
	if err := initSchema(db); err != nil {
		_ = db.Close()
		return nil, err
	}

	return &Database{db: db}, nil
}

// sqliteDSN applies connection-local settings whenever database/sql opens a
// pooled SQLite connection, not just to the connection used during startup.
func sqliteDSN(dbPath string) string {
	separator := "?"
	if strings.Contains(dbPath, "?") {
		separator = "&"
	}
	return dbPath + separator + "_pragma=busy_timeout(" + sqliteBusyTimeout + ")"
}

// Close closes the database connection
func (d *Database) Close() error {
	if d.db != nil {
		return d.db.Close()
	}
	return nil
}

// InsertAPICall inserts a new API call record
func (d *Database) InsertAPICall(record *APICallRecord) error {
	if record.RequestID == "" {
		record.RequestID = rand.Text()
	}
	_, err := d.db.Exec(`
		INSERT INTO api_calls (
			request_id, session_id, provider, model, endpoint,
			input_tokens, output_tokens,
			cache_creation_input_tokens, cache_read_input_tokens, reasoning_output_tokens,
			latency_ms, ttft_ms, status_code,
			cost_usd, pricing_version, timestamp, error_message
		) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
	`,
		record.RequestID,
		record.SessionID,
		string(record.Provider),
		record.Model,
		record.Endpoint,
		record.InputTokens,
		record.OutputTokens,
		record.CacheCreationInputTokens,
		record.CacheReadInputTokens,
		record.ReasoningOutputTokens,
		record.LatencyMs,
		record.TTFTMs,
		record.StatusCode,
		record.CostUSD,
		record.PricingVersion,
		record.Timestamp.UTC().Format(time.RFC3339),
		record.ErrorMessage,
	)
	return err
}

// GetDailyStats returns aggregated stats for today
func (d *Database) GetDailyStats() (*DailyStats, error) {
	today := time.Now().UTC().Format("2006-01-02")

	row := d.db.QueryRow(`
		SELECT
			COUNT(*) as call_count,
			COALESCE(SUM(input_tokens), 0) as total_input,
			COALESCE(SUM(output_tokens), 0) as total_output,
			COALESCE(SUM(cost_usd), 0) as total_cost,
			COALESCE(AVG(latency_ms), 0) as avg_latency
		FROM api_calls
		WHERE date(timestamp) = ?
	`, today)

	var stats DailyStats
	err := row.Scan(
		&stats.CallCount,
		&stats.TotalInputTokens,
		&stats.TotalOutputTokens,
		&stats.TotalCost,
		&stats.AvgLatencyMs,
	)
	if err != nil {
		return nil, err
	}

	return &stats, nil
}

const maxPageLimit = 200

func validatePageLimit(limit int) error {
	if limit < 0 || limit > maxPageLimit {
		return errors.New("page limit outside supported range")
	}
	return nil
}

// GetRecentCalls returns the most recent API calls
func (d *Database) GetRecentCalls(limit int) ([]APICallRecord, error) {
	if err := validatePageLimit(limit); err != nil {
		return nil, err
	}
	rows, err := d.db.Query(`
		SELECT
			session_id, provider, model, endpoint,
			input_tokens, output_tokens,
			cache_creation_input_tokens, cache_read_input_tokens, reasoning_output_tokens,
			latency_ms, ttft_ms, status_code,
			cost_usd, pricing_version, timestamp, error_message
		FROM api_calls
		ORDER BY timestamp DESC
		LIMIT ?
	`, limit)
	if err != nil {
		return nil, err
	}
	defer func() { _ = rows.Close() }()

	var records []APICallRecord
	for rows.Next() {
		var r APICallRecord
		var provider string
		var timestamp string
		var inputTokens sql.NullInt64
		var outputTokens sql.NullInt64
		var cacheCreationInputTokens sql.NullInt64
		var cacheReadInputTokens sql.NullInt64
		var reasoningOutputTokens sql.NullInt64
		var costUSD sql.NullFloat64
		var pricingVersion sql.NullString
		var errorMsg sql.NullString

		err := rows.Scan(
			&r.SessionID,
			&provider,
			&r.Model,
			&r.Endpoint,
			&inputTokens,
			&outputTokens,
			&cacheCreationInputTokens,
			&cacheReadInputTokens,
			&reasoningOutputTokens,
			&r.LatencyMs,
			&r.TTFTMs,
			&r.StatusCode,
			&costUSD,
			&pricingVersion,
			&timestamp,
			&errorMsg,
		)
		if err != nil {
			return nil, err
		}

		r.Provider = Provider(provider)
		r.Timestamp, err = time.Parse(time.RFC3339, timestamp)
		if err != nil {
			// SQLite's datetime('now') default uses a UTC space-separated value.
			r.Timestamp, err = time.Parse(time.DateTime, timestamp)
			if err != nil {
				return nil, fmt.Errorf("parse API call timestamp: %w", err)
			}
		}
		if inputTokens.Valid {
			value := int(inputTokens.Int64)
			r.InputTokens = &value
		}
		if outputTokens.Valid {
			value := int(outputTokens.Int64)
			r.OutputTokens = &value
		}
		if cacheCreationInputTokens.Valid {
			value := int(cacheCreationInputTokens.Int64)
			r.CacheCreationInputTokens = &value
		}
		if cacheReadInputTokens.Valid {
			value := int(cacheReadInputTokens.Int64)
			r.CacheReadInputTokens = &value
		}
		if reasoningOutputTokens.Valid {
			value := int(reasoningOutputTokens.Int64)
			r.ReasoningOutputTokens = &value
		}
		if costUSD.Valid {
			value := costUSD.Float64
			r.CostUSD = &value
		}
		if pricingVersion.Valid {
			r.PricingVersion = pricingVersion.String
		}
		if errorMsg.Valid {
			r.ErrorMessage = errorMsg.String
		}

		records = append(records, r)
	}

	return records, rows.Err()
}

// DailyStats contains aggregated statistics
type DailyStats struct {
	CallCount         int
	TotalInputTokens  int
	TotalOutputTokens int
	TotalCost         float64
	AvgLatencyMs      float64
}

func IntValue(value *int) int {
	if value == nil {
		return 0
	}
	return *value
}

func IntPointer(value int) *int {
	v := value
	return &v
}

func FloatValue(value *float64) float64 {
	if value == nil {
		return 0
	}
	return *value
}

func FloatPointer(value float64) *float64 {
	v := value
	return &v
}

// initSchema creates the database schema
func initSchema(db *sql.DB) error {
	// Create tables first (without indexes that depend on migrated columns).
	// CREATE TABLE IF NOT EXISTS is a no-op for existing tables, so new columns
	// in the definition are only applied to fresh databases.
	tables := `
		CREATE TABLE IF NOT EXISTS api_calls (
			id INTEGER PRIMARY KEY AUTOINCREMENT,
			session_id TEXT,
			provider TEXT NOT NULL,
			model TEXT,
			endpoint TEXT NOT NULL,
			input_tokens INTEGER,
			output_tokens INTEGER,
			latency_ms INTEGER,
			ttft_ms INTEGER DEFAULT 0,
			status_code INTEGER,
			cost_usd REAL,
			pricing_version TEXT,
			timestamp TEXT DEFAULT (datetime('now')),
			error_message TEXT,
			task_id TEXT,
			tab_id TEXT,
			project_path TEXT
		);

		CREATE INDEX IF NOT EXISTS idx_api_calls_session ON api_calls(session_id);
		CREATE INDEX IF NOT EXISTS idx_api_calls_timestamp ON api_calls(timestamp);
		CREATE INDEX IF NOT EXISTS idx_api_calls_provider ON api_calls(provider, model);

		CREATE TABLE IF NOT EXISTS model_pricing (
			id INTEGER PRIMARY KEY AUTOINCREMENT,
			provider TEXT NOT NULL,
			model_pattern TEXT NOT NULL,
			input_per_mtok REAL NOT NULL,
			output_per_mtok REAL NOT NULL,
			effective_date TEXT NOT NULL,
			UNIQUE(provider, model_pattern, effective_date)
		);

		CREATE TABLE IF NOT EXISTS tasks (
			id TEXT PRIMARY KEY,
			candidate_id TEXT,
			tab_id TEXT NOT NULL,
			session_id TEXT,
			project_path TEXT,
			name TEXT,
			state TEXT NOT NULL DEFAULT 'active',
			start_method TEXT,
			trigger TEXT,
			started_at TEXT NOT NULL,
			completed_at TEXT,
			created_at TEXT DEFAULT (datetime('now'))
		);

		CREATE INDEX IF NOT EXISTS idx_tasks_tab ON tasks(tab_id);
		CREATE INDEX IF NOT EXISTS idx_tasks_state ON tasks(state);
		CREATE INDEX IF NOT EXISTS idx_tasks_started ON tasks(started_at);

		CREATE TABLE IF NOT EXISTS task_assessments (
			id INTEGER PRIMARY KEY AUTOINCREMENT,
			task_id TEXT NOT NULL,
			approved INTEGER NOT NULL,
			note TEXT,
			total_api_calls INTEGER,
			total_tokens INTEGER,
			total_cost_usd REAL,
			duration_seconds INTEGER,
			assessed_at TEXT DEFAULT (datetime('now')),
			FOREIGN KEY (task_id) REFERENCES tasks(id)
		);

		CREATE INDEX IF NOT EXISTS idx_assessments_task ON task_assessments(task_id);

		CREATE TABLE IF NOT EXISTS events (
			id INTEGER PRIMARY KEY AUTOINCREMENT,
			type TEXT NOT NULL,
			data TEXT NOT NULL,
			timestamp TEXT DEFAULT (datetime('now'))
		);

		CREATE INDEX IF NOT EXISTS idx_events_type ON events(type);
		CREATE INDEX IF NOT EXISTS idx_events_timestamp ON events(timestamp);

		-- v1.2: Model output statistics for baseline estimation
		CREATE TABLE IF NOT EXISTS model_output_stats (
			model TEXT PRIMARY KEY,
			total_calls INTEGER DEFAULT 0,
			total_output INTEGER DEFAULT 0,
			avg_output REAL DEFAULT 0,
			last_updated TEXT DEFAULT (datetime('now'))
		);
	`

	if _, err := db.Exec(tables); err != nil {
		return err
	}

	// Run migrations to add columns missing from pre-existing tables.
	// This must happen before creating indexes on those columns.
	if err := runMigrations(db); err != nil {
		return err
	}

	// Post-migration indexes (depend on columns added by runMigrations).
	postMigrationIndexes := `
		CREATE INDEX IF NOT EXISTS idx_api_calls_task ON api_calls(task_id);
		CREATE INDEX IF NOT EXISTS idx_api_calls_cost_ts ON api_calls(timestamp, cost_usd);
		CREATE INDEX IF NOT EXISTS idx_api_calls_project_timestamp ON api_calls(project_path, timestamp);
	`
	if _, err := db.Exec(postMigrationIndexes); err != nil {
		return err
	}

	// Prune old data to keep the database bounded (retain 180 days).
	if _, err := db.Exec("DELETE FROM api_calls WHERE timestamp < datetime('now', '-180 days')"); err != nil {
		log.Printf("db: prune warning: %v", err)
	}

	// Update query planner statistics after schema changes.
	_, err := db.Exec("ANALYZE")
	return err
}

// runMigrations handles schema upgrades for existing databases
func runMigrations(db *sql.DB) error {
	// Check if task_id column exists in api_calls
	rows, err := db.Query("PRAGMA table_info(api_calls)")
	if err != nil {
		return err
	}

	hasRequestID := false
	hasTaskID := false
	hasTabID := false
	hasProjectPath := false
	hasCacheCreationTokens := false
	hasCacheReadTokens := false
	hasReasoningTokens := false
	hasTTFT := false
	hasPricingVersion := false
	for rows.Next() {
		var cid int
		var name, ctype string
		var notnull, pk int
		var dflt sql.NullString
		if err := rows.Scan(&cid, &name, &ctype, &notnull, &dflt, &pk); err != nil {
			continue
		}
		switch name {
		case "request_id":
			hasRequestID = true
		case "task_id":
			hasTaskID = true
		case "tab_id":
			hasTabID = true
		case "project_path":
			hasProjectPath = true
		case "cache_creation_input_tokens":
			hasCacheCreationTokens = true
		case "cache_read_input_tokens":
			hasCacheReadTokens = true
		case "reasoning_output_tokens":
			hasReasoningTokens = true
		case "ttft_ms":
			hasTTFT = true
		case "pricing_version":
			hasPricingVersion = true
		}
	}
	if err := rows.Err(); err != nil {
		_ = rows.Close()
		return err
	}
	if err := rows.Close(); err != nil {
		return err
	}

	correlationMigrations := []struct {
		missing bool
		sql     string
	}{
		{!hasRequestID, "ALTER TABLE api_calls ADD COLUMN request_id TEXT"},
		{!hasTaskID, "ALTER TABLE api_calls ADD COLUMN task_id TEXT"},
		{!hasTabID, "ALTER TABLE api_calls ADD COLUMN tab_id TEXT"},
		{!hasProjectPath, "ALTER TABLE api_calls ADD COLUMN project_path TEXT"},
	}
	for _, migration := range correlationMigrations {
		if migration.missing {
			if _, err := db.Exec(migration.sql); err != nil {
				return err
			}
		}
	}

	// Each counter migrates on its own flag. Gating all three behind the
	// presence of cache_creation_input_tokens stranded databases that had it
	// but not the other two, and no later upgrade would ever add them.
	cacheTokenMigrations := []struct {
		missing bool
		sql     string
	}{
		{!hasCacheCreationTokens, "ALTER TABLE api_calls ADD COLUMN cache_creation_input_tokens INTEGER"},
		{!hasCacheReadTokens, "ALTER TABLE api_calls ADD COLUMN cache_read_input_tokens INTEGER"},
		{!hasReasoningTokens, "ALTER TABLE api_calls ADD COLUMN reasoning_output_tokens INTEGER"},
	}
	for _, migration := range cacheTokenMigrations {
		if migration.missing {
			if _, err := db.Exec(migration.sql); err != nil {
				return err
			}
		}
	}

	if !hasTTFT {
		_, _ = db.Exec("ALTER TABLE api_calls ADD COLUMN ttft_ms INTEGER DEFAULT 0")
	}

	if !hasPricingVersion {
		_, _ = db.Exec("ALTER TABLE api_calls ADD COLUMN pricing_version TEXT")
	}

	// v1.2 migrations: Add baseline fields to api_calls
	baselineMigrations := []string{
		"ALTER TABLE api_calls ADD COLUMN baseline_input_tokens INTEGER",
		"ALTER TABLE api_calls ADD COLUMN baseline_output_tokens INTEGER",
		"ALTER TABLE api_calls ADD COLUMN baseline_total_tokens INTEGER",
		"ALTER TABLE api_calls ADD COLUMN baseline_method TEXT",
		"ALTER TABLE api_calls ADD COLUMN baseline_version TEXT",
		"ALTER TABLE api_calls ADD COLUMN tokens_saved INTEGER",
	}
	for _, m := range baselineMigrations {
		_, _ = db.Exec(m) // Ignore errors for columns that may already exist
	}

	// v1.2: Add baseline fields to task_assessments
	assessmentMigrations := []string{
		"ALTER TABLE task_assessments ADD COLUMN baseline_total_tokens INTEGER",
		"ALTER TABLE task_assessments ADD COLUMN tokens_saved INTEGER",
		"ALTER TABLE task_assessments ADD COLUMN baseline_method TEXT",
	}
	for _, m := range assessmentMigrations {
		_, _ = db.Exec(m) // Ignore errors for columns that may already exist
	}

	// Create model_output_stats table if it doesn't exist (for older databases)
	_, _ = db.Exec(`
		CREATE TABLE IF NOT EXISTS model_output_stats (
			model TEXT PRIMARY KEY,
			total_calls INTEGER DEFAULT 0,
			total_output INTEGER DEFAULT 0,
			avg_output REAL DEFAULT 0,
			last_updated TEXT DEFAULT (datetime('now'))
		)
	`)

	return nil
}

// Health check for database
func (d *Database) Ping() error {
	return d.db.Ping()
}

// --- Task Methods ---

// saveTaskStart commits the replacement and its provisional calls together.
func (d *Database) saveTaskStart(task, prior *Task, pending []string) error {
	tx, err := d.db.Begin()
	if err != nil {
		return err
	}
	defer func() {
		if err := tx.Rollback(); err != nil && err != sql.ErrTxDone {
			reportTaskError("RollbackTaskStart", err)
		}
	}()
	if prior != nil {
		if err := updateTask(tx, prior); err != nil {
			return err
		}
	}
	if err := insertTask(tx, task); err != nil {
		return err
	}
	if err := assignPendingCalls(tx, pending, task.ID); err != nil {
		return err
	}
	return tx.Commit()
}

type taskWriter interface {
	Exec(string, ...any) (sql.Result, error)
}

func insertTask(tx *sql.Tx, task *Task) error {
	var completedAt *string
	if task.CompletedAt != nil {
		s := task.CompletedAt.UTC().Format(time.RFC3339)
		completedAt = &s
	}

	_, err := tx.Exec(`
		INSERT INTO tasks (
			id, candidate_id, tab_id, session_id, project_path,
			name, state, start_method, trigger, started_at, completed_at
		) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
	`,
		task.ID,
		task.CandidateID,
		task.TabID,
		task.SessionID,
		task.ProjectPath,
		task.Name,
		string(task.State),
		string(task.StartMethod),
		string(task.Trigger),
		task.StartedAt.UTC().Format(time.RFC3339),
		completedAt,
	)
	return err
}

// UpdateTask updates an existing task record
func (d *Database) UpdateTask(task *Task) error {
	return updateTask(d.db, task)
}

func updateTask(writer taskWriter, task *Task) error {
	var completedAt *string
	if task.CompletedAt != nil {
		s := task.CompletedAt.UTC().Format(time.RFC3339)
		completedAt = &s
	}

	result, err := writer.Exec(`
		UPDATE tasks SET
			name = ?,
			state = ?,
			completed_at = ?
		WHERE id = ?
	`,
		task.Name,
		string(task.State),
		completedAt,
		task.ID,
	)
	if err != nil {
		return err
	}
	rows, err := result.RowsAffected()
	if err == nil && rows != 1 {
		return sql.ErrNoRows
	}
	return err
}

// GetTaskMetrics returns aggregated metrics for a task
func (d *Database) GetTaskMetrics(taskID string) (*TaskMetrics, error) {
	row := d.db.QueryRow(`
		SELECT
			COUNT(*) as total_calls,
			COALESCE(SUM(input_tokens + output_tokens), 0) as total_tokens,
			COALESCE(SUM(cost_usd), 0) as total_cost
		FROM api_calls
		WHERE task_id = ?
	`, taskID)

	var metrics TaskMetrics
	err := row.Scan(&metrics.TotalCalls, &metrics.TotalTokens, &metrics.TotalCost)
	if err != nil {
		return nil, err
	}
	return &metrics, nil
}

// updateCallTasks keeps the SQL and parameter count independent of batch size.
func (d *Database) updateCallTasks(ids []string, taskID string) error {
	return assignPendingCalls(d.db, ids, taskID)
}

func assignPendingCalls(writer taskWriter, ids []string, taskID string) error {
	if len(ids) == 0 {
		return nil
	}
	encoded, err := json.Marshal(ids)
	if err != nil {
		return err
	}
	_, err = writer.Exec("UPDATE api_calls SET task_id = ? WHERE id IN (SELECT value FROM json_each(?))", taskID, string(encoded))
	return err
}

// InsertAPICallWithTask inserts an API call with task correlation
func (d *Database) InsertAPICallWithTask(record *APICallRecord, taskID, tabID, projectPath string) (int64, error) {
	if record.RequestID == "" {
		record.RequestID = rand.Text()
	}
	var result sql.Result
	err := retryOnBusy(func() error {
		var execErr error
		result, execErr = d.db.Exec(`
		INSERT INTO api_calls (
			request_id, session_id, provider, model, endpoint,
			input_tokens, output_tokens,
			cache_creation_input_tokens, cache_read_input_tokens, reasoning_output_tokens,
			latency_ms, ttft_ms, status_code,
			cost_usd, pricing_version, timestamp, error_message, task_id, tab_id, project_path
		) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
	`,
			record.RequestID,
			record.SessionID,
			string(record.Provider),
			record.Model,
			record.Endpoint,
			record.InputTokens,
			record.OutputTokens,
			record.CacheCreationInputTokens,
			record.CacheReadInputTokens,
			record.ReasoningOutputTokens,
			record.LatencyMs,
			record.TTFTMs,
			record.StatusCode,
			record.CostUSD,
			record.PricingVersion,
			record.Timestamp.UTC().Format(time.RFC3339),
			record.ErrorMessage,
			taskID,
			tabID,
			projectPath,
		)
		return execErr
	})
	if err != nil {
		return 0, err
	}
	return result.LastInsertId()
}

// InsertEvent stores an event in the database
func (d *Database) InsertEvent(eventType string, data []byte) error {
	_, err := d.db.Exec(`
		INSERT INTO events (type, data, timestamp)
		VALUES (?, ?, datetime('now'))
	`, eventType, string(data))
	return err
}

// GetEvents retrieves recent events with pagination
func (d *Database) GetEvents(limit, offset int) ([]Event, int, error) {
	if err := validatePageLimit(limit); err != nil {
		return nil, 0, err
	}
	// Get total count
	var total int
	err := d.db.QueryRow(`SELECT COUNT(*) FROM events`).Scan(&total)
	if err != nil {
		return nil, 0, err
	}

	// Get events
	rows, err := d.db.Query(`
		SELECT type, data, timestamp
		FROM events
		ORDER BY timestamp DESC
		LIMIT ? OFFSET ?
	`, limit, offset)
	if err != nil {
		return nil, 0, err
	}
	defer func() { _ = rows.Close() }()

	var events []Event
	for rows.Next() {
		var eventType, data, timestamp string
		if err := rows.Scan(&eventType, &data, &timestamp); err != nil {
			return nil, 0, fmt.Errorf("scan event: %w", err)
		}

		var eventData interface{}
		if err := json.Unmarshal([]byte(data), &eventData); err != nil {
			return nil, 0, fmt.Errorf("decode event data: %w", err)
		}

		events = append(events, Event{
			Type:      eventType,
			Data:      eventData,
			Timestamp: timestamp,
		})
	}

	return events, total, rows.Err()
}

// --- v1.2 Baseline Methods ---

// InsertAPICallWithBaseline inserts an API call with task and baseline data
func (d *Database) InsertAPICallWithBaseline(record *APICallRecord, taskID, tabID, projectPath string, baseline *BaselineEstimate) (int64, error) {
	if record.RequestID == "" {
		record.RequestID = rand.Text()
	}
	var baselineInput, baselineOutput, baselineTotal, tokensSaved *int
	var baselineMethod, baselineVersion *string

	if baseline != nil {
		baselineInput = &baseline.InputTokens
		baselineOutput = &baseline.OutputTokens
		baselineTotal = &baseline.TotalTokens
		tokensSaved = &baseline.TokensSaved
		method := string(baseline.Method)
		baselineMethod = &method
		baselineVersion = &baseline.Version
	}

	var result sql.Result
	err := retryOnBusy(func() error {
		var execErr error
		result, execErr = d.db.Exec(`
		INSERT INTO api_calls (
			request_id, session_id, provider, model, endpoint,
			input_tokens, output_tokens,
			cache_creation_input_tokens, cache_read_input_tokens, reasoning_output_tokens,
			latency_ms, ttft_ms, status_code,
			cost_usd, pricing_version, timestamp, error_message, task_id, tab_id, project_path,
			baseline_input_tokens, baseline_output_tokens, baseline_total_tokens,
			baseline_method, baseline_version, tokens_saved
		) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
	`,
			record.RequestID,
			record.SessionID,
			string(record.Provider),
			record.Model,
			record.Endpoint,
			record.InputTokens,
			record.OutputTokens,
			record.CacheCreationInputTokens,
			record.CacheReadInputTokens,
			record.ReasoningOutputTokens,
			record.LatencyMs,
			record.TTFTMs,
			record.StatusCode,
			record.CostUSD,
			record.PricingVersion,
			record.Timestamp.UTC().Format(time.RFC3339),
			record.ErrorMessage,
			taskID,
			tabID,
			projectPath,
			baselineInput,
			baselineOutput,
			baselineTotal,
			baselineMethod,
			baselineVersion,
			tokensSaved,
		)
		return execErr
	})
	if err != nil {
		return 0, err
	}
	return result.LastInsertId()
}

// GetTaskBaselineMetrics returns aggregated baseline metrics for a task
func (d *Database) GetTaskBaselineMetrics(taskID string) (*TaskBaselineMetrics, error) {
	row := d.db.QueryRow(`
		SELECT
			COALESCE(SUM(baseline_total_tokens), 0) as baseline_total,
			COALESCE(SUM(tokens_saved), 0) as tokens_saved,
			COUNT(*) as baseline_count
		FROM api_calls
		WHERE task_id = ? AND baseline_method = ? AND baseline_version = ?
	`, taskID, BaselineMethodContextPack, BaselineVersion)

	var metrics TaskBaselineMetrics
	err := row.Scan(&metrics.BaselineTotalTokens, &metrics.TokensSaved, &metrics.BaselineCallCount)
	if err != nil {
		return nil, err
	}
	return &metrics, nil
}

// TaskBaselineMetrics contains baseline aggregation for a task
type TaskBaselineMetrics struct {
	BaselineTotalTokens int
	TokensSaved         int
	BaselineCallCount   int
}

// saveAssessment publishes both database changes or neither.
func (d *Database) saveAssessment(assessment *TaskAssessment, baseline *TaskBaselineMetrics) error {
	approved := 0
	if assessment.Approved {
		approved = 1
	}

	var baselineTotal, tokensSaved *int
	var baselineMethod *string
	if baseline != nil && baseline.BaselineCallCount > 0 {
		baselineTotal = &baseline.BaselineTotalTokens
		tokensSaved = &baseline.TokensSaved
		method := "aggregated"
		baselineMethod = &method
	}

	tx, err := d.db.Begin()
	if err != nil {
		return err
	}
	defer func() {
		if err := tx.Rollback(); err != nil && err != sql.ErrTxDone {
			reportTaskError("RollbackAssessment", err)
		}
	}()
	_, err = tx.Exec(`
		INSERT INTO task_assessments (
			task_id, approved, note, total_api_calls,
			total_tokens, total_cost_usd, duration_seconds, assessed_at,
			baseline_total_tokens, tokens_saved, baseline_method
		) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
	`,
		assessment.TaskID,
		approved,
		assessment.Note,
		assessment.TotalAPICalls,
		assessment.TotalTokens,
		assessment.TotalCostUSD,
		assessment.DurationSeconds,
		assessment.AssessedAt.UTC().Format(time.RFC3339),
		baselineTotal,
		tokensSaved,
		baselineMethod,
	)
	if err != nil {
		return err
	}
	result, err := tx.Exec("UPDATE tasks SET state = ?, completed_at = ? WHERE id = ? AND state = ?", string(TaskStateCompleted), assessment.AssessedAt.UTC().Format(time.RFC3339), assessment.TaskID, string(TaskStateActive))
	if err != nil {
		return err
	}
	rows, err := result.RowsAffected()
	if err != nil {
		return err
	}
	if rows != 1 {
		return sql.ErrNoRows
	}
	return tx.Commit()
}
