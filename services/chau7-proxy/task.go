package main

import (
	"crypto/rand"
	"encoding/hex"
	"fmt"
	"log"
	"regexp"
	"slices"
	"strings"
	"sync"
	"time"
	"unicode"
)

// TaskState represents the current state of a task
type TaskState string

const (
	TaskStateActive    TaskState = "active"
	TaskStateCompleted TaskState = "completed"
	TaskStateAbandoned TaskState = "abandoned"
)

// TaskTrigger describes what caused a task to be created
type TaskTrigger string

const (
	TriggerManual     TaskTrigger = "manual"      // X-Chau7-New-Task: true
	TriggerNewSession TaskTrigger = "new_session" // New session ID detected
	TriggerIdleGap    TaskTrigger = "idle_gap"    // Idle timeout exceeded
	TriggerRepoSwitch TaskTrigger = "repo_switch" // Project path changed
)

// TaskStartMethod describes how a task was started
type TaskStartMethod string

const (
	StartMethodManual        TaskStartMethod = "manual"         // Via X-Chau7-New-Task header
	StartMethodAutoConfirmed TaskStartMethod = "auto_confirmed" // Candidate auto-confirmed after grace period
	StartMethodUserConfirmed TaskStartMethod = "user_confirmed" // User explicitly confirmed candidate
)

// Task represents a unit of work being tracked
type Task struct {
	ID             string          `json:"id"`
	CandidateID    string          `json:"candidate_id,omitempty"`
	TabID          string          `json:"tab_id"`
	SessionID      string          `json:"session_id"`
	ProjectPath    string          `json:"project_path"`
	Name           string          `json:"name"`
	State          TaskState       `json:"state"`
	StartMethod    TaskStartMethod `json:"start_method,omitempty"`
	Trigger        TaskTrigger     `json:"trigger,omitempty"`
	StartedAt      time.Time       `json:"started_at"`
	CompletedAt    *time.Time      `json:"completed_at,omitempty"`
	GracePeriodEnd *time.Time      `json:"grace_period_end,omitempty"`

	// Metrics (computed)
	TotalAPICalls int     `json:"total_api_calls"`
	TotalTokens   int     `json:"total_tokens"`
	TotalCostUSD  float64 `json:"total_cost_usd"`
}

// Shared by the calls that started in a single grace period. Only the manager
// reads or resolves this handle, under its lock. Late calls keep no history.
type pendingAssignment struct {
	tabID  string
	taskID string
}

// TaskCandidate represents a pending task that may be confirmed
type TaskCandidate struct {
	ID             string      `json:"candidate_id"`
	TabID          string      `json:"tab_id"`
	SessionID      string      `json:"session_id"`
	ProjectPath    string      `json:"project_path"`
	SuggestedName  string      `json:"suggested_name"`
	Trigger        TaskTrigger `json:"trigger"`
	Confidence     float64     `json:"confidence"`
	GracePeriodEnd time.Time   `json:"grace_period_end"`
	CreatedAt      time.Time   `json:"created_at"`

	// Calls made during candidate grace period (for potential reassignment)
	PendingCallIDs []string `json:"-"`
	assignment     *pendingAssignment
}

// TaskManager manages task lifecycle across all tabs
type TaskManager struct {
	mu sync.RWMutex

	// Current active task per tab
	tasks     map[string]*Task  // tabID -> current task
	tabByTask map[string]string // current task ID -> tabID, including completed tasks

	// Pending candidates per tab (only one candidate per tab at a time)
	candidates map[string]*TaskCandidate // tabID -> pending candidate

	// Track last activity per tab for idle detection
	lastActivity map[string]time.Time // tabID -> last activity timestamp

	// Track last project per tab for repo switch detection
	lastProject map[string]string // tabID -> last project path

	// Track last session per tab for new session detection
	lastSession map[string]string // tabID -> last session ID

	// Configuration
	gracePeriod time.Duration
	idleTimeout time.Duration
	graceTimer  *time.Timer
	closed      bool

	// Dependencies
	db     *Database
	ipc    *IPCNotifier
	mockup *MockupClient // v1.2: for analytics forwarding
}

