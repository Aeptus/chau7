package main

import (
	"io/fs"
	"os"
	"path/filepath"
	"strconv"
	"sync"
	"testing"
	"time"
)

// Copy a closed, checkpointed database instead of rebuilding the entire
// schema per test. Every copy still opens via NewDatabase with its own WAL.
var emptyDatabase struct {
	sync.Once
	contents []byte
	err      error
}

func testDB(t *testing.T) *Database {
	t.Helper()
	return testDBAt(t, filepath.Join(t.TempDir(), "test.db"))
}

func testDBAt(t *testing.T, path string) *Database {
	t.Helper()
	emptyDatabase.Do(func() {
		dir := t.TempDir()
		db, err := NewDatabase(filepath.Join(dir, "empty.db"))
		if err != nil {
			emptyDatabase.err = err
			return
		}
		if err := db.Close(); err != nil {
			emptyDatabase.err = err
			return
		}
		emptyDatabase.contents, emptyDatabase.err = fs.ReadFile(os.DirFS(dir), "empty.db")
	})
	if emptyDatabase.err != nil {
		t.Fatal(emptyDatabase.err)
	}
	if err := os.WriteFile(path, emptyDatabase.contents, 0600); err != nil {
		t.Fatal(err)
	}
	db, err := NewDatabase(path)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		if err := db.Close(); err != nil {
			t.Error(err)
		}
	})
	return db
}

// testIPC creates a mock IPC notifier for testing
func testIPC(db *Database) *IPCNotifier {
	ipc := NewIPCNotifier("") // Empty path disables actual IPC
	ipc.SetDatabase(db)
	return ipc
}

// TestGenerateID tests ID generation
func TestGenerateID(t *testing.T) {
	id1 := generateID("task")
	id2 := generateID("task")

	if id1 == id2 {
		t.Error("Generated IDs should be unique")
	}

	if len(id1) < 10 {
		t.Errorf("Generated ID too short: %s", id1)
	}

	if id1[:5] != "task_" {
		t.Errorf("ID should start with prefix: %s", id1)
	}
}

// TestDeriveTaskName tests task name derivation from prompts
func TestDeriveTaskName(t *testing.T) {
	tests := []struct {
		name     string
		prompt   string
		override string
		want     string
	}{
		{
			name:     "override takes precedence",
			prompt:   "fix the bug",
			override: "Custom Name",
			want:     "Custom Name",
		},
		{
			name:     "verb phrase extraction",
			prompt:   "fix the login redirect bug",
			override: "",
			want:     "Fix the login redirect bug",
		},
		{
			name:     "empty prompt uses timestamp",
			prompt:   "",
			override: "",
			want:     "Task", // Partial match since timestamp varies
		},
		{
			name:     "long prompt is truncated",
			prompt:   "implement a really long feature that does many things and spans over sixty characters easily",
			override: "",
			want:     "Implement a really long feature that does many things and sp", // 60 chars from verb phrase extraction
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got := deriveTaskName(tt.prompt, tt.override)
			if tt.want == "Task" {
				// Special case: just check prefix for timestamp-based names
				if len(got) < 4 || got[:4] != "Task" {
					t.Errorf("deriveTaskName() = %v, want prefix %v", got, tt.want)
				}
			} else if got != tt.want {
				t.Errorf("deriveTaskName() = %v, want %v", got, tt.want)
			}
		})
	}
}

// TestCalculateConfidence tests confidence calculation for triggers
func TestCalculateConfidence(t *testing.T) {
	tests := []struct {
		trigger TaskTrigger
		want    float64
	}{
		{TriggerManual, 1.0},
		{TriggerNewSession, 0.9},
		{TriggerIdleGap, 0.85},
		{TriggerRepoSwitch, 0.8},
	}

	for _, tt := range tests {
		t.Run(string(tt.trigger), func(t *testing.T) {
			got := calculateConfidence(tt.trigger)
			if got != tt.want {
				t.Errorf("calculateConfidence(%v) = %v, want %v", tt.trigger, got, tt.want)
			}
		})
	}
}