// NewTaskManager creates a new task manager
func NewTaskManager(db *Database, ipc *IPCNotifier, gracePeriod, idleTimeout time.Duration) *TaskManager {
	tm := &TaskManager{
		tasks:        make(map[string]*Task),
		tabByTask:    make(map[string]string),
		candidates:   make(map[string]*TaskCandidate),
		lastActivity: make(map[string]time.Time),
		lastProject:  make(map[string]string),
		lastSession:  make(map[string]string),
		gracePeriod:  gracePeriod,
		idleTimeout:  idleTimeout,
		db:           db,
		ipc:          ipc,
	}

	return tm
}

// SetMockupClient sets the mockup client for analytics forwarding
func (tm *TaskManager) SetMockupClient(mockup *MockupClient) {
	tm.mockup = mockup
}

// ProcessAPICall handles task lifecycle for an incoming API call
// Return the tracking label and an optional handle for an in-flight call.
func (tm *TaskManager) ProcessAPICall(headers *CorrelationHeaders, promptPreview string) (string, *pendingAssignment, error) {
	tm.mu.Lock()
	defer tm.mu.Unlock()

	tabID := headers.TabID
	now := time.Now()

	// Handle dismiss candidate header
	if headers.DismissCandidate != "" {
		if _, _, err := tm.dismissCandidateLocked(tabID, headers.DismissCandidate, "header"); err != nil {
			return "", nil, err
		}
	}

	// Check for triggers in priority order
	trigger := tm.detectTrigger(headers, now)

	// Manual starts bypass candidate creation but still record activity.
	if headers.NewTask {
		if _, err := tm.createTaskLocked(tabID, headers, TriggerManual, StartMethodManual, promptPreview); err != nil {
			return "", nil, err
		}
	} else if trigger != "" {
		tm.createCandidateLocked(tabID, headers, trigger, promptPreview)
	}

	// Update tracking state
	tm.lastActivity[tabID] = now
	tm.lastProject[tabID] = headers.Project
	tm.lastSession[tabID] = headers.SessionID

	// Return current task ID (may be from candidate or active task)
	if candidate := tm.candidates[tabID]; candidate != nil {
		// During grace period, calls are provisionally assigned to candidate
		// They'll be reassigned if candidate is dismissed
		return "candidate:" + candidate.ID, candidate.assignment, nil
	}

	if task := tm.tasks[tabID]; task != nil && task.State == TaskStateActive {
		return task.ID, nil, nil
	}

	return "", nil, nil // No active task
}

// detectTrigger checks if any trigger condition is met
func (tm *TaskManager) detectTrigger(headers *CorrelationHeaders, now time.Time) TaskTrigger {
	tabID := headers.TabID

	// A completed task is kept for assessment retries, not an active session.
	task := tm.tasks[tabID]
	lastSession, seen := tm.lastSession[tabID]
	if (task == nil || task.State != TaskStateActive) && (!seen || headers.SessionID != lastSession) {
		return TriggerNewSession
	}

	// Check for idle gap
	if lastActivity, exists := tm.lastActivity[tabID]; exists {
		if now.Sub(lastActivity) > tm.idleTimeout {
			return TriggerIdleGap
		}
	}

	// Check for repo switch
	if lastProject, exists := tm.lastProject[tabID]; exists {
		if headers.Project != "" && headers.Project != lastProject {
			return TriggerRepoSwitch
		}
	}

	return ""
}

// createCandidateLocked creates a new task candidate (must hold lock)
func (tm *TaskManager) createCandidateLocked(tabID string, headers *CorrelationHeaders, trigger TaskTrigger, promptPreview string) *TaskCandidate {
	// Don't create new candidate if one already exists
	if tm.candidates[tabID] != nil {
		return tm.candidates[tabID]
	}

	now := time.Now()
	candidate := &TaskCandidate{
		ID:             generateID("cand"),
		TabID:          tabID,
		SessionID:      headers.SessionID,
		ProjectPath:    headers.Project,
		SuggestedName:  deriveTaskName(promptPreview, headers.TaskName),
		Trigger:        trigger,
		Confidence:     calculateConfidence(trigger),
		GracePeriodEnd: now.Add(tm.gracePeriod),
		CreatedAt:      now,
		PendingCallIDs: []string{},
		assignment:     &pendingAssignment{tabID: tabID},
	}

	tm.candidates[tabID] = candidate
	tm.scheduleGraceCheckLocked()

	// Emit task_candidate event
	reportTaskError("NotifyTaskCandidate", tm.ipc.NotifyTaskCandidate(candidate))

	return candidate
}