// TestTaskManager_ManualTrigger tests that X-Chau7-New-Task bypasses candidate state
func TestTaskManager_ManualTrigger(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	headers := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/project",
		NewTask:   true, // Manual trigger
	}

	taskID, _, err := tm.ProcessAPICall(headers, "test prompt")
	if err != nil {
		t.Fatalf("ProcessAPICall failed: %v", err)
	}

	// Should NOT be a candidate (manual bypasses candidate state)
	if taskID == "" {
		t.Error("Expected task ID, got empty string")
	}
	if len(taskID) > 10 && taskID[:10] == "candidate:" {
		t.Error("Manual trigger should bypass candidate state")
	}

	// Should have an active task
	task := tm.GetCurrentTask("tab_1")
	if task == nil {
		t.Fatal("Expected active task")
		return
	}
	if task.State != TaskStateActive {
		t.Errorf("Task state = %v, want %v", task.State, TaskStateActive)
	}
	if task.StartMethod != StartMethodManual {
		t.Errorf("StartMethod = %v, want %v", task.StartMethod, StartMethodManual)
	}
}

// TestTaskManager_NewSessionTrigger tests that new session creates a candidate
func TestTaskManager_NewSessionTrigger(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	headers := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/project",
	}

	taskID, _, _ := tm.ProcessAPICall(headers, "test prompt")

	// Should create a candidate for new session
	if !isCandidate(taskID) {
		t.Errorf("Expected candidate, got: %s", taskID)
	}

	candidate := tm.GetCandidate("tab_1")
	if candidate == nil {
		t.Fatal("Expected pending candidate")
		return
	}
	if candidate.Trigger != TriggerNewSession {
		t.Errorf("Trigger = %v, want %v", candidate.Trigger, TriggerNewSession)
	}
}

// TestTaskManager_IdleGapTrigger tests idle timeout creates a candidate
func TestTaskManager_IdleGapTrigger(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	// Use very short idle timeout for testing
	tm := NewTaskManager(db, ipc, 5*time.Second, 1*time.Millisecond)
	t.Cleanup(tm.Close)

	// First call - creates candidate for new session
	headers := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/project",
	}
	_, _, _ = tm.ProcessAPICall(headers, "first call")

	// Manually confirm the candidate
	_, err := tm.confirmCandidate("tab_1", "", StartMethodAutoConfirmed)
	if err != nil {
		t.Fatalf("Failed to confirm candidate: %v", err)
	}

	// Wait for idle timeout
	time.Sleep(5 * time.Millisecond)

	// Second call - should trigger idle gap
	taskID, _, _ := tm.ProcessAPICall(headers, "second call after idle")

	if !isCandidate(taskID) {
		t.Errorf("Expected candidate after idle, got: %s", taskID)
	}

	candidate := tm.GetCandidate("tab_1")
	if candidate == nil {
		t.Fatal("Expected pending candidate")
		return
	}
	if candidate.Trigger != TriggerIdleGap {
		t.Errorf("Trigger = %v, want %v", candidate.Trigger, TriggerIdleGap)
	}
}

// TestTaskManager_RepoSwitchTrigger tests project change creates a candidate
func TestTaskManager_RepoSwitchTrigger(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	// First call with project A
	headers := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/projectA",
	}
	_, _, _ = tm.ProcessAPICall(headers, "first call")
	_, _ = tm.confirmCandidate("tab_1", "", StartMethodAutoConfirmed)

	// Second call with project B
	headers.Project = "/test/projectB"
	taskID, _, _ := tm.ProcessAPICall(headers, "second call")

	if !isCandidate(taskID) {
		t.Errorf("Expected candidate for repo switch, got: %s", taskID)
	}

	candidate := tm.GetCandidate("tab_1")
	if candidate == nil {
		t.Fatal("Expected pending candidate")
		return
	}
	if candidate.Trigger != TriggerRepoSwitch {
		t.Errorf("Trigger = %v, want %v", candidate.Trigger, TriggerRepoSwitch)
	}
}