// createTaskLocked creates a new active task (must hold lock)
func (tm *TaskManager) createTaskLocked(tabID string, headers *CorrelationHeaders, trigger TaskTrigger, startMethod TaskStartMethod, promptPreview string) (*Task, error) {
	now := time.Now()
	taskName := deriveTaskName(promptPreview, headers.TaskName)
	task := &Task{
		ID:          generateID("task"),
		TabID:       tabID,
		SessionID:   headers.SessionID,
		ProjectPath: headers.Project,
		Name:        taskName,
		State:       TaskStateActive,
		StartMethod: startMethod,
		Trigger:     trigger,
		StartedAt:   now,
	}

	if err := tm.publishTaskLocked(task, nil); err != nil {
		return nil, err
	}
	tm.scheduleGraceCheckLocked()
	return task, nil
}

// confirmCandidate confirms a pending candidate and creates an active task
func (tm *TaskManager) confirmCandidate(tabID string, candidateID string, startMethod TaskStartMethod) (*Task, error) {
	tm.mu.Lock()
	defer tm.mu.Unlock()

	candidate := tm.candidates[tabID]
	if candidate == nil || (candidateID != "" && candidate.ID != candidateID) {
		return nil, ErrNoCandidateFound
	}

	task, err := tm.activateCandidateLocked(tabID, candidate, startMethod, time.Now())
	if err != nil {
		return nil, err
	}
	tm.scheduleGraceCheckLocked()
	return task.snapshot(), nil
}

// activateCandidateLocked shares the activation policy. The caller reschedules
// the timer once after processing all eligible candidates under tm.mu.
func (tm *TaskManager) activateCandidateLocked(tabID string, candidate *TaskCandidate, startMethod TaskStartMethod, now time.Time) (*Task, error) {
	// Create task from candidate
	task := &Task{
		ID:          generateID("task"),
		CandidateID: candidate.ID,
		TabID:       tabID,
		SessionID:   candidate.SessionID,
		ProjectPath: candidate.ProjectPath,
		Name:        candidate.SuggestedName,
		State:       TaskStateActive,
		StartMethod: startMethod,
		Trigger:     candidate.Trigger,
		StartedAt:   now,
	}

	if err := tm.publishTaskLocked(task, candidate.PendingCallIDs); err != nil {
		return nil, err
	}
	candidate.assignment.taskID = task.ID
	return task, nil
}

// The lock prevents readers observing a task before its database commit.
func (tm *TaskManager) publishTaskLocked(task *Task, pending []string) error {
	var prior *Task
	if current := tm.tasks[task.TabID]; current != nil && current.State == TaskStateActive {
		prior = current.snapshot()
		if err := prior.finish(TaskStateAbandoned, task.StartedAt); err != nil {
			return err
		}
	}
	if err := tm.db.saveTaskStart(task, prior, pending); err != nil {
		return fmt.Errorf("start task: %w", err)
	}
	if previous := tm.tasks[task.TabID]; previous != nil {
		delete(tm.tabByTask, previous.ID)
	}
	tm.tabByTask[task.ID] = task.TabID
	tm.tasks[task.TabID] = task
	delete(tm.candidates, task.TabID)
	reportTaskError("NotifyTaskStarted", tm.ipc.NotifyTaskStarted(task))
	return nil
}

// dismissCandidateLocked dismisses a pending candidate (must hold lock)
func (tm *TaskManager) dismissCandidateLocked(tabID, candidateID, method string) (bool, int, error) {
	candidate := tm.candidates[tabID]
	if candidate == nil || (candidateID != "" && candidate.ID != candidateID) {
		return false, 0, nil
	}

	// Reassign pending calls to previous task (or leave task-less)
	reassigned := len(candidate.PendingCallIDs)
	if prevTask := tm.tasks[tabID]; prevTask != nil && prevTask.State == TaskStateActive {
		if err := tm.db.updateCallTasks(candidate.PendingCallIDs, prevTask.ID); err != nil {
			return false, 0, fmt.Errorf("reassign dismissed calls: %w", err)
		}
		candidate.assignment.taskID = prevTask.ID
	}

	// Emit dismissed event
	reportTaskError("NotifyTaskCandidateDismissed", tm.ipc.NotifyTaskCandidateDismissed(candidate, method))

	delete(tm.candidates, tabID)
	tm.scheduleGraceCheckLocked()
	return true, reassigned, nil
}

// DismissCandidate dismisses a pending candidate by ID
func (tm *TaskManager) DismissCandidate(tabID, candidateID, method string) (bool, int, error) {
	tm.mu.Lock()
	defer tm.mu.Unlock()

	return tm.dismissCandidateLocked(tabID, candidateID, method)
}

type InvalidStateTransitionError struct {
	From, To TaskState
}

func (e *InvalidStateTransitionError) Error() string {
	return "invalid task transition from " + string(e.From) + " to " + string(e.To)
}

// finish changes a task and its timestamp as one operation under the manager lock.
func (task *Task) finish(to TaskState, at time.Time) error {
	if task.State != TaskStateActive || (to != TaskStateCompleted && to != TaskStateAbandoned) {
		return &InvalidStateTransitionError{From: task.State, To: to}
	}
	task.State, task.CompletedAt = to, &at
	return nil
}

// Secondary deliveries must not re-run a committed mutation on failure.
func reportTaskError(operation string, err error) {
	if err != nil {
		log.Printf("task operation=%s error_type=%T", operation, err)
	}
}

// Resolve the tab under the same lock as publication. Reading through tasks
// returns the current snapshot even after assessment replaces its pointer.
func (tm *TaskManager) taskByIDLocked(id string) *Task {
	tab, ok := tm.tabByTask[id]
	if !ok {
		return nil
	}
	return tm.tasks[tab]
}

// AssessTask records the outcome of a task
func (tm *TaskManager) AssessTask(taskID string, approved bool, note string) error {
	tm.mu.Lock()
	defer tm.mu.Unlock()

	task := tm.taskByIDLocked(taskID)
	if task == nil {
		return ErrTaskNotFound
	}

	now := time.Now()
	if task.State == TaskStateCompleted {
		return nil
	}
	next := *task
	task = &next
	if err := task.finish(TaskStateCompleted, now); err != nil {
		return err
	}

	// Get task metrics from database
	metrics, err := tm.db.GetTaskMetrics(taskID)
	if err != nil {
		return fmt.Errorf("read task metrics: %w", err)
	}
	task.applyMetrics(*metrics)

	// Save assessment
	assessment := &TaskAssessment{
		TaskID:          taskID,
		Approved:        approved,
		Note:            note,
		TotalAPICalls:   task.TotalAPICalls,
		TotalTokens:     task.TotalTokens,
		TotalCostUSD:    task.TotalCostUSD,
		DurationSeconds: int64(now.Sub(task.StartedAt).Seconds()),
		AssessedAt:      now,
	}

	// v1.2: Get baseline metrics and save with assessment
	baselineMetrics, err := tm.db.GetTaskBaselineMetrics(taskID)
	if err != nil {
		return fmt.Errorf("read task baseline: %w", err)
	}
	if err := tm.db.saveAssessment(assessment, baselineMetrics); err != nil {
		return fmt.Errorf("save task assessment: %w", err)
	}
	tm.tasks[task.TabID] = task

	// Emit assessment event via IPC
	reportTaskError("NotifyTaskAssessmentWithBaseline", tm.ipc.NotifyTaskAssessmentWithBaseline(task, assessment, baselineMetrics))

	// v1.2: Forward to Mockup analytics
	if tm.mockup != nil {
		var baseline *BaselineEstimate
		if baselineMetrics.BaselineCallCount > 0 {
			baseline = &BaselineEstimate{
				TotalTokens: baselineMetrics.BaselineTotalTokens,
				TokensSaved: baselineMetrics.TokensSaved,
				Method:      BaselineMethodContextPack,
				Version:     BaselineVersion,
			}
		}
		// Construct correlation headers from task
		headers := &CorrelationHeaders{
			SessionID: task.SessionID,
			TabID:     task.TabID,
			Project:   task.ProjectPath,
		}
		reportTaskError("SendTaskAssessmentEvent", tm.mockup.SendTaskAssessmentEvent(assessment, task, baseline, headers))
	}

	return nil
}