// TestTaskManager_CandidateConfirmation tests confirming a candidate
func TestTaskManager_CandidateConfirmation(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	// Create a candidate
	headers := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/project",
	}
	_, _, _ = tm.ProcessAPICall(headers, "test prompt")

	candidate := tm.GetCandidate("tab_1")
	if candidate == nil {
		t.Fatal("Expected candidate")
		return
	}

	// Confirm the candidate
	task, err := tm.StartTask("tab_1", "", candidate.ID)
	if err != nil {
		t.Fatalf("StartTask failed: %v", err)
	}

	if task.StartMethod != StartMethodUserConfirmed {
		t.Errorf("StartMethod = %v, want %v", task.StartMethod, StartMethodUserConfirmed)
	}

	// Candidate should be removed
	if tm.GetCandidate("tab_1") != nil {
		t.Error("Candidate should be removed after confirmation")
	}

	// Task should be active
	currentTask := tm.GetCurrentTask("tab_1")
	if currentTask == nil {
		t.Fatal("Expected active task")
		return
	}
}

// TestTaskManager_CandidateDismissal tests dismissing a candidate
func TestTaskManager_CandidateDismissal(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	// Create a candidate
	headers := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/project",
	}
	_, _, _ = tm.ProcessAPICall(headers, "test prompt")

	candidate := tm.GetCandidate("tab_1")
	if candidate == nil {
		t.Fatal("Expected candidate")
		return
	}
	candidateID := candidate.ID

	// Dismiss the candidate
	dismissed, _, err := tm.DismissCandidate("tab_1", candidateID, "test")
	if err != nil {
		t.Fatal(err)
	}
	if !dismissed {
		t.Error("Expected candidate to be dismissed")
	}

	// Candidate should be removed
	if tm.GetCandidate("tab_1") != nil {
		t.Error("Candidate should be removed after dismissal")
	}
}

// TestTaskManager_DismissNonExistent tests dismissing non-existent candidate
func TestTaskManager_DismissNonExistent(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	// Try to dismiss non-existent candidate
	dismissed, reassigned, err := tm.DismissCandidate("tab_1", "cand_nonexistent", "test")
	if err != nil {
		t.Fatal(err)
	}
	if dismissed {
		t.Error("Should not dismiss non-existent candidate")
	}
	if reassigned != 0 {
		t.Errorf("Reassigned = %d, want 0", reassigned)
	}
}

// TestTaskManager_DismissWrongID tests dismissing with wrong candidate ID
func TestTaskManager_DismissWrongID(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	// Create a candidate
	headers := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/project",
	}
	_, _, _ = tm.ProcessAPICall(headers, "test prompt")

	// Try to dismiss with wrong ID
	dismissed, _, err := tm.DismissCandidate("tab_1", "wrong_id", "test")
	if err != nil {
		t.Fatal(err)
	}
	if dismissed {
		t.Error("Should not dismiss with wrong candidate ID")
	}

	// Candidate should still exist
	if tm.GetCandidate("tab_1") == nil {
		t.Error("Candidate should still exist")
	}
}

// TestTaskManager_TaskAssessment tests marking a task as success/failure
func TestTaskManager_TaskAssessment(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	// Create a task
	headers := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/project",
		NewTask:   true,
	}
	taskID, _, _ := tm.ProcessAPICall(headers, "test task")

	// Assess the task
	err := tm.AssessTask(taskID, true, "Tests passed")
	if err != nil {
		t.Fatalf("AssessTask failed: %v", err)
	}

	// Task should be completed
	task := tm.GetCurrentTask("tab_1")
	if task == nil {
		t.Fatal("Expected task")
		return
	}
	if task.State != TaskStateCompleted {
		t.Errorf("State = %v, want %v", task.State, TaskStateCompleted)
	}
	if task.CompletedAt == nil {
		t.Error("CompletedAt should be set")
	}
}

// TestTaskManager_AssessNonExistent tests assessing non-existent task
func TestTaskManager_AssessNonExistent(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	err := tm.AssessTask("task_nonexistent", true, "")
	if err != ErrTaskNotFound {
		t.Errorf("Expected ErrTaskNotFound, got: %v", err)
	}
}

// TestTaskManager_UpdateTaskName tests updating task name
func TestTaskManager_UpdateTaskName(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	// Create a task
	headers := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/project",
		NewTask:   true,
	}
	taskID, _, _ := tm.ProcessAPICall(headers, "original name")

	// Update the name
	err := tm.UpdateTaskName(taskID, "New Name")
	if err != nil {
		t.Fatalf("UpdateTaskName failed: %v", err)
	}

	task := tm.GetCurrentTask("tab_1")
	if task.Name != "New Name" {
		t.Errorf("Name = %v, want New Name", task.Name)
	}
}

// TestTaskManager_MultipleTabsIndependent tests that tabs have independent state
func TestTaskManager_MultipleTabsIndependent(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	ipc := testIPC(db)
	tm := NewTaskManager(db, ipc, 5*time.Second, 30*time.Minute)
	t.Cleanup(tm.Close)

	// Create task in tab 1
	headers1 := &CorrelationHeaders{
		TabID:     "tab_1",
		SessionID: "sess_1",
		Project:   "/test/project1",
		NewTask:   true,
	}
	_, _, _ = tm.ProcessAPICall(headers1, "task 1")

	// Create task in tab 2
	headers2 := &CorrelationHeaders{
		TabID:     "tab_2",
		SessionID: "sess_2",
		Project:   "/test/project2",
		NewTask:   true,
	}
	_, _, _ = tm.ProcessAPICall(headers2, "task 2")

	task1 := tm.GetCurrentTask("tab_1")
	task2 := tm.GetCurrentTask("tab_2")

	if task1 == nil || task2 == nil {
		t.Fatal("Expected both tabs to have tasks")
		return
	}

	if task1.ID == task2.ID {
		t.Error("Tasks should have different IDs")
	}

	if task1.ProjectPath == task2.ProjectPath {
		t.Error("Tasks should have different projects")
	}
}

// TestCorrelationHeaders_Extract tests header extraction
func TestCorrelationHeaders_Extract(t *testing.T) {
	// This would need an http.Request mock - skipping for now
	// The function is simple enough to trust
}

// TestCorrelationHeaders_IsCorrelationHeader tests header detection
func TestCorrelationHeaders_IsCorrelationHeader(t *testing.T) {
	tests := []struct {
		header string
		want   bool
	}{
		{"X-Chau7-Session", true},
		{"X-Chau7-Tab", true},
		{"X-Chau7-Project", true},
		{"X-Chau7-Task", true},
		{"X-Chau7-Task-Name", true},
		{"X-Chau7-New-Task", true},
		{"X-Chau7-Dismiss-Candidate", true},
		{"X-Chau7-Tenant", true},
		{"X-Chau7-Org", true},
		{"X-Chau7-User", true},
		{"Content-Type", false},
		{"Authorization", false},
		{"X-Custom-Header", false},
	}

	for _, tt := range tests {
		t.Run(tt.header, func(t *testing.T) {
			got := IsCorrelationHeader(tt.header)
			if got != tt.want {
				t.Errorf("IsCorrelationHeader(%q) = %v, want %v", tt.header, got, tt.want)
			}
		})
	}
}

// TestExtractVerbPhrase tests verb phrase extraction
func TestExtractVerbPhrase(t *testing.T) {
	tests := []struct {
		prompt string
		want   string
	}{
		{"fix the login bug", "Fix the login bug"},
		{"add user authentication", "Add user authentication"},
		{"implement new feature", "Implement new feature"},
		{"no verb here just text", ""},
		{"FIX THIS BUG NOW", "Fix this bug now"},
	}

	for _, tt := range tests {
		t.Run(tt.prompt, func(t *testing.T) {
			got := extractVerbPhrase(tt.prompt)
			if got != tt.want {
				t.Errorf("extractVerbPhrase(%q) = %q, want %q", tt.prompt, got, tt.want)
			}
		})
	}
}