func (task *Task) snapshot() *Task {
	if task == nil {
		return nil
	}
	result := *task
	if task.CompletedAt != nil {
		at := *task.CompletedAt
		result.CompletedAt = &at
	}
	if task.GracePeriodEnd != nil {
		at := *task.GracePeriodEnd
		result.GracePeriodEnd = &at
	}
	return &result
}

func (task *Task) applyMetrics(metrics TaskMetrics) {
	task.TotalAPICalls = metrics.TotalCalls
	task.TotalTokens = metrics.TotalTokens
	task.TotalCostUSD = metrics.TotalCost
}

// GetCurrentTask returns the current task for a tab
func (tm *TaskManager) GetCurrentTask(tabID string) *Task {
	tm.mu.RLock()
	defer tm.mu.RUnlock()

	task := tm.tasks[tabID].snapshot()
	if task != nil && task.State == TaskStateActive {
		// Update metrics
		metrics, err := tm.db.GetTaskMetrics(task.ID)
		if err != nil {
			reportTaskError("GetTaskMetrics", err)
			return task
		}
		task.applyMetrics(*metrics)
	}
	return task
}

// GetCandidate returns any pending candidate for a tab
func (tm *TaskManager) GetCandidate(tabID string) *TaskCandidate {
	tm.mu.RLock()
	defer tm.mu.RUnlock()

	candidate := tm.candidates[tabID]
	if candidate == nil {
		return nil
	}
	result := *candidate
	result.assignment = nil
	result.PendingCallIDs = slices.Clone(candidate.PendingCallIDs)
	return &result
}

// StartTask starts a new task immediately (manual start)
func (tm *TaskManager) StartTask(tabID, taskName string, candidateID string) (*Task, error) {
	// If candidateID is provided, confirm that candidate
	if candidateID != "" {
		return tm.confirmCandidate(tabID, candidateID, StartMethodUserConfirmed)
	}

	tm.mu.Lock()
	defer tm.mu.Unlock()

	headers := &CorrelationHeaders{
		TabID:    tabID,
		TaskName: taskName,
	}

	// Get session from existing task or use default
	if existingTask := tm.tasks[tabID]; existingTask != nil {
		headers.SessionID = existingTask.SessionID
		headers.Project = existingTask.ProjectPath
	}

	task, err := tm.createTaskLocked(tabID, headers, TriggerManual, StartMethodManual, taskName)
	if err != nil {
		return nil, err
	}
	return task.snapshot(), nil
}

// UpdateTaskName updates the name of a task
func (tm *TaskManager) UpdateTaskName(taskID, newName string) error {
	tm.mu.Lock()
	defer tm.mu.Unlock()

	task := tm.taskByIDLocked(taskID)
	if task == nil {
		return ErrTaskNotFound
	}
	next := *task
	next.Name = newName
	if err := tm.db.UpdateTask(&next); err != nil {
		return fmt.Errorf("rename task: %w", err)
	}
	task.Name = next.Name
	return nil
}

// Close cancels pending deadline work before the database is closed.
func (tm *TaskManager) Close() {
	tm.mu.Lock()
	defer tm.mu.Unlock()
	tm.closed = true
	if tm.graceTimer != nil {
		tm.graceTimer.Stop()
		tm.graceTimer = nil
	}
}

// scheduleGraceCheckLocked arms only the earliest pending deadline. An idle
// manager has no ticker, goroutine or timer. The caller must hold tm.mu.
func (tm *TaskManager) scheduleGraceCheckLocked() {
	if tm.graceTimer != nil {
		tm.graceTimer.Stop()
		tm.graceTimer = nil
	}
	if tm.closed {
		return
	}
	var earliest time.Time
	for _, candidate := range tm.candidates {
		if earliest.IsZero() || candidate.GracePeriodEnd.Before(earliest) {
			earliest = candidate.GracePeriodEnd
		}
	}
	if !earliest.IsZero() {
		tm.graceTimer = time.AfterFunc(time.Until(earliest), tm.checkGracePeriods)
	}
}