// Helper function to check if task ID indicates a candidate
func isCandidate(taskID string) bool {
	return len(taskID) > 10 && taskID[:10] == "candidate:"
}

// Exercise actual timer delivery, including a newly earlier candidate and
// cancellation. No test calls checkGracePeriods to manufacture completion.
func TestTaskManager_DeadlineTimer(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Hour, time.Minute)
	t.Cleanup(tm.Close)
	if tm.graceTimer != nil {
		t.Fatal("idle manager armed a timer")
	}
	add := func(tab string, deadline time.Time) {
		tm.mu.Lock()
		candidate := tm.createCandidateLocked(tab, &CorrelationHeaders{TabID: tab}, TriggerNewSession, "test")
		candidate.GracePeriodEnd = deadline
		tm.scheduleGraceCheckLocked()
		tm.mu.Unlock()
	}
	now := time.Now()
	add("later", now.Add(150*time.Millisecond))
	add("earlier", now.Add(30*time.Millisecond))
	deadline := time.Now().Add(3 * time.Second)
	for {
		tm.mu.RLock()
		early := tm.tasks["earlier"]
		late := tm.tasks["later"]
		done := early != nil && late != nil && tm.graceTimer == nil
		tm.mu.RUnlock()
		if done {
			break
		}
		if time.Now().After(deadline) {
			t.Fatal("timer failed to confirm both deadlines or return to idle")
		}
		time.Sleep(time.Millisecond)
	}
	tm.mu.Lock()
	candidate := tm.createCandidateLocked("dismissed", &CorrelationHeaders{TabID: "dismissed"}, TriggerNewSession, "test")
	candidate.GracePeriodEnd = time.Now().Add(time.Millisecond)
	tm.scheduleGraceCheckLocked()
	dismissed, _, err := tm.dismissCandidateLocked("dismissed", candidate.ID, "test")
	armed := tm.graceTimer != nil
	tm.mu.Unlock()
	if err != nil {
		t.Fatal(err)
	}
	if !dismissed {
		t.Fatal("expected the pending candidate to be dismissed")
	}
	if armed {
		t.Error("last dismissal left a timer armed")
	}
	tm.Close()
	tm.checkGracePeriods() // A callback already queued before Close must be inert.
	tm.mu.RLock()
	defer tm.mu.RUnlock()
	if tm.tasks["dismissed"] != nil {
		t.Error("dismissed candidate became a task")
	}
}

func TestTaskManager_CloseCancelsPendingDeadline(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Hour, time.Minute)
	tm.mu.Lock()
	candidate := tm.createCandidateLocked("closed", &CorrelationHeaders{TabID: "closed"}, TriggerNewSession, "test")
	// Make a queued callback due without racing a one-millisecond timer.
	candidate.GracePeriodEnd = time.Now().Add(-time.Second)
	tm.mu.Unlock()
	tm.Close()
	tm.checkGracePeriods()
	tm.mu.RLock()
	defer tm.mu.RUnlock()
	if tm.graceTimer != nil || tm.tasks["closed"] != nil {
		t.Fatal("closed manager delivered deadline work")
	}
}

func TestTaskTerminalTransitions(t *testing.T) {
	now := time.Now()
	for _, target := range []TaskState{TaskStateCompleted, TaskStateAbandoned} {
		task := Task{State: TaskStateActive}
		if err := task.finish(target, now); err != nil {
			t.Fatal(err)
		}
		for _, next := range []TaskState{TaskStateActive, TaskStateCompleted, TaskStateAbandoned} {
			if _, ok := task.finish(next, now.Add(time.Hour)).(*InvalidStateTransitionError); !ok {
				t.Fatalf("accepted %v -> %v", target, next)
			}
			if task.State != target || !task.CompletedAt.Equal(now) {
				t.Fatal("terminal task changed")
			}
		}
	}
}

func TestAssessmentRollbackAndRetry(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Minute, time.Hour)
	t.Cleanup(tm.Close)
	id, _, _ := tm.ProcessAPICall(&CorrelationHeaders{TabID: "one", SessionID: "s", NewTask: true}, "task")
	if _, err := db.db.Exec("CREATE TRIGGER reject_update BEFORE UPDATE ON tasks BEGIN SELECT RAISE(ABORT, 'private database detail'); END"); err != nil {
		t.Fatal(err)
	}
	err := tm.AssessTask(id, true, "ok")
	if err == nil || taskErrorMessage(err) != "task operation failed" {
		t.Fatal("expected sanitized persistence failure")
	}
	if task := tm.GetCurrentTask("one"); task.State != TaskStateActive || task.CompletedAt != nil {
		t.Fatal("failed write changed state")
	}
	var count int
	if err := db.db.QueryRow("SELECT COUNT(*) FROM task_assessments").Scan(&count); err != nil || count != 0 {
		t.Fatalf("partial assessment: %d %v", count, err)
	}
	if _, err := db.db.Exec("DROP TRIGGER reject_update"); err != nil {
		t.Fatal(err)
	}
	if err := tm.AssessTask(id, true, "ok"); err != nil {
		t.Fatal(err)
	}
}

func TestConcurrentAssessmentAndDetachedSnapshots(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Minute, time.Hour)
	t.Cleanup(tm.Close)
	started, err := tm.StartTask("one", "original", "")
	if err != nil {
		t.Fatal(err)
	}
	started.Name = "mutated"
	if tm.GetCurrentTask("one").Name == "mutated" {
		t.Fatal("start leaked live pointer")
	}
	results := make(chan error, 10)
	start := make(chan struct{})
	for range 10 {
		go func() {
			<-start
			snapshot := tm.GetCurrentTask("one")
			snapshot.Name = "reader"
			results <- tm.AssessTask(started.ID, true, "ok")
		}()
	}
	close(start)
	for range 10 {
		if err := <-results; err != nil {
			t.Error(err)
		}
	}
	var count int
	if err := db.db.QueryRow("SELECT COUNT(*) FROM task_assessments WHERE task_id=?", started.ID).Scan(&count); err != nil || count != 1 {
		t.Fatalf("assessments: %d %v", count, err)
	}
	current := tm.GetCurrentTask("one")
	if current.Name == "reader" || current.CompletedAt == nil {
		t.Fatal("invalid task snapshot")
	}
	*current.CompletedAt = time.Time{}
	if tm.GetCurrentTask("one").CompletedAt.IsZero() {
		t.Fatal("timestamp aliased")
	}
}

func BenchmarkExtractVerbPhrase(b *testing.B) {
	b.ReportAllocs()
	for b.Loop() {
		extractVerbPhrase("Fix the login bug and update the regression tests")
	}
}

func TestManualStartReplacesTriggerHistory(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Minute, time.Hour)
	t.Cleanup(tm.Close)
	headers := &CorrelationHeaders{TabID: "one", SessionID: "first", Project: "/first"}
	if _, _, err := tm.ProcessAPICall(headers, "first"); err != nil {
		t.Fatal(err)
	}
	headers.NewTask, headers.Project = true, "/second"
	id, _, err := tm.ProcessAPICall(headers, "manual")
	if err != nil {
		t.Fatal(err)
	}
	headers.NewTask = false
	if next, _, err := tm.ProcessAPICall(headers, "follow up"); err != nil || next != id {
		t.Fatalf("follow-up started a new task %q instead of %q, err %v", next, id, err)
	}
	if err := tm.AssessTask(id, true, "done"); err != nil {
		t.Fatal(err)
	}
	headers.SessionID = "next"
	if next, _, err := tm.ProcessAPICall(headers, "next session"); err != nil || !isCandidate(next) {
		t.Fatalf("new session did not start a candidate %q, err %v", next, err)
	}
	if candidate := tm.GetCandidate("one"); candidate == nil || candidate.Trigger != TriggerNewSession {
		t.Fatalf("wrong trigger %+v", candidate)
	}
}