// checkGracePeriods auto-confirms candidates whose grace period has expired
func (tm *TaskManager) checkGracePeriods() {
	tm.mu.Lock()
	defer tm.mu.Unlock()
	if tm.closed {
		return
	}

	now := time.Now()
	for tabID, candidate := range tm.candidates {
		if !now.Before(candidate.GracePeriodEnd) {
			if _, err := tm.activateCandidateLocked(tabID, candidate, StartMethodAutoConfirmed, now); err != nil {
				reportTaskError("AutoConfirm", err)
				// Avoid a busy timer loop while persistence is unavailable.
				candidate.GracePeriodEnd = time.Now().Add(time.Second)
			}
		}
	}
	tm.scheduleGraceCheckLocked()
}

// finishPendingCall serializes completion against confirmation and dismissal.
// A replacement in the same tab cannot claim an earlier candidate's calls.
func (tm *TaskManager) finishPendingCall(assignment *pendingAssignment, callID string) (string, error) {
	tm.mu.Lock()
	defer tm.mu.Unlock()
	if current := tm.candidates[assignment.tabID]; current != nil && current.assignment == assignment {
		current.PendingCallIDs = append(current.PendingCallIDs, callID)
		return "", nil
	}
	if assignment.taskID == "" {
		return "", nil
	}
	if err := tm.db.updateCallTasks([]string{callID}, assignment.taskID); err != nil {
		return "", fmt.Errorf("assign late call: %w", err)
	}
	return assignment.taskID, nil
}

// TaskAssessment records the outcome of a task
type TaskAssessment struct {
	TaskID          string    `json:"task_id"`
	Approved        bool      `json:"approved"`
	Note            string    `json:"note,omitempty"`
	TotalAPICalls   int       `json:"total_api_calls"`
	TotalTokens     int       `json:"total_tokens"`
	TotalCostUSD    float64   `json:"total_cost_usd"`
	DurationSeconds int64     `json:"duration_seconds"`
	AssessedAt      time.Time `json:"assessed_at"`
}

// TaskMetrics contains aggregated metrics for a task
type TaskMetrics struct {
	TotalCalls  int
	TotalTokens int
	TotalCost   float64
}

// Helper functions

// generateID creates a unique ID with a prefix
func generateID(prefix string) string {
	bytes := make([]byte, 8)
	rand.Read(bytes)
	return prefix + "_" + hex.EncodeToString(bytes)
}

// deriveTaskName extracts a task name from prompt content
func deriveTaskName(promptPreview, override string) string {
	if override != "" {
		return override
	}

	if promptPreview == "" {
		return "Task " + time.Now().Format("2006-01-02 15:04")
	}

	// Try to extract a verb phrase or first meaningful words
	name := extractVerbPhrase(promptPreview)
	if name != "" {
		return name
	}

	// Fall back to first N words
	words := strings.Fields(promptPreview)
	if len(words) > 8 {
		words = words[:8]
	}
	name = strings.Join(words, " ")
	if len(name) > 60 {
		name = name[:57] + "..."
	}
	return name
}

var taskVerbPattern = regexp.MustCompile(`^(fix|add|create|implement|update|refactor|remove|delete|debug|test|write|build|deploy|configure|setup|install|migrate|convert|optimize|improve|review|analyze|check|verify)\s+[\w\s]{2,50}`)

// extractVerbPhrase tries to find a verb phrase at the start of the prompt.
func extractVerbPhrase(prompt string) string {
	prompt = strings.TrimSpace(strings.ToLower(prompt))
	match := strings.TrimSpace(taskVerbPattern.FindString(prompt))
	if match == "" {
		return ""
	}
	runes := []rune(match)
	runes[0] = unicode.ToUpper(runes[0])
	return string(runes)
}

// calculateConfidence returns a confidence score for a trigger
func calculateConfidence(trigger TaskTrigger) float64 {
	switch trigger {
	case TriggerManual:
		return 1.0
	case TriggerNewSession:
		return 0.9
	case TriggerIdleGap:
		return 0.85
	case TriggerRepoSwitch:
		return 0.8
	default:
		return 0.5
	}
}

// Errors
var (
	ErrNoCandidateFound = &TaskError{Message: "no pending candidate found"}
	ErrTaskNotFound     = &TaskError{Message: "task not found"}
)

type TaskError struct {
	Message string
}

func (e *TaskError) Error() string {
	return e.Message
}