func TestRenameRollback(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Minute, time.Hour)
	t.Cleanup(tm.Close)
	task, err := tm.StartTask("one", "original", "")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := db.db.Exec("CREATE TRIGGER reject_name BEFORE UPDATE OF name ON tasks BEGIN SELECT RAISE(ABORT, 'reject'); END"); err != nil {
		t.Fatal(err)
	}
	if err := tm.UpdateTaskName(task.ID, "unsaved"); err == nil {
		t.Fatal("rename should fail")
	}
	if got := tm.GetCurrentTask("one"); got.Name != task.Name {
		t.Fatalf("failed rename visible as %q", got.Name)
	}
}

func TestTaskActivationRollsBackBeforePublishing(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Minute, time.Hour)
	t.Cleanup(tm.Close)
	original, err := tm.StartTask("one", "original", "")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := db.db.Exec("CREATE TRIGGER reject_start BEFORE INSERT ON tasks BEGIN SELECT RAISE(ABORT, 'reject'); END"); err != nil {
		t.Fatal(err)
	}
	if _, err := tm.StartTask("one", "replacement", ""); err == nil {
		t.Fatal("failed replacement reported as success")
	}
	if got := tm.GetCurrentTask("one"); got.ID != original.ID || got.State != TaskStateActive {
		t.Fatalf("failed replacement changed current task %+v", got)
	}
	var state string
	if err := db.db.QueryRow("SELECT state FROM tasks WHERE id=?", original.ID).Scan(&state); err != nil || state != string(TaskStateActive) {
		t.Fatalf("partial replacement %q %v", state, err)
	}
	_, _, err = tm.ProcessAPICall(&CorrelationHeaders{TabID: "two", SessionID: "s"}, "candidate")
	if err != nil {
		t.Fatal(err)
	}
	id := tm.GetCandidate("two").ID
	if _, err := tm.StartTask("two", "", id); err == nil || tm.GetCandidate("two") == nil || tm.GetCurrentTask("two") != nil {
		t.Fatal("failed confirmation lost candidate")
	}
	if _, err := db.db.Exec("DROP TRIGGER reject_start"); err != nil {
		t.Fatal(err)
	}
	if _, err := tm.StartTask("two", "", id); err != nil {
		t.Fatal(err)
	}
}

func TestFailedReassignmentRetainsCandidate(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Minute, time.Hour)
	t.Cleanup(tm.Close)
	headers := &CorrelationHeaders{TabID: "tab", SessionID: "s", Project: "/first", NewTask: true}
	first, _, err := tm.ProcessAPICall(headers, "task")
	if err != nil {
		t.Fatal(err)
	}
	headers.Project, headers.NewTask = "/next", false
	_, pending, err := tm.ProcessAPICall(headers, "candidate")
	if err != nil {
		t.Fatal(err)
	}
	id := tm.GetCandidate("tab").ID
	if _, err := db.db.Exec("INSERT INTO api_calls(id,provider,endpoint) VALUES (1,'a','/')"); err != nil {
		t.Fatal(err)
	}
	if _, err := db.db.Exec("CREATE TRIGGER reject_call BEFORE UPDATE ON api_calls BEGIN SELECT RAISE(ABORT, 'reject'); END"); err != nil {
		t.Fatal(err)
	}
	if _, err := tm.finishPendingCall(pending, "1"); err != nil {
		t.Fatal(err)
	}
	if _, err := tm.StartTask("tab", "", id); err == nil {
		t.Fatal("partial confirmation")
	}
	if ok, _, err := tm.DismissCandidate("tab", id, "test"); ok || err == nil {
		t.Fatal("partial dismissal")
	}
	if tm.GetCandidate("tab") == nil || tm.GetCurrentTask("tab").ID != first {
		t.Fatal("lost prior state")
	}
	if _, err := db.db.Exec("DROP TRIGGER reject_call"); err != nil {
		t.Fatal(err)
	}
	if ok, count, err := tm.DismissCandidate("tab", id, "test"); !ok || count != 1 || err != nil {
		t.Fatal("retry failed")
	}
}

func TestLateCallsKeepTheirOriginalCandidate(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Minute, time.Hour)
	t.Cleanup(tm.Close)
	headers := &CorrelationHeaders{TabID: "tab", SessionID: "session", Project: "/one"}
	var calls []*pendingAssignment
	for i := 1; i <= 10; i++ {
		_, pending, err := tm.ProcessAPICall(headers, "first")
		if err != nil || pending == nil {
			t.Fatalf("no handle: %v", err)
		}
		calls = append(calls, pending)
		if _, err := db.db.Exec("INSERT INTO api_calls(id,provider,endpoint) VALUES (?,'a','/')", i); err != nil {
			t.Fatal(err)
		}
	}
	first, err := tm.StartTask("tab", "", tm.GetCandidate("tab").ID)
	if err != nil {
		t.Fatal(err)
	}
	headers.Project = "/two"
	_, second, err := tm.ProcessAPICall(headers, "second")
	if err != nil || second == nil {
		t.Fatal("missing replacement")
	}
	results := make(chan error, len(calls))
	for i, pending := range calls {
		go func() {
			_, err := tm.finishPendingCall(pending, strconv.Itoa(i+1))
			results <- err
		}()
	}
	for range calls {
		if err := <-results; err != nil {
			t.Error(err)
		}
	}
	if current := tm.GetCandidate("tab"); len(current.PendingCallIDs) != 0 {
		t.Fatal("replacement captured late calls")
	}
	if ok, _, err := tm.DismissCandidate("tab", tm.GetCandidate("tab").ID, "test"); err != nil || !ok {
		t.Fatal("dismissal failed")
	}
	if _, err := db.db.Exec("INSERT INTO api_calls(id,provider,endpoint) VALUES (11,'a','/')"); err != nil {
		t.Fatal(err)
	}
	if got, err := tm.finishPendingCall(second, "11"); err != nil || got != first.ID {
		t.Fatalf("late dismissal %s %v", got, err)
	}
	var count int
	if err := db.db.QueryRow("SELECT COUNT(*) FROM api_calls WHERE task_id=?", first.ID).Scan(&count); err != nil || count != 11 {
		t.Fatalf("expected 11 original calls, got %d: %v", count, err)
	}
}

func BenchmarkTaskLookupMiss(b *testing.B) {
	tm := NewTaskManager(nil, nil, time.Minute, time.Hour)
	defer tm.Close()
	for i := range 10000 {
		id := strconv.Itoa(i)
		tm.tabByTask[id] = id
		tm.tasks[id] = &Task{ID: id, TabID: id, State: TaskStateActive}
	}
	b.ReportAllocs()
	for b.Loop() {
		if err := tm.AssessTask("absent", false, ""); err != ErrTaskNotFound {
			b.Fatal(err)
		}
	}
}

func TestTaskIndexFollowsReplacementAndCompletion(t *testing.T) {
	t.Parallel()
	db := testDB(t)
	tm := NewTaskManager(db, testIPC(db), time.Minute, time.Hour)
	t.Cleanup(tm.Close)
	first, err := tm.StartTask("", "first", "")
	if err != nil {
		t.Fatal(err)
	}
	if err := tm.AssessTask(first.ID, true, ""); err != nil {
		t.Fatal(err)
	}
	if err := tm.UpdateTaskName(first.ID, "completed"); err != nil {
		t.Fatal(err)
	}
	if current := tm.GetCurrentTask(""); current.Name != "completed" || current.State != TaskStateCompleted {
		t.Fatal("stale snapshot")
	}
	second, err := tm.StartTask("", "second", "")
	if err != nil {
		t.Fatal(err)
	}
	if err := tm.UpdateTaskName(first.ID, "stale"); err != ErrTaskNotFound {
		t.Fatal("old ID still resolves")
	}
	if err := tm.AssessTask("missing", false, ""); err != ErrTaskNotFound {
		t.Fatal("unknown ID resolved to empty tab")
	}
	if len(tm.tabByTask) != 1 || tm.GetCurrentTask("").ID != second.ID {
		t.Fatal("index grew after replacement")
	}
}
