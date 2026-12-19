//! What the phone sees and may do (`RemoteControlManager.swift`, minus the
//! agent process and the UI): tab list, snapshots, output of the selected
//! tab, input with protected actions, approvals, AI activity and interactive
//! prompts.
//!
//! [`RemoteHost`] has no GPUI in it: the app hands it a [`HostEnv`] (tabs,
//! sessions, input) and a [`FrameSink`] (the IPC socket), so the whole
//! protocol is tested with a fake app and a fake agent.

use super::replay::{Cursor, Replay};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use chau7_next_core::interactive_prompt_detector;
use chau7_next_core::monitoring::claude_code::ClaudeCodeEvent;
use chau7_next_core::remote::activity_state::{
    self, RemoteActivityApproval, RemoteActivityCandidate, RemoteActivityState,
    RemoteActivityStatus,
};
use chau7_next_core::remote::frame::{RemoteFrame, RemoteFrameType};
use chau7_next_core::remote::interactive_prompt::{
    RemoteInteractivePrompt, RemoteInteractivePromptListPayload,
};
use chau7_next_core::remote::key_input::{RemoteKey, RemoteKeyInput, navigation_keys};
use chau7_next_core::remote::models::{
    ApprovalRequestPayload, ApprovalResponsePayload, ApprovalResultPayload, RemoteClientAppState,
    RemoteClientStatePayload, RemoteClientStreamMode, RemoteErrorPayload, RemotePairingInfo,
    RemoteSessionStatus, RemoteTabDescriptor, RemoteTabListPayload, RemoteTabSwitchPayload,
    RemoteTerminalPresentation, RemoteTerminalSizePayload, RemoteTerminalViewport,
};
use chau7_next_core::remote::output_buffering::RemoteOutputTuning;
use chau7_next_core::remote::prompt_response::{Action, RemotePaneInput, RemotePromptResponse};
use chau7_next_core::remote::protection;
use chau7_next_core::remote::structured_prompt::StructuredPromptStore;
use chau7_next_core::remote::tab_registry::{RemoteTabRegistry, RemoteTabRegistryEntry};
use chau7_next_core::remote::viewer_protocol::{
    ViewerFrame, ViewerJoinPayload, ViewerLeavePayload,
};
use chau7_next_core::shell_session::CommandStatus;
use chau7_next_core::telemetry::remote_client_event::RemoteClientTelemetryEvent;
use chrono::{DateTime, SecondsFormat, Utc};

/// The app's own tab identity (the Swift tab UUID).
pub type TabKey = u64;

/// A protected input expires after this long without an answer.
const PROTECTED_INPUT_TTL_SECS: i64 = 120;
/// At most this many protected inputs wait at once (oldest dropped).
const MAX_PENDING_PROTECTED_INPUTS: usize = 20;
/// A finished command shows as completed or failed for this long.
const RECENT_COMPLETION_SECS: i64 = 20;
const TERMINAL_VIEWPORT_TTL: Duration = Duration::from_secs(40);

/// One terminal pane of a tab.
#[derive(Debug, Clone, PartialEq)]
pub struct PaneInfo {
    /// Pane identity (`paneID` in activity and prompt IDs).
    pub pane_id: u64,
    /// The pane's terminal session.
    pub session_id: u64,
    /// `aiDisplayAppName`: the AI tool running in the pane.
    pub ai_app: Option<String>,
    /// `effectiveAIProvider`.
    pub ai_provider: Option<String>,
    /// `effectiveAISessionId`.
    pub ai_session_id: Option<String>,
    pub status: CommandStatus,
    pub at_prompt: bool,
    pub cwd: Option<String>,
    pub git_branch: Option<String>,
    /// When output last arrived (`lastOutputDate`).
    pub last_output_at: Option<DateTime<Utc>>,
}

/// The tab's last command (`tab.lastCommand`).
#[derive(Debug, Clone, PartialEq)]
pub struct LastCommandInfo {
    pub command: String,
    pub start_time: DateTime<Utc>,
    pub end_time: Option<DateTime<Utc>>,
    pub exit_code: Option<i64>,
}

/// A tab that has at least one terminal session.
#[derive(Debug, Clone, PartialEq)]
pub struct TabInfo {
    pub key: TabKey,
    /// `displayTitle`.
    pub title: String,
    pub custom_title: Option<String>,
    pub is_mcp_controlled: bool,
    /// The tab's main pane (the focused one): its output and snapshots go to
    /// the phone. An index into `panes`.
    pub main_pane: usize,
    pub panes: Vec<PaneInfo>,
    pub last_command: Option<LastCommandInfo>,
}

impl TabInfo {
    fn main(&self) -> Option<&PaneInfo> {
        self.panes.get(self.main_pane)
    }

    /// `activityTabTitle`: the custom title, else the display title.
    fn activity_title(&self) -> String {
        match self.custom_title.as_deref().map(str::trim) {
            Some(custom) if !custom.is_empty() => custom.to_string(),
            _ => self.title.clone(),
        }
    }
}

/// Input the Mac's dangerous-command guard is holding in a pane until
/// someone decides (the confirmation shown in the tab).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputHold {
    /// Names the hold: an answer applies to this hold only.
    pub id: String,
    /// The held command.
    pub command: String,
    /// Why it is held (the matched pattern, or what it would harm).
    pub note: String,
    /// Block list or protected target: no approval can run it.
    pub blocked: bool,
}

/// What answering an [`InputHold`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldResolution {
    /// Approved and typed.
    Delivered,
    /// Denied or blocked: nothing typed.
    Dropped,
    /// Approved, but the terminal changed since: nothing typed.
    Stale,
    /// The hold is no longer waiting (answered on the Mac).
    Gone,
}

/// What the host needs from the app.
pub trait HostEnv {
    /// Every tab with a terminal session, in order.
    fn tabs(&mut self) -> Vec<TabInfo>;
    /// The selected tab.
    fn selected(&mut self) -> Option<TabKey>;
    /// Select a tab (in its window). False when it is gone.
    fn select(&mut self, key: TabKey) -> bool;
    /// The main pane's whole buffer as text.
    fn text_snapshot(&mut self, key: TabKey) -> Option<Vec<u8>>;
    /// The main pane's full CHG2 grid; synchronous test environments only.
    fn grid_snapshot(&mut self, key: TabKey) -> Option<Vec<u8>>;
    /// Actual environments enqueue capture and return None immediately.
    fn queue_grid_snapshot(&mut self, key: TabKey, _tab_id: u32, _force: bool) -> Option<Vec<u8>> {
        self.grid_snapshot(key)
    }
    /// Poll cursor/resize damage even when no PTY output arrives.
    fn periodic_grid_snapshot(&mut self, _key: TabKey, _tab_id: u32) -> Option<Vec<u8>> {
        None
    }
    /// The main pane's PTY grid and whether it shows the alternate screen.
    fn terminal_size(&mut self, _key: TabKey) -> Option<RemoteTerminalSizePayload> {
        None
    }
    fn main_session_id(&mut self, key: TabKey) -> Option<u64> {
        self.tabs()
            .iter()
            .find(|tab| tab.key == key)?
            .main()
            .map(|pane| pane.session_id)
    }
    fn set_terminal_viewport(
        &mut self,
        _key: TabKey,
        _session: u64,
        _dimensions: Option<(u16, u16)>,
    ) -> bool {
        false
    }
    /// The last lines of a pane, for prompt detection.
    fn pane_text(&mut self, key: TabKey, pane_id: u64) -> Option<String>;
    /// Type `text` in the tab's main pane. False when it cannot.
    fn write_input(&mut self, key: TabKey, text: &str) -> bool;
    fn write_pane_input(&mut self, _key: TabKey, _pane_id: u64, _text: &str) -> bool {
        false
    }
    fn write_codex_answer(
        &mut self,
        _key: TabKey,
        _pane: u64,
        _session: &str,
        _title: &str,
        _answer: &str,
    ) -> bool {
        false
    }
    fn write_keys(&mut self, _key: TabKey, _pane_id: Option<u64>, _keys: &[RemoteKey]) -> bool {
        false
    }
    /// The input the command guard is holding in a pane of the tab (its main
    /// pane for `None`). Input sent to that pane is refused until it is answered.
    fn input_hold(&mut self, _key: TabKey, _pane_id: Option<u64>) -> Option<InputHold> {
        None
    }
    /// Answer the hold named `id`: approved input is typed, denied dropped.
    fn resolve_input_hold(
        &mut self,
        _key: TabKey,
        _pane_id: Option<u64>,
        _id: &str,
        _approved: bool,
    ) -> HoldResolution {
        HoldResolution::Gone
    }
    /// Clear the tab's persistent notification style (approval answered).
    fn clear_persistent_style(&mut self, key: TabKey);
    /// Answer an MCP command approval (`TerminalControlService.resolveApproval`).
    fn resolve_approval(&mut self, request_id: &str, approved: bool) -> bool;
    /// Store an iOS telemetry event (TEL-015).
    fn store_telemetry(&mut self, event: RemoteClientTelemetryEvent);
    fn spine_seq(&self) -> Option<u64> {
        None
    }
    fn now(&self) -> DateTime<Utc>;
}

/// Where frames for the agent go.
pub trait FrameSink {
    fn send(&mut self, frame: RemoteFrame);
}

impl FrameSink for Vec<RemoteFrame> {
    fn send(&mut self, frame: RemoteFrame) {
        self.push(frame);
    }
}

/// An input held until the phone approves it (`ProtectedRemoteInput`).
#[derive(Debug, Clone)]
struct ProtectedInput {
    tab_id: u32,
    pane_id: Option<u64>,
    text: String,
    created_at: DateTime<Utc>,
}

/// Where a command-guard hold offered to the phone as an approval lives.
#[derive(Debug, Clone, Copy)]
struct GuardHoldTarget {
    key: TabKey,
    tab_id: u32,
    pane_id: Option<u64>,
}

/// What became of input the phone sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delivery {
    Written,
    /// Waiting for the phone's approval (or for an earlier one's answer).
    Held,
    /// Refused by the Mac's block list; the phone was told.
    Blocked,
    /// The terminal did not take it.
    Failed,
}

/// An approval shown on the phone (`PendingRemoteApprovalContext`).
#[derive(Debug, Clone)]
struct ApprovalContext {
    request_id: String,
    tab_id: u32,
    tab_title: String,
    tool_name: String,
    project_name: Option<String>,
    branch_name: Option<String>,
    current_directory: Option<String>,
    recent_command: Option<String>,
    context_note: Option<String>,
    session_id: Option<String>,
    command: String,
    flagged_command: String,
    requested_at: DateTime<Utc>,
}

impl ApprovalContext {
    fn approval(&self) -> RemoteActivityApproval {
        RemoteActivityApproval::new(&self.request_id, &self.command, &self.flagged_command)
    }

    fn payload(&self) -> ApprovalRequestPayload {
        ApprovalRequestPayload {
            request_id: self.request_id.clone(),
            command: self.command.clone(),
            flagged_command: self.flagged_command.clone(),
            timestamp: iso8601(self.requested_at),
            tab_title: Some(self.tab_title.clone()),
            tool_name: Some(self.tool_name.clone()),
            project_name: self.project_name.clone(),
            branch_name: self.branch_name.clone(),
            current_directory: self.current_directory.clone(),
            recent_command: self.recent_command.clone(),
            context_note: self.context_note.clone(),
            session_id: self.session_id.clone(),
        }
    }
}

/// `ISO8601DateFormatter` output: seconds, `Z`.
pub fn iso8601(date: DateTime<Utc>) -> String {
    date.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn parse_iso8601(text: &str, now: DateTime<Utc>) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or(now)
}

fn trimmed(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

/// Swift `String.capitalized`: first letter of each word upper case.
fn capitalized(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first
                    .to_uppercase()
                    .chain(chars.flat_map(char::to_lowercase))
                    .collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

struct PromptSubmission {
    sent_at: DateTime<Utc>,
    awaiting_codex: bool,
}

impl PromptSubmission {
    fn still_current(&self, now: DateTime<Utc>) -> bool {
        let seconds = if self.awaiting_codex { 4 } else { 3600 };
        self.sent_at > now - chrono::Duration::seconds(seconds)
    }
}

fn tool_name(pane: &PaneInfo, tab: &TabInfo) -> String {
    if let Some(name) = trimmed(pane.ai_app.as_deref()) {
        return name;
    }
    if let Some(provider) = trimmed(pane.ai_provider.as_deref()) {
        return capitalized(&provider);
    }
    tab.activity_title()
}

fn project_name(pane: &PaneInfo) -> Option<String> {
    let dir = trimmed(pane.cwd.as_deref())?;
    let last = std::path::Path::new(&dir)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Some(if last.is_empty() { dir } else { last })
}

fn context_note(pane: &PaneInfo) -> Option<String> {
    match pane.status {
        CommandStatus::ApprovalRequired => Some("Approval required".into()),
        CommandStatus::WaitingForInput => Some(if pane.at_prompt {
            "Waiting at prompt".into()
        } else {
            "Waiting for input".into()
        }),
        CommandStatus::Running => Some("Command is running".into()),
        CommandStatus::Stuck => Some("No output for a while".into()),
        CommandStatus::Idle | CommandStatus::Done | CommandStatus::Exited => None,
    }
}

fn recent_command(tab: &TabInfo) -> Option<String> {
    trimmed(tab.last_command.as_ref().map(|c| c.command.as_str()))
}

fn updated_at(pane: &PaneInfo, tab: &TabInfo, now: DateTime<Utc>) -> DateTime<Utc> {
    let command = tab.last_command.as_ref();
    [
        command.and_then(|c| c.end_time),
        command.map(|c| c.start_time),
        pane.last_output_at,
    ]
    .into_iter()
    .flatten()
    .max()
    .unwrap_or(now)
}

/// `recentCompletionStatus`: the last command finished less than 20 s ago.
fn recent_completion(
    tab: &TabInfo,
    now: DateTime<Utc>,
) -> Option<(RemoteActivityStatus, Option<String>)> {
    let command = tab.last_command.as_ref()?;
    let end = command.end_time?;
    if (now - end).num_milliseconds() > RECENT_COMPLETION_SECS * 1000 {
        return None;
    }
    let text = command.command.trim();
    let code = command.exit_code.unwrap_or(0);
    if code == 0 {
        return Some((
            RemoteActivityStatus::Completed,
            (!text.is_empty()).then(|| text.to_string()),
        ));
    }
    Some((
        RemoteActivityStatus::Failed,
        Some(if text.is_empty() {
            format!("Exit {code}")
        } else {
            format!("Exit {code}: {text}")
        }),
    ))
}

/// Pane IDs as lowercase UUID strings, like the Swift pane UUIDs.
pub fn pane_uuid(pane_id: u64) -> String {
    uuid::Uuid::from_u64_pair(0, pane_id).to_string()
}

struct TerminalViewportLease {
    key: TabKey,
    session: u64,
    tab_id: u32,
    dimensions: (u16, u16),
    expires_at: Instant,
}

struct PendingOutput {
    position: Option<Cursor>,
    tab_id: u32,
    bytes: Vec<u8>,
    captured_us: Option<u64>,
}

#[derive(Default)]
pub struct RemoteHost {
    registry: RemoteTabRegistry<TabKey>,
    seq: u64,
    /// The agent is connected to the socket.
    pub ipc_connected: bool,
    /// `connecting`, `ready` or `disconnected`, from the agent.
    pub session_status: Option<String>,
    pub connected_device_id: Option<String>,
    pub connected_device_name: Option<String>,
    pub pairing_info: Option<RemotePairingInfo>,
    pub last_error: Option<String>,
    app_state: RemoteClientAppState,
    stream_mode: RemoteClientStreamMode,
    /// How the phone draws terminals; `None` until it says, and for older
    /// clients, which get text and grids.
    presentation: Option<RemoteTerminalPresentation>,
    /// Read-only viewers are watching; they are drawn from host grids.
    viewers_watching: bool,
    viewer_sharing: bool,
    terminal_viewport: Option<TerminalViewportLease>,
    /// The size last sent, with its tab.
    terminal_size_sent: Option<(u32, RemoteTerminalSizePayload)>,
    /// Tab and content hash of the grid last sent, to skip identical ones.
    grid_sent: Option<(u32, u64)>,
    pending_protected: HashMap<String, ProtectedInput>,
    /// Command-guard holds the phone was asked to approve, by request ID.
    guard_holds: HashMap<String, GuardHoldTarget>,
    approvals: HashMap<String, ApprovalContext>,
    pub activity: Option<RemoteActivityState>,
    pub prompts: Vec<RemoteInteractivePrompt>,
    structured: StructuredPromptStore,
    answered_prompts: HashMap<String, PromptSubmission>,
    approval_results: VecDeque<ApprovalResultPayload>,
    last_tab_list: Option<Vec<RemoteTabDescriptor>>,
    selected_tab_id: Option<u32>,
    /// Output of the selected tab not sent yet, with its tab ID.
    pending_output: Option<PendingOutput>,
    output_timing: bool,
    replay: Replay,
    resume_enabled: bool,
    /// The paired devices may have changed: reread the agent's state file.
    pub devices_dirty: bool,
    /// Viewer joins and leaves from the agent, for the app's viewer state
    /// (RMT-027); drained by `RemoteControl`.
    pub viewer_inbox: Vec<ViewerInbound>,
}

/// A viewer message from the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewerInbound {
    Join(ViewerJoinPayload),
    Leave(String),
}

impl RemoteHost {
    pub fn new() -> Self {
        Self {
            seq: 1,
            devices_dirty: true,
            ..Default::default()
        }
    }

    /// Send viewer frames (`viewer_protocol`) to the agent.
    pub fn send_viewer_frames(&mut self, sink: &mut dyn FrameSink, frames: Vec<ViewerFrame>) {
        for (kind, payload) in frames {
            self.send(sink, kind, 0, payload);
        }
    }

    fn full(&self) -> bool {
        self.stream_mode == RemoteClientStreamMode::Full
    }

    pub(super) fn set_viewer_state(
        &mut self,
        sharing: bool,
        watching: bool,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
    ) {
        self.viewers_watching = watching;
        self.viewer_sharing = sharing;
        if sharing && self.release_terminal_viewport(env) {
            self.send_tab_list(env, sink, false);
            self.send_selected_snapshot(env, sink);
        }
    }

    fn release_terminal_viewport(&mut self, env: &mut dyn HostEnv) -> bool {
        let Some(lease) = self.terminal_viewport.take() else {
            return false;
        };
        self.pending_output = None;
        self.terminal_size_sent = None;
        self.grid_sent = None;
        env.set_terminal_viewport(lease.key, lease.session, None);
        true
    }

    fn update_terminal_viewport(
        &mut self,
        tab_id: u32,
        dimensions: (u16, u16),
        env: &mut dyn HostEnv,
    ) -> bool {
        if self.viewer_sharing
            || !self.full()
            || self.app_state != RemoteClientAppState::Foreground
            || self.presentation != Some(RemoteTerminalPresentation::Replay)
        {
            return false;
        }
        let target = self
            .registry
            .key(tab_id)
            .and_then(|key| env.main_session_id(key).map(|id| (key, id)));
        let Some((key, session)) = target else {
            return self.release_terminal_viewport(env);
        };

        if let Some(lease) = self.terminal_viewport.as_mut()
            && lease.key == key
            && lease.session == session
            && lease.tab_id == tab_id
        {
            if lease.dimensions != dimensions {
                if !env.set_terminal_viewport(key, session, Some(dimensions)) {
                    return self.release_terminal_viewport(env);
                }
                lease.dimensions = dimensions;
            }
            lease.expires_at = Instant::now() + TERMINAL_VIEWPORT_TTL;
            return false;
        }

        let released = self.release_terminal_viewport(env);
        if !env.set_terminal_viewport(key, session, Some(dimensions)) {
            return released;
        }
        self.pending_output = None;
        self.terminal_viewport = Some(TerminalViewportLease {
            key,
            session,
            tab_id,
            dimensions,
            expires_at: Instant::now() + TERMINAL_VIEWPORT_TTL,
        });
        true
    }

    fn stream_tab_id(&self) -> Option<u32> {
        self.terminal_viewport
            .as_ref()
            .map(|lease| lease.tab_id)
            .or(self.selected_tab_id)
    }

    /// Whether anyone draws the selected tab from host grids right now.
    fn uses_grids(&self) -> bool {
        let alternate_screen = self
            .terminal_size_sent
            .is_some_and(|(_, size)| size.alternate_screen_active == Some(true));
        self.viewers_watching
            || RemoteTerminalPresentation::uses_grids(self.presentation, alternate_screen)
    }

    /// Tell the phone the tab's PTY size when it changed (or `force`). A
    /// replay client starts using host grids when a full-screen program
    /// takes the alternate screen, so it gets one at once.
    fn sync_terminal_size(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        tab_id: u32,
        force: bool,
    ) {
        if !self.ipc_connected || !self.full() {
            return;
        }
        let Some(key) = self.key_for(env, tab_id) else {
            return;
        };
        let (Some(actual_tab), Some(size)) = (self.registry.tab_id(key), env.terminal_size(key))
        else {
            return;
        };
        if !force && self.terminal_size_sent == Some((actual_tab, size)) {
            return;
        }
        let used_grids = self.uses_grids();
        self.terminal_size_sent = Some((actual_tab, size));
        self.send_json(sink, RemoteFrameType::TerminalSize, actual_tab, &size);
        if !force && !used_grids && self.uses_grids() {
            self.grid_sent = None;
            self.send_grid_snapshot(env, sink, actual_tab, true);
        }
    }

    /// Send a grid unless the phone already has exactly this one.
    fn send_grid(&mut self, sink: &mut dyn FrameSink, tab_id: u32, payload: Vec<u8>) -> bool {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        payload.hash(&mut hasher);
        let sent = Some((tab_id, hasher.finish()));
        if self.grid_sent == sent {
            return false;
        }
        self.grid_sent = sent;
        self.send(sink, RemoteFrameType::TerminalGridSnapshot, tab_id, payload);
        true
    }

    fn next_seq(&mut self) -> u64 {
        let seq = self.seq;
        self.seq = self.seq.wrapping_add(1);
        seq
    }

    fn send(
        &mut self,
        sink: &mut dyn FrameSink,
        kind: RemoteFrameType,
        tab_id: u32,
        payload: Vec<u8>,
    ) {
        let seq = self.next_seq();
        sink.send(RemoteFrame::new(kind.raw_value(), tab_id, seq, payload));
    }

    fn send_json<T: serde::Serialize>(
        &mut self,
        sink: &mut dyn FrameSink,
        kind: RemoteFrameType,
        tab_id: u32,
        value: &T,
    ) {
        match serde_json::to_vec(value) {
            Ok(payload) => self.send(sink, kind, tab_id, payload),
            Err(err) => log::warn!("Remote: failed to encode {kind:?}: {err}"),
        }
    }

    fn send_error(&mut self, sink: &mut dyn FrameSink, code: &str, message: &str, tab_id: u32) {
        let payload = RemoteErrorPayload {
            code: code.into(),
            message: message.into(),
        };
        self.send_json(sink, RemoteFrameType::Error, tab_id, &payload);
    }

    fn send_prompt_error(
        &mut self,
        sink: &mut dyn FrameSink,
        prompt_id: &str,
        code: &str,
        message: &str,
        tab_id: u32,
    ) {
        self.send_json(
            sink,
            RemoteFrameType::Error,
            tab_id,
            &serde_json::json!({ "code": code, "message": message, "prompt_id": prompt_id }),
        );
    }

    // ----- connection -------------------------------------------------------

    /// The agent connected to the socket.
    pub fn on_connected(&mut self, env: &mut dyn HostEnv, sink: &mut dyn FrameSink) {
        self.release_terminal_viewport(env);
        self.ipc_connected = true;
        self.send_initial_state(env, sink);
    }

    /// The agent went away.
    pub fn on_disconnected(&mut self, env: &mut dyn HostEnv) {
        self.release_terminal_viewport(env);
        self.ipc_connected = false;
        self.resume_enabled = false;
        self.session_status = None;
        self.connected_device_id = None;
        self.connected_device_name = None;
        self.app_state = RemoteClientAppState::Foreground;
        self.stream_mode = RemoteClientStreamMode::Full;
        self.presentation = None;
        self.output_timing = false;
        self.terminal_size_sent = None;
        self.grid_sent = None;
        self.activity = None;
        self.pending_output = None;
        self.devices_dirty = true;
    }

    /// The agent was stopped (`stopAgent`).
    pub fn on_agent_stopped(&mut self) {
        self.replay = Replay::default();
        self.resume_enabled = false;
        self.output_timing = false;
        self.pending_output = None;
        self.pending_protected.clear();
    }

    /// Revoking the connected device marks the session disconnected.
    pub fn on_device_revoked(&mut self, id: &str) {
        if self.connected_device_id.as_deref() == Some(id) {
            self.replay = Replay::default();
            self.connected_device_id = None;
            self.connected_device_name = None;
            self.session_status = Some("disconnected".into());
            self.output_timing = false;
            self.pending_output = None;
        }
        self.devices_dirty = true;
    }

    fn send_initial_state(&mut self, env: &mut dyn HostEnv, sink: &mut dyn FrameSink) {
        self.send_pending_approvals(env, sink);
        if !self.full() {
            self.send_prompts(env, sink, true);
            return;
        }
        self.send_tab_list(env, sink, true);
        // Current phones subscribe after the live list. Sending the Mac
        // selection here would invalidate their cursor before it arrives.
        if !self.resume_enabled {
            self.send_selected_snapshot(env, sink);
        }
        self.send_activity(env, sink, true);
    }

    // ----- frames from the agent --------------------------------------------

    pub fn handle_frame(
        &mut self,
        frame: RemoteFrame,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
    ) {
        let Some(kind) = frame.frame_type() else {
            log::warn!("Unknown IPC frame type: 0x{:x}", frame.type_);
            return;
        };
        fn decode<T: serde::de::DeserializeOwned>(frame: &RemoteFrame, what: &str) -> Option<T> {
            serde_json::from_slice(&frame.payload)
                .map_err(|err| log::warn!("Failed to decode {what}: {err}"))
                .ok()
        }
        match kind {
            RemoteFrameType::PairingInfo => {
                if let Some(info) = decode::<RemotePairingInfo>(&frame, "pairing info") {
                    self.pairing_info = Some(info);
                    self.devices_dirty = true;
                }
            }
            RemoteFrameType::SessionReady => {
                self.resume_enabled = serde_json::from_slice::<serde_json::Value>(&frame.payload)
                    .is_ok_and(|ready| ready["terminal_resume"] == true);
                // A new phone can use the same helper and IPC connection.
                self.output_timing = false;
                self.pending_output = None;
                self.release_terminal_viewport(env);
                self.ipc_connected = true;
                self.send_initial_state(env, sink);
            }
            RemoteFrameType::SessionStatus => {
                let Some(status) = decode::<RemoteSessionStatus>(&frame, "session status") else {
                    return;
                };
                let ready = status.status == "ready";
                if !ready {
                    self.output_timing = false;
                    self.pending_output = None;
                    self.release_terminal_viewport(env);
                }
                self.session_status = Some(status.status);
                self.connected_device_id = status.paired_device_id.filter(|s| !s.is_empty());
                self.connected_device_name = status.paired_device_name.filter(|s| !s.is_empty());
                if ready {
                    self.send_initial_state(env, sink);
                }
                self.devices_dirty = true;
            }
            RemoteFrameType::TabSwitch => {
                let Some(payload) = decode::<RemoteTabSwitchPayload>(&frame, "tab switch") else {
                    return;
                };
                match self.registry.key(payload.tab_id) {
                    Some(key) if !self.viewer_sharing && env.select(key) => {
                        self.release_terminal_viewport(env);
                        self.selected_tab_id = Some(payload.tab_id);
                        self.send_checkpoint(env, sink, payload.tab_id, Cursor::requested(&frame));
                    }
                    _ => self.send_error(
                        sink,
                        "tab_unavailable",
                        "That tab is no longer available for remote control.",
                        payload.tab_id,
                    ),
                }
            }
            RemoteFrameType::Input => self.handle_input(frame, env, sink),
            RemoteFrameType::KeyInput => self.handle_keys(frame, env, sink),
            RemoteFrameType::PaneInput => self.handle_pane_input(frame, env, sink),
            RemoteFrameType::InteractivePromptResponse => {
                self.handle_prompt_response(frame, env, sink)
            }
            RemoteFrameType::RemoteTelemetry => {
                if let Some(event) =
                    decode::<RemoteClientTelemetryEvent>(&frame, "remote telemetry")
                {
                    env.store_telemetry(event);
                }
            }
            RemoteFrameType::ClientState => {
                let Some(payload) = decode::<RemoteClientStatePayload>(&frame, "client state")
                else {
                    return;
                };
                // A repeated report that changes nothing must not resend the
                // whole terminal: the phone reports state for push tokens too.
                let unchanged = self.app_state == payload.app_state
                    && self.stream_mode == payload.stream_mode
                    && self.presentation == payload.terminal_presentation
                    && self.last_tab_list.is_some();
                self.app_state = payload.app_state;
                let previous = self.stream_mode;
                self.stream_mode = payload.stream_mode;
                self.presentation = payload.terminal_presentation;
                self.output_timing = payload.supports_output_timing.unwrap_or(false);
                if previous != payload.stream_mode
                    && payload.stream_mode == RemoteClientStreamMode::ApprovalsOnly
                {
                    self.pending_output = None;
                }
                if self.app_state != RemoteClientAppState::Foreground
                    || !self.full()
                    || self.presentation != Some(RemoteTerminalPresentation::Replay)
                {
                    self.release_terminal_viewport(env);
                }
                if self.full() {
                    if !unchanged {
                        self.send_initial_state(env, sink);
                    }
                } else {
                    self.send_pending_approvals(env, sink);
                    self.send_prompts(env, sink, true);
                }
            }
            RemoteFrameType::TerminalViewport => {
                let changed = if frame.tab_id == 0 && frame.payload.is_empty() {
                    self.release_terminal_viewport(env)
                } else if let Some(dimensions) =
                    decode::<RemoteTerminalViewport>(&frame, "terminal viewport")
                        .and_then(RemoteTerminalViewport::dimensions)
                {
                    self.update_terminal_viewport(frame.tab_id, dimensions, env)
                } else {
                    false
                };
                let subscribe = self.resume_enabled
                    && frame.tab_id != 0
                    && self.stream_tab_id() == Some(frame.tab_id)
                    && serde_json::from_slice::<serde_json::Value>(&frame.payload)
                        .is_ok_and(|v| v["subscribe"] == true);
                if (changed || subscribe)
                    && let Some(tab) = self.stream_tab_id()
                {
                    self.send_checkpoint(env, sink, tab, Cursor::requested(&frame));
                }
            }
            RemoteFrameType::ApprovalResponse => self.handle_approval_response(frame, env, sink),
            RemoteFrameType::ViewerJoin => {
                if let Some(join) = decode::<ViewerJoinPayload>(&frame, "viewer join") {
                    self.viewer_inbox.push(ViewerInbound::Join(join));
                }
            }
            RemoteFrameType::ViewerLeave => {
                if let Some(leave) = decode::<ViewerLeavePayload>(&frame, "viewer leave") {
                    self.viewer_inbox
                        .push(ViewerInbound::Leave(leave.viewer_id));
                }
            }
            RemoteFrameType::Ping => {
                self.send(sink, RemoteFrameType::Pong, frame.tab_id, frame.payload);
            }
            RemoteFrameType::Error => {
                if let Ok(message) = String::from_utf8(frame.payload) {
                    self.last_error = Some(message);
                }
            }
            RemoteFrameType::CheckpointRequest => {
                // The phone lost output (it fell behind or was suspended) and
                // asks for the tab's current state again.
                if self.full()
                    && let Some(key) = self.registry.key(frame.tab_id)
                    && (!self.viewer_sharing || env.selected() == Some(key))
                {
                    self.send_snapshot(env, sink, frame.tab_id);
                }
            }
            // The agent's relay connection state; Settings does not show it yet.
            RemoteFrameType::RelayStatus => {}
            other => log::debug!("Unhandled IPC frame type: {other:?}"),
        }
    }

    fn resolve_input_target(
        &mut self,
        env: &mut dyn HostEnv,
        tab_id: u32,
    ) -> Option<(TabKey, u32)> {
        if tab_id == 0 {
            let key = env.selected()?;
            let id = self.registry.tab_id(key)?;
            return Some((key, id));
        }
        let key = self.registry.key(tab_id)?;
        env.tabs()
            .iter()
            .any(|t| t.key == key)
            .then_some((key, tab_id))
    }

    fn handle_input(
        &mut self,
        frame: RemoteFrame,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
    ) {
        let tab_id = frame.tab_id;
        let Ok(text) = String::from_utf8(frame.payload) else {
            self.send_error(
                sink,
                "invalid_input_encoding",
                "Remote input must be valid UTF-8.",
                tab_id,
            );
            return;
        };
        let Some((key, resolved)) = self.resolve_input_target(env, tab_id) else {
            self.send_error(
                sink,
                "tab_unavailable",
                "That tab cannot receive remote input right now.",
                tab_id,
            );
            return;
        };
        if let Some(flagged) = protection::flagged_termination_action(&text) {
            let request_id = uuid::Uuid::new_v4().to_string().to_uppercase();
            self.queue_protected_input(env, sink, request_id, text, (resolved, None), flagged);
            return;
        }
        let delivery = self.write_guarded(env, sink, (key, resolved, None), tab_id, &mut |env| {
            env.write_input(key, &text)
        });
        if delivery == Delivery::Failed {
            self.send_error(
                sink,
                "tab_unavailable",
                "That tab cannot receive remote input right now.",
                tab_id,
            );
        }
    }

    /// Type phone input through the Mac's dangerous-command guard without
    /// stranding the phone. Input the guard holds is offered to the phone as
    /// an approval (approve types it, deny drops it); while one waits, more
    /// input to that pane is refused with the approval sent again; a command
    /// on the block list is refused with an error and never left on screen.
    fn write_guarded(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        target: (TabKey, u32, Option<u64>),
        frame_tab: u32,
        write: &mut dyn FnMut(&mut dyn HostEnv) -> bool,
    ) -> Delivery {
        let (key, tab_id, pane_id) = target;
        let target = GuardHoldTarget {
            key,
            tab_id,
            pane_id,
        };
        if let Some(waiting) = env.input_hold(key, pane_id) {
            if waiting.blocked {
                // Only an acknowledgement on the Mac: it must not eat input.
                env.resolve_input_hold(key, pane_id, &waiting.id, false);
                self.forget_guard_hold(&waiting.id);
            } else {
                self.offer_guard_hold(env, sink, waiting, target);
                self.send_error(
                    sink,
                    "input_held",
                    "A command in this tab is waiting for approval. Approve or deny it before sending more input.",
                    frame_tab,
                );
                return Delivery::Held;
            }
        }
        if write(env) {
            return Delivery::Written;
        }
        match env.input_hold(key, pane_id) {
            Some(hold) if hold.blocked => {
                env.resolve_input_hold(key, pane_id, &hold.id, false);
                self.forget_guard_hold(&hold.id);
                let message = format!(
                    "The Mac's command guard blocked this command and did not run it: {}",
                    hold.note
                );
                self.send_error(sink, "command_blocked", &message, frame_tab);
                log::warn!("Remote: command guard blocked input for tab {tab_id}");
                Delivery::Blocked
            }
            Some(hold) => {
                self.offer_guard_hold(env, sink, hold, target);
                log::warn!("Remote: command guard hold offered for approval, tab {tab_id}");
                Delivery::Held
            }
            None => Delivery::Failed,
        }
    }

    fn forget_guard_hold(&mut self, id: &str) {
        if self.guard_holds.remove(id).is_some() {
            self.approvals.remove(id);
        }
    }

    /// Show a command-guard hold on the phone as an approval. A hold already
    /// shown is sent again, so the phone can always answer it.
    fn offer_guard_hold(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        hold: InputHold,
        target: GuardHoldTarget,
    ) {
        let now = env.now();
        self.guard_holds.insert(hold.id.clone(), target);
        let command = hold.command.trim().to_string();
        let mut request = ApprovalRequestPayload::new(&hold.id, &command, &command, iso8601(now));
        request.context_note = Some(format!("Held by the Mac's command guard. {}", hold.note));
        let request = self.approval_for_target(env, request, target.tab_id, target.pane_id);
        self.send_approval_request(&request, None, env, sink);
    }

    /// Drop approvals for holds that were answered on the Mac meanwhile.
    fn sync_guard_holds(&mut self, env: &mut dyn HostEnv) {
        let answered: Vec<String> = self
            .guard_holds
            .iter()
            .filter(|(id, target)| {
                env.input_hold(target.key, target.pane_id)
                    .is_none_or(|hold| &hold.id != *id)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in answered {
            self.forget_guard_hold(&id);
            log::info!("Remote: command guard hold {id} was answered on the Mac");
        }
    }

    pub fn ingest_claude_event(
        &mut self,
        event: &ClaudeCodeEvent,
        tab: Option<TabKey>,
        now: DateTime<Utc>,
    ) {
        self.structured.apply(event, tab, now);
    }

    pub fn ingest_codex_question(
        &mut self,
        tab: TabKey,
        session: &str,
        question: &chau7_next_core::runtime::codex_feedback::Prompt,
        now: DateTime<Utc>,
    ) {
        self.structured
            .apply_codex_question(tab, session, question, now);
    }

    pub fn resolve_codex_question(&mut self, session: &str, call_id: &str) {
        self.structured.resolve_codex_question(session, call_id);
    }

    fn handle_keys(&mut self, frame: RemoteFrame, env: &mut dyn HostEnv, sink: &mut dyn FrameSink) {
        let Ok(input) = serde_json::from_slice::<RemoteKeyInput>(&frame.payload) else {
            return;
        };
        let Some((key, resolved)) = self.resolve_input_target(env, frame.tab_id) else {
            return;
        };
        let delivery =
            self.write_guarded(env, sink, (key, resolved, None), frame.tab_id, &mut |env| {
                env.write_keys(key, None, &input.keys)
            });
        if delivery == Delivery::Failed {
            self.send_error(
                sink,
                "tab_unavailable",
                "That tab cannot receive keys right now.",
                frame.tab_id,
            );
        }
    }
    fn handle_pane_input(
        &mut self,
        frame: RemoteFrame,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
    ) {
        let Ok(input) = serde_json::from_slice::<RemotePaneInput>(&frame.payload) else {
            return;
        };
        let Some((key, resolved)) = self.resolve_input_target(env, frame.tab_id) else {
            return;
        };
        let tabs = env.tabs();
        let Some(pane) = tabs.iter().find(|tab| tab.key == key).and_then(|tab| {
            tab.panes
                .iter()
                .find(|pane| uuid::Uuid::from_u64_pair(0, pane.pane_id) == input.pane_id)
        }) else {
            return;
        };
        match (input.text, input.keys) {
            (Some(text), None) if text.len() <= 16384 => {
                if let Some(flagged) = protection::flagged_termination_action(&text) {
                    self.queue_protected_input(
                        env,
                        sink,
                        uuid::Uuid::new_v4().to_string(),
                        text,
                        (resolved, Some(pane.pane_id)),
                        flagged,
                    );
                } else {
                    let pane = pane.pane_id;
                    self.write_guarded(
                        env,
                        sink,
                        (key, resolved, Some(pane)),
                        frame.tab_id,
                        &mut |env| env.write_pane_input(key, pane, &text),
                    );
                }
            }
            (None, Some(keys)) => {
                let pane = pane.pane_id;
                self.write_guarded(
                    env,
                    sink,
                    (key, resolved, Some(pane)),
                    frame.tab_id,
                    &mut |env| env.write_keys(key, Some(pane), &keys),
                );
            }
            _ => {}
        }
    }
    fn handle_prompt_response(
        &mut self,
        frame: RemoteFrame,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
    ) {
        let Ok(response) = serde_json::from_slice::<RemotePromptResponse>(&frame.payload) else {
            return;
        };
        if let Some(submission) = self.answered_prompts.get(&response.prompt_id)
            && submission.still_current(env.now())
        {
            let (code, message) = if submission.awaiting_codex {
                (
                    "prompt_reply_pending",
                    "Chau7 is still waiting for Codex to confirm the answer.",
                )
            } else {
                (
                    "stale_prompt",
                    "That prompt has already been answered. Refresh before answering.",
                )
            };
            self.send_prompt_error(sink, &response.prompt_id, code, message, frame.tab_id);
            self.send_activity(env, sink, true);
            return;
        }
        let Some((key, resolved)) = self.resolve_input_target(env, frame.tab_id) else {
            return;
        };
        let tabs = env.tabs();
        let now = env.now();
        let prompts = self.current_prompts(env, &tabs, now);
        let Some(prompt) = prompts
            .iter()
            .find(|prompt| prompt.id == response.prompt_id)
        else {
            self.send_prompt_error(
                sink,
                &response.prompt_id,
                "stale_prompt",
                "That prompt or terminal pane is no longer available. Refresh before answering.",
                frame.tab_id,
            );
            self.send_activity(env, sink, true);
            return;
        };
        let panes: Vec<uuid::Uuid> = tabs
            .iter()
            .filter(|tab| tab.key == key)
            .flat_map(|tab| &tab.panes)
            .map(|pane| uuid::Uuid::from_u64_pair(0, pane.pane_id))
            .collect();
        if prompt.tab_id != resolved
            || prompt.pane_id != Some(response.pane_id)
            || !panes.contains(&response.pane_id)
        {
            self.send_prompt_error(
                sink,
                &response.prompt_id,
                "stale_prompt",
                "That prompt or terminal pane is no longer available. Refresh before answering.",
                frame.tab_id,
            );
            self.send_activity(env, sink, true);
            return;
        }
        let pane = response.pane_id.as_u64_pair().1;
        let target = tabs
            .iter()
            .find(|tab| tab.key == key)
            .and_then(|tab| tab.panes.iter().find(|candidate| candidate.pane_id == pane));
        let codex = response.action == Action::CodexAnswer
            || prompt.tool_name.to_ascii_lowercase().contains("codex")
            || target
                .and_then(|pane| pane.ai_provider.as_deref())
                .is_some_and(|provider| provider.eq_ignore_ascii_case("codex"));
        let written = if codex {
            let entry = target
                .and_then(|pane| pane.ai_session_id.as_deref())
                .and_then(|session| self.structured.entry(key, session, now))
                .filter(|entry| {
                    entry.accepts_reply
                        && entry.is_codex_question()
                        && prompt.id
                            == format!(
                                "tab-{resolved}-pane-{}-{}",
                                pane_uuid(pane),
                                entry.signature
                            )
                })
                .map(|entry| entry.session_id.clone());
            let Some((session, answer)) =
                entry.zip(response.codex_answer(prompt, resolved, &panes))
            else {
                self.send_prompt_error(
                    sink,
                    &response.prompt_id,
                    "codex_question_unavailable",
                    "This Codex question could not be verified. Open the terminal to answer it.",
                    frame.tab_id,
                );
                self.send_activity(env, sink, true);
                return;
            };
            let delivery = self.write_guarded(
                env,
                sink,
                (key, resolved, Some(pane)),
                frame.tab_id,
                &mut |env| env.write_codex_answer(key, pane, &session, &prompt.prompt, answer),
            );
            if delivery == Delivery::Failed {
                self.send_prompt_error(
                    sink,
                    &response.prompt_id,
                    "codex_question_unavailable",
                    "Open this question in the Codex terminal and try again.",
                    frame.tab_id,
                );
            }
            delivery == Delivery::Written
        } else {
            let Some(text) = response.response_text(prompt, resolved, &panes) else {
                self.send_prompt_error(
                    sink,
                    &response.prompt_id,
                    "stale_prompt",
                    "That prompt or terminal pane is no longer available. Refresh before answering.",
                    frame.tab_id,
                );
                self.send_activity(env, sink, true);
                return;
            };
            if let Some(flagged) = protection::flagged_termination_action(&text) {
                self.queue_protected_input(
                    env,
                    sink,
                    uuid::Uuid::new_v4().to_string(),
                    text,
                    (resolved, Some(pane)),
                    flagged,
                );
                return;
            }
            let keys = navigation_keys(&text);
            let delivery = self.write_guarded(
                env,
                sink,
                (key, resolved, Some(pane)),
                frame.tab_id,
                &mut |env| match &keys {
                    Some(keys) => env.write_keys(key, Some(pane), keys),
                    None => env.write_pane_input(key, pane, &text),
                },
            );
            if delivery == Delivery::Failed {
                self.send_prompt_error(
                    sink,
                    &response.prompt_id,
                    "tab_unavailable",
                    "This pane could not receive your reply. Open the terminal to check it.",
                    frame.tab_id,
                );
            }
            delivery == Delivery::Written
        };
        if written && response.action != Action::Toggle {
            if self.answered_prompts.len() >= 128
                && let Some(oldest) = self
                    .answered_prompts
                    .iter()
                    .min_by_key(|(_, submission)| submission.sent_at)
                    .map(|(id, _)| id.clone())
            {
                self.answered_prompts.remove(&oldest);
            }
            self.answered_prompts.insert(
                response.prompt_id,
                PromptSubmission {
                    sent_at: env.now(),
                    awaiting_codex: codex,
                },
            );
        }
        self.send_activity(env, sink, true);
    }

    // ----- approvals --------------------------------------------------------

    fn purge_expired(&mut self, now: DateTime<Utc>) {
        let expired: Vec<String> = self
            .pending_protected
            .iter()
            .filter(|(_, p)| {
                (now - p.created_at).num_milliseconds() > PROTECTED_INPUT_TTL_SECS * 1000
            })
            .map(|(k, _)| k.clone())
            .collect();
        for key in expired {
            if let Some(input) = self.pending_protected.remove(&key) {
                log::info!(
                    "Remote: expired protected action for tab {} after {PROTECTED_INPUT_TTL_SECS}s",
                    input.tab_id
                );
            }
            self.approvals.remove(&key);
        }
    }

    fn tab_and_main(&self, tabs: &[TabInfo], tab_id: u32) -> Option<TabInfo> {
        let key = self.registry.key(tab_id)?;
        tabs.iter().find(|t| t.key == key).cloned()
    }

    fn context_for(
        &self,
        tab: &TabInfo,
        tab_id: u32,
        request: &ApprovalRequestPayload,
        now: DateTime<Utc>,
    ) -> Option<ApprovalContext> {
        let pane = tab.main()?;
        Some(ApprovalContext {
            request_id: request.request_id.clone(),
            tab_id,
            tab_title: request
                .tab_title
                .clone()
                .unwrap_or_else(|| tab.activity_title()),
            tool_name: request
                .tool_name
                .clone()
                .unwrap_or_else(|| tool_name(pane, tab)),
            project_name: request.project_name.clone().or_else(|| project_name(pane)),
            branch_name: request
                .branch_name
                .clone()
                .or_else(|| trimmed(pane.git_branch.as_deref())),
            current_directory: request
                .current_directory
                .clone()
                .or_else(|| trimmed(pane.cwd.as_deref())),
            recent_command: request
                .recent_command
                .clone()
                .or_else(|| recent_command(tab)),
            context_note: request.context_note.clone().or_else(|| context_note(pane)),
            session_id: request
                .session_id
                .clone()
                .or_else(|| pane.ai_session_id.clone()),
            command: request.command.clone(),
            flagged_command: request.flagged_command.clone(),
            requested_at: parse_iso8601(&request.timestamp, now),
        })
    }

    /// `registerApprovalContext`: tie the request to its explicit MCP target,
    /// protected input target, or selected tab (for legacy unscoped requests).
    fn register_approval(
        &mut self,
        env: &mut dyn HostEnv,
        request: &ApprovalRequestPayload,
        explicit_target: Option<TabKey>,
    ) -> bool {
        let now = env.now();
        let tabs = env.tabs();
        let target = match explicit_target {
            Some(key) => self.registry.tab_id(key),
            None => match (
                self.pending_protected.get(&request.request_id),
                self.guard_holds.get(&request.request_id),
            ) {
                (Some(input), _) => Some(input.tab_id),
                (None, Some(hold)) => Some(hold.tab_id),
                (None, None) => env.selected().and_then(|key| self.registry.tab_id(key)),
            },
        };
        let Some(tab_id) = target else { return false };
        let Some(tab) = self.tab_and_main(&tabs, tab_id) else {
            return false;
        };
        if let Some(context) = self.context_for(&tab, tab_id, request, now) {
            self.approvals.insert(request.request_id.clone(), context);
            true
        } else {
            false
        }
    }

    /// Show an approval on the phone (`sendApprovalRequest`). MCP command
    /// approvals come here; nothing is kept while the agent is not connected.
    pub fn send_approval_request(
        &mut self,
        request: &ApprovalRequestPayload,
        explicit_target: Option<TabKey>,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
    ) {
        if !self.ipc_connected {
            return;
        }
        if explicit_target.is_some() {
            self.send_tab_list(env, sink, false);
        }
        let registered = self.register_approval(env, request, explicit_target);
        if explicit_target.is_some() && !registered {
            log::info!(
                "Remote: skipped approval {} because its target tab is no longer available",
                request.request_id
            );
            return;
        }
        let enriched = self
            .approvals
            .get(&request.request_id)
            .map(ApprovalContext::payload)
            .unwrap_or_else(|| request.clone());
        self.send_approval_payload(sink, &enriched, env.spine_seq());
        self.send_activity(env, sink, false);
        log::info!("Remote: sent approval request {}", request.request_id);
    }

    fn queue_protected_input(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        request_id: String,
        text: String,
        target: (u32, Option<u64>),
        flagged: &str,
    ) {
        let (tab_id, pane_id) = target;
        let now = env.now();
        self.purge_expired(now);
        if self.pending_protected.len() >= MAX_PENDING_PROTECTED_INPUTS {
            log::warn!(
                "Remote: pending protected inputs at capacity ({MAX_PENDING_PROTECTED_INPUTS}), dropping oldest"
            );
            if let Some(oldest) = self
                .pending_protected
                .iter()
                .min_by_key(|(_, p)| p.created_at)
                .map(|(k, _)| k.clone())
            {
                self.pending_protected.remove(&oldest);
                self.approvals.remove(&oldest);
            }
        }
        self.pending_protected.insert(
            request_id.clone(),
            ProtectedInput {
                tab_id,
                pane_id,
                text: text.clone(),
                created_at: now,
            },
        );
        let command = text.trim().to_string();
        let request = ApprovalRequestPayload::new(&request_id, &command, flagged, iso8601(now));
        let request = self.approval_for_target(env, request, tab_id, pane_id);
        self.send_approval_request(&request, None, env, sink);
        log::warn!("Remote: queued protected action approval for tab {tab_id}");
    }

    /// Register `request` with the context of the pane its input targets,
    /// and return it filled in from that pane.
    fn approval_for_target(
        &mut self,
        env: &mut dyn HostEnv,
        request: ApprovalRequestPayload,
        tab_id: u32,
        pane_id: Option<u64>,
    ) -> ApprovalRequestPayload {
        let now = env.now();
        let tabs = env.tabs();
        let Some(mut tab) = self.tab_and_main(&tabs, tab_id) else {
            return request;
        };
        if let Some(pane) = pane_id
            && let Some(index) = tab.panes.iter().position(|value| value.pane_id == pane)
        {
            tab.main_pane = index;
        }
        let Some(context) = self.context_for(&tab, tab_id, &request, now) else {
            return request;
        };
        let filled = context.payload();
        self.approvals.insert(request.request_id.clone(), context);
        filled
    }

    fn handle_approval_response(
        &mut self,
        frame: RemoteFrame,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
    ) {
        self.purge_expired(env.now());
        let Ok(response) = serde_json::from_slice::<ApprovalResponsePayload>(&frame.payload) else {
            log::warn!("Failed to decode approval response");
            return;
        };
        if let Some(result) = self
            .approval_results
            .iter()
            .find(|result| result.request_id == response.request_id)
        {
            if response.expects_result {
                self.send_json(sink, RemoteFrameType::ApprovalResult, 0, &result.clone());
            }
            return;
        }

        let context = self.approvals.remove(&response.request_id);
        let mut result = ApprovalResultPayload {
            request_id: response.request_id,
            approved: response.approved,
            accepted: true,
            message: None,
        };
        let mut tab_id = 0;
        if let Some(hold) = self.guard_holds.remove(&result.request_id) {
            tab_id = hold.tab_id;
            let outcome =
                env.resolve_input_hold(hold.key, hold.pane_id, &result.request_id, result.approved);
            match outcome {
                HoldResolution::Delivered | HoldResolution::Dropped => {}
                HoldResolution::Stale => {
                    result.accepted = false;
                    result.message = Some(
                        "The terminal changed. Open the terminal to review the command again."
                            .into(),
                    );
                }
                HoldResolution::Gone => {
                    result.accepted = false;
                }
            }
        } else if let Some(input) = self.pending_protected.remove(&result.request_id) {
            tab_id = input.tab_id;
            if result.approved {
                let key = if input.tab_id == 0 {
                    env.selected()
                } else {
                    self.registry.key(input.tab_id)
                };
                let delivery = key.map_or(Delivery::Failed, |key| {
                    self.write_guarded(
                        env,
                        sink,
                        (key, input.tab_id, input.pane_id),
                        input.tab_id,
                        &mut |env| match input.pane_id {
                            Some(pane) => env.write_pane_input(key, pane, &input.text),
                            None => env.write_input(key, &input.text),
                        },
                    )
                });
                match delivery {
                    Delivery::Written => {}
                    Delivery::Held => {
                        result.message =
                            Some("The command guard is waiting for another approval.".into());
                    }
                    Delivery::Blocked | Delivery::Failed => {
                        result.accepted = false;
                        result.message =
                            Some("The Mac did not run this command. Check the terminal.".into());
                    }
                }
            }
        } else {
            result.accepted = env.resolve_approval(&result.request_id, result.approved);
            if let Some(key) = context.and_then(|c| self.registry.key(c.tab_id)) {
                env.clear_persistent_style(key);
            }
        }
        if !result.accepted && result.message.is_none() {
            result.message = Some("This approval is no longer waiting on the Mac.".into());
        }
        if response.expects_result {
            self.send_json(sink, RemoteFrameType::ApprovalResult, 0, &result);
        } else if !result.accepted
            && let Some(message) = &result.message
        {
            self.send_error(sink, "approval_stale", message, tab_id);
        }
        // Keep the first terminal outcome so a reconnect or lost receipt can
        // replay the result without applying the decision or input twice.
        if self.approval_results.len() >= 128 {
            self.approval_results.pop_front();
        }
        self.approval_results.push_back(result);
        self.send_activity(env, sink, false);
    }

    fn send_approval_payload(
        &mut self,
        sink: &mut dyn FrameSink,
        payload: &ApprovalRequestPayload,
        spine_seq: Option<u64>,
    ) {
        let mut wire =
            chau7_next_core::remote::push_composition::compose_approval(payload, spine_seq);
        wire["response_confirmation"] = serde_json::Value::Bool(true);
        self.send_json(sink, RemoteFrameType::ApprovalRequest, 0, &wire);
    }

    fn send_pending_approvals(&mut self, env: &mut dyn HostEnv, sink: &mut dyn FrameSink) {
        if !self.ipc_connected {
            return;
        }
        self.purge_expired(env.now());
        let mut contexts: Vec<ApprovalContext> = self.approvals.values().cloned().collect();
        contexts.sort_by_key(|c| c.requested_at);
        for context in contexts {
            self.send_approval_payload(sink, &context.payload(), env.spine_seq());
        }
    }

    // ----- tabs, snapshots, output ------------------------------------------

    fn entries(tabs: &[TabInfo], selected: Option<TabKey>) -> Vec<RemoteTabRegistryEntry<TabKey>> {
        tabs.iter()
            .map(|tab| {
                let main = tab.main();
                RemoteTabRegistryEntry {
                    key: tab.key,
                    session: main.map(|p| p.session_id),
                    title: tab.title.clone(),
                    project_name: main.and_then(project_name),
                    branch_name: main.and_then(|p| trimmed(p.git_branch.as_deref())),
                    is_active: Some(tab.key) == selected,
                    is_mcp_controlled: tab.is_mcp_controlled,
                }
            })
            .collect()
    }

    /// Rebuild the tab IDs; send the list when it changed (or `force`).
    /// Returns whether it was sent.
    fn send_tab_list(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        force: bool,
    ) -> bool {
        let tabs = env.tabs();
        let selected = env.selected();
        if tabs.is_empty() {
            log::info!("Remote: no controllable tabs");
        }
        let descriptors = self.registry.rebuild(&Self::entries(&tabs, selected));
        self.replay
            .retain(|session| self.registry.tab_id_for_session(session).is_some());
        self.selected_tab_id = selected.and_then(|k| self.registry.tab_id(k));
        if !self.full() || (!force && self.last_tab_list.as_ref() == Some(&descriptors)) {
            return false;
        }
        let mut payload = RemoteTabListPayload {
            capabilities: [
                "key_input",
                "scoped_prompt_response",
                "pane_input",
                "codex_question_reply",
                "approval_result",
                "checkpoint_request",
                RemoteTerminalViewport::CAPABILITY,
            ]
            .map(str::to_string)
            .to_vec(),
            tabs: descriptors.clone(),
        };
        if self.resume_enabled {
            payload.capabilities.push("terminal_resume".into());
        }
        self.last_tab_list = Some(descriptors);
        self.send_json(sink, RemoteFrameType::TabList, 0, &payload);
        log::info!("Remote: sent tab list with {} tabs", payload.tabs.len());
        true
    }

    fn send_selected_snapshot(&mut self, env: &mut dyn HostEnv, sink: &mut dyn FrameSink) {
        if !self.full() {
            return;
        }
        if let Some(tab_id) = self.stream_tab_id() {
            self.send_snapshot(env, sink, tab_id);
        }
    }

    fn key_for(&self, env: &mut dyn HostEnv, tab_id: u32) -> Option<TabKey> {
        if tab_id == 0 {
            env.selected()
        } else {
            self.registry.key(tab_id)
        }
    }

    /// Text snapshot then grid snapshot of a tab (`sendSnapshot`).
    pub fn send_snapshot(&mut self, env: &mut dyn HostEnv, sink: &mut dyn FrameSink, tab_id: u32) {
        self.send_checkpoint(env, sink, tab_id, None);
    }

    fn send_checkpoint(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        tab_id: u32,
        requested: Option<Cursor>,
    ) {
        if self.full()
            && let Some(key) = self.key_for(env, tab_id)
        {
            let session = self
                .resume_enabled
                .then(|| env.main_session_id(key))
                .flatten();
            let delta = session.zip(requested).and_then(|(id, cursor)| {
                self.replay.missing(id, cursor).map(|bytes| (cursor, bytes))
            });
            let checkpoint = if let Some((cursor, bytes)) = delta {
                Some((Some(cursor), true, bytes))
            } else {
                env.text_snapshot(key).map(|text| {
                    (
                        session.map(|id| self.replay.checkpoint(id)),
                        false,
                        RemoteOutputTuning::cap_snapshot(&text),
                    )
                })
            };
            if let Some((position, delta, data)) = checkpoint {
                // Both the screen and replay already include this batch.
                if self
                    .pending_output
                    .as_ref()
                    .is_some_and(|p| p.tab_id == tab_id)
                {
                    self.pending_output = None;
                }
                let mut frame = RemoteFrame::new(
                    RemoteFrameType::Snapshot.raw_value(),
                    tab_id,
                    self.next_seq(),
                    data,
                );
                if let Some(cursor) = position {
                    cursor.wrap(&mut frame, delta);
                }
                sink.send(frame);
            }
        }
        self.sync_terminal_size(env, sink, tab_id, true);
        // A checkpoint always carries its grid, even an unchanged one.
        self.grid_sent = None;
        self.send_grid_snapshot(env, sink, tab_id, true);
    }

    fn send_grid_snapshot(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        tab_id: u32,
        force: bool,
    ) {
        if self.ipc_connected
            && self.full()
            && self.uses_grids()
            && let Some(key) = self.key_for(env, tab_id)
            && let Some(actual_tab) = self.registry.tab_id(key)
            && let Some(grid) = env.queue_grid_snapshot(key, actual_tab, force)
        {
            self.send_grid(sink, tab_id, grid);
        }
    }

    pub(crate) fn streams_terminal(&self) -> bool {
        self.full()
    }

    /// A helper socket alone does not mean a phone is consuming terminal grids.
    pub(super) fn live_terminal(&self) -> bool {
        self.ipc_connected && self.session_status.as_deref() == Some("ready") && self.full()
    }

    /// Resolve the leased phone session or the current Mac selection.
    /// Neither this read nor enqueue copies grid data.
    pub(crate) fn grid_capture_scope(
        &self,
        env: &mut dyn HostEnv,
        epoch: u64,
    ) -> Option<chau7_next_core::remote::grid_delivery::GridCaptureScope> {
        if !self.ipc_connected || !self.full() {
            return None;
        }
        let key = if let Some(lease) = &self.terminal_viewport {
            lease.key
        } else {
            env.selected()?
        };
        let session = env.main_session_id(key)?;
        if self
            .terminal_viewport
            .as_ref()
            .is_some_and(|lease| lease.session != session)
        {
            return None;
        }
        Some(chau7_next_core::remote::grid_delivery::GridCaptureScope {
            epoch,
            tab: self.registry.tab_id(key)?,
            session,
        })
    }
    pub(crate) fn capture_selected_grid(&self, env: &mut dyn HostEnv, force: bool) {
        if self.uses_grids()
            && let Some(scope) = self.grid_capture_scope(env, 0)
            && let Some(key) = self.registry.key(scope.tab)
        {
            let _ = env.queue_grid_snapshot(key, scope.tab, force);
        }
    }
    pub(crate) fn deliver_grid_result(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        epoch: u64,
        result: super::snapshot::GridCaptureResult,
    ) -> bool {
        let current = self.grid_capture_scope(env, epoch);
        if !chau7_next_core::remote::grid_delivery::should_deliver(
            result.scope,
            epoch,
            current.map(|s| s.tab),
            current.map(|s| s.session),
            self.ipc_connected,
            self.full(),
        ) {
            return false;
        }
        if self.uses_grids()
            && let Some(payload) = result.payload
        {
            return self.send_grid(sink, result.scope.tab, payload);
        }
        false
    }

    /// Output of a session (`recordOutput`): kept when it belongs to the
    /// selected tab. Returns true when the batch is full and should be sent now.
    pub(super) fn remember_output(&mut self, session: u64, data: &[u8]) {
        self.replay.append(session, data);
    }

    pub fn record_output(&mut self, session: u64, data: &[u8]) -> bool {
        let position = self
            .replay
            .append(session, data)
            .filter(|_| self.resume_enabled);
        if !self.ipc_connected || !self.full() {
            return false;
        }
        let Some(tab_id) = self.registry.tab_id_for_session(session) else {
            return false;
        };
        if Some(tab_id) != self.stream_tab_id() {
            return false;
        }
        match &mut self.pending_output {
            Some(batch) if batch.tab_id == tab_id => batch.bytes.extend_from_slice(data),
            _ => {
                self.pending_output = Some(PendingOutput {
                    position,
                    tab_id,
                    bytes: data.to_vec(),
                    captured_us: self
                        .output_timing
                        .then(|| Utc::now().timestamp_micros() as u64),
                });
            }
        }
        self.pending_output
            .as_ref()
            .is_some_and(|batch| batch.bytes.len() >= RemoteOutputTuning::MAX_PENDING_BYTES_PER_TAB)
    }

    pub fn has_pending_output(&self) -> bool {
        self.pending_output.is_some()
    }

    pub(super) fn discard_pending_output(&mut self) {
        self.pending_output = None;
    }

    /// Send the batched output, then a fresh grid snapshot (`flushPendingOutput`).
    /// Returns the bytes sent (viewers get them too).
    pub fn flush_output(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
    ) -> Option<Vec<u8>> {
        let PendingOutput {
            position,
            tab_id,
            bytes: data,
            captured_us,
        } = self.pending_output.take()?;
        if !self.full() || !self.ipc_connected || Some(tab_id) != self.stream_tab_id() {
            return None;
        }
        let timing = captured_us
            .filter(|_| self.output_timing)
            .map(|start| (start, Utc::now().timestamp_micros() as u64));
        let mut frame = RemoteFrame::output(tab_id, self.next_seq(), &data, timing);
        if let Some(cursor) = position {
            cursor.wrap(&mut frame, true);
        }
        sink.send(frame);
        // Output is what switches a program to or from the alternate screen.
        self.sync_terminal_size(env, sink, tab_id, false);
        self.send_grid_snapshot(env, sink, tab_id, false);
        Some(data)
    }

    // ----- activity and prompts ---------------------------------------------

    fn current_activity(
        &self,
        tabs: &[TabInfo],
        selected: Option<TabKey>,
        now: DateTime<Utc>,
    ) -> Option<RemoteActivityState> {
        let mut candidates = Vec::new();
        for tab in tabs {
            let Some(tab_id) = self.registry.tab_id(tab.key) else {
                continue;
            };
            let is_selected = Some(tab.key) == selected;
            if let Some(approval) = self
                .approvals
                .values()
                .filter(|a| a.tab_id == tab_id)
                .max_by_key(|a| a.requested_at)
            {
                let mut c = RemoteActivityCandidate::new(
                    format!("tab-{tab_id}-approval"),
                    tab_id,
                    &approval.tab_title,
                    &approval.tool_name,
                    RemoteActivityStatus::WaitingInput,
                    is_selected,
                    approval.requested_at,
                );
                c.project_name = approval.project_name.clone();
                c.session_id = approval.session_id.clone();
                c.detail = Some(approval.approval().display_command().to_string());
                c.started_at = Some(approval.requested_at);
                c.approval = Some(approval.approval());
                candidates.push(c);
            }
            for pane in &tab.panes {
                if pane.ai_app.is_none()
                    && pane.ai_provider.is_none()
                    && pane.ai_session_id.is_none()
                {
                    continue;
                }
                let structured = pane
                    .ai_session_id
                    .as_deref()
                    .and_then(|session| self.structured.entry(tab.key, session, now));
                let (status, detail) = if let Some(entry) = structured {
                    (
                        RemoteActivityStatus::WaitingInput,
                        Some(entry.prompt.clone()),
                    )
                } else {
                    match pane.status {
                        CommandStatus::ApprovalRequired => (
                            RemoteActivityStatus::WaitingInput,
                            Some("Approval required".into()),
                        ),
                        CommandStatus::WaitingForInput => (
                            RemoteActivityStatus::WaitingInput,
                            pane.at_prompt.then(|| "Waiting at prompt".to_string()),
                        ),
                        CommandStatus::Running => (RemoteActivityStatus::Running, None),
                        CommandStatus::Stuck => (
                            RemoteActivityStatus::Running,
                            Some("No output for a while".to_string()),
                        ),
                        CommandStatus::Idle | CommandStatus::Done | CommandStatus::Exited => {
                            match recent_completion(tab, now) {
                                Some(outcome) => outcome,
                                None => continue,
                            }
                        }
                    }
                };
                let mut c = RemoteActivityCandidate::new(
                    format!("tab-{tab_id}-pane-{}", pane_uuid(pane.pane_id)),
                    tab_id,
                    tab.activity_title(),
                    tool_name(pane, tab),
                    status,
                    is_selected,
                    updated_at(pane, tab, now),
                );
                c.project_name = project_name(pane);
                c.session_id = pane.ai_session_id.clone();
                c.detail = detail;
                c.started_at = tab.last_command.as_ref().map(|lc| lc.start_time);
                candidates.push(c);
            }
        }
        activity_state::project(&candidates)
    }

    fn current_prompts(
        &self,
        env: &mut dyn HostEnv,
        tabs: &[TabInfo],
        now: DateTime<Utc>,
    ) -> Vec<RemoteInteractivePrompt> {
        let mut prompts = Vec::new();
        for tab in tabs {
            let Some(tab_id) = self.registry.tab_id(tab.key) else {
                continue;
            };
            for pane in &tab.panes {
                let structured = pane
                    .ai_session_id
                    .as_deref()
                    .and_then(|session| self.structured.entry(tab.key, session, now));
                if structured.is_none()
                    && !matches!(
                        pane.status,
                        CommandStatus::WaitingForInput | CommandStatus::ApprovalRequired
                    )
                {
                    continue;
                }
                let tool = tool_name(pane, tab);
                let detected = env
                    .pane_text(tab.key, pane.pane_id)
                    .and_then(|text| interactive_prompt_detector::detect(&text, &tool));
                let (signature, prompt, detail, options, detected_at, multi) =
                    if let Some(entry) = structured {
                        let options = if entry.is_codex_question() || !entry.options.is_empty() {
                            entry.options.clone()
                        } else {
                            detected.map(|value| value.options).unwrap_or_default()
                        };
                        if options.is_empty() && !entry.accepts_reply {
                            continue;
                        }
                        (
                            entry.signature.clone(),
                            entry.prompt.clone(),
                            entry.detail.clone(),
                            options,
                            entry.created_at,
                            Some(entry.is_multi_select),
                        )
                    } else if let Some(detected) = detected {
                        (
                            detected.signature,
                            detected.prompt,
                            detected.detail,
                            detected.options,
                            updated_at(pane, tab, now),
                            None,
                        )
                    } else {
                        continue;
                    };
                prompts.push(RemoteInteractivePrompt {
                    id: format!(
                        "tab-{tab_id}-pane-{}-{}",
                        pane_uuid(pane.pane_id),
                        signature
                    ),
                    tab_id,
                    tab_title: tab.activity_title(),
                    tool_name: if structured.is_some_and(|entry| entry.is_codex_question()) {
                        "Codex".into()
                    } else {
                        tool
                    },
                    project_name: project_name(pane),
                    branch_name: trimmed(pane.git_branch.as_deref()),
                    current_directory: trimmed(pane.cwd.as_deref()),
                    prompt,
                    detail,
                    options,
                    detected_at,
                    pane_id: Some(uuid::Uuid::from_u64_pair(0, pane.pane_id)),
                    is_multi_select: multi,
                });
            }
        }
        prompts
    }

    /// `sendRemoteActivity`: send the activity when it changed (or `force`),
    /// then the prompts.
    fn send_activity(&mut self, env: &mut dyn HostEnv, sink: &mut dyn FrameSink, force: bool) {
        let tabs = env.tabs();
        let selected = env.selected();
        let next = self.current_activity(&tabs, selected, env.now());
        let changed = force || next != self.activity;
        if changed {
            self.activity = next.clone();
        }
        if self.full() && self.ipc_connected && changed {
            match &next {
                Some(activity) => {
                    let tab_id = activity.tab_id;
                    self.send_json(sink, RemoteFrameType::ActivityState, tab_id, activity);
                }
                None => self.send(sink, RemoteFrameType::ActivityCleared, 0, Vec::new()),
            }
        }
        self.send_prompts_from(env, sink, &tabs, force);
    }

    fn send_prompts(&mut self, env: &mut dyn HostEnv, sink: &mut dyn FrameSink, force: bool) {
        let tabs = env.tabs();
        self.send_prompts_from(env, sink, &tabs, force);
    }

    fn send_prompts_from(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        tabs: &[TabInfo],
        force: bool,
    ) {
        let now = env.now();
        let mut next = self.current_prompts(env, tabs, now);
        self.answered_prompts.retain(|id, submission| {
            submission.still_current(now) && next.iter().any(|prompt| &prompt.id == id)
        });
        next.retain(|prompt| {
            self.answered_prompts
                .get(&prompt.id)
                .is_none_or(|submission| submission.awaiting_codex)
        });
        if !force && next == self.prompts {
            return;
        }
        self.prompts = next.clone();
        if !self.ipc_connected {
            return;
        }
        let payload = RemoteInteractivePromptListPayload { prompts: next };
        let wire = chau7_next_core::remote::push_composition::compose_prompt_list(&payload);
        self.send_json(sink, RemoteFrameType::InteractivePromptList, 0, &wire);
    }

    /// Refresh metadata even without terminal consumers so activity and
    /// approval notifications stay current. Periodic grids need a consumer.
    pub fn refresh(
        &mut self,
        env: &mut dyn HostEnv,
        sink: &mut dyn FrameSink,
        terminal_consumed: bool,
    ) {
        if !self.ipc_connected {
            return;
        }
        let previous_stream = self.stream_tab_id();
        let lease_expired = self.terminal_viewport.as_ref().is_some_and(|lease| {
            Instant::now() >= lease.expires_at
                || env.main_session_id(lease.key) != Some(lease.session)
        });
        if lease_expired {
            self.release_terminal_viewport(env);
        }
        let inventory_changed = self.send_tab_list(env, sink, false);
        let stream_changed = previous_stream != self.stream_tab_id();
        if self.full()
            && (lease_expired
                || stream_changed
                || (inventory_changed && self.terminal_viewport.is_none()))
        {
            self.pending_output = None;
            self.send_selected_snapshot(env, sink);
        } else if terminal_consumed && let Some(scope) = self.grid_capture_scope(env, 0) {
            // A resize produces no output, so the size is checked here too.
            self.sync_terminal_size(env, sink, scope.tab, false);
            if self.uses_grids()
                && let Some(key) = self.registry.key(scope.tab)
                && let Some(payload) = env.periodic_grid_snapshot(key, scope.tab)
            {
                self.send_grid(sink, scope.tab, payload);
            }
        }
        self.sync_guard_holds(env);
        self.send_activity(env, sink, false);
    }

    /// Requests waiting on the phone, oldest first.
    #[cfg(test)]
    pub fn pending_approval_ids(&self) -> Vec<String> {
        let mut contexts: Vec<&ApprovalContext> = self.approvals.values().collect();
        contexts.sort_by_key(|c| c.requested_at);
        contexts.into_iter().map(|c| c.request_id.clone()).collect()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use chrono::TimeZone;

    /// A fake app: tabs with text, input recorded.
    pub(crate) struct FakeEnv {
        pub tabs: Vec<TabInfo>,
        pub selected: Option<TabKey>,
        pub texts: HashMap<TabKey, String>,
        pub pane_texts: HashMap<(TabKey, u64), String>,
        pub typed: Vec<(TabKey, String)>,
        pub pane_typed: Vec<(TabKey, u64, String)>,
        pub async_grid: bool,
        pub terminal_size: Option<RemoteTerminalSizePayload>,
        pub viewport_changes: Vec<(u64, Option<(u16, u16)>)>,
        /// Bumped by a test to say the screen changed.
        pub grid_revision: u32,
        pub grid_requests: Vec<(TabKey, u32, bool)>,
        pub resolved: Vec<(String, bool)>,
        pub cleared: Vec<TabKey>,
        pub telemetry: Vec<RemoteClientTelemetryEvent>,
        pub now: DateTime<Utc>,
        /// The fake command guard: input containing one of these is held
        /// for a decision, or refused outright.
        pub risky: Vec<&'static str>,
        pub blocked: Vec<&'static str>,
        /// Held input by (tab, pane).
        pub holds: HashMap<(TabKey, u64), FakeHold>,
        pub hold_count: u32,
    }

    /// Input the fake guard holds, and where it is typed once approved.
    pub(crate) struct FakeHold {
        pub hold: InputHold,
        pub text: String,
        pub to_pane: bool,
        /// The terminal changed since the hold.
        pub stale: bool,
    }

    pub(crate) fn pane(pane_id: u64, session_id: u64) -> PaneInfo {
        PaneInfo {
            pane_id,
            session_id,
            ai_app: None,
            ai_provider: None,
            ai_session_id: None,
            status: CommandStatus::Idle,
            at_prompt: true,
            cwd: Some("/Users/me/Projects/Chau7".into()),
            git_branch: Some("main".into()),
            last_output_at: None,
        }
    }

    pub(crate) fn tab(key: TabKey, title: &str, panes: Vec<PaneInfo>) -> TabInfo {
        TabInfo {
            key,
            title: title.into(),
            custom_title: None,
            is_mcp_controlled: false,
            main_pane: 0,
            panes,
            last_command: None,
        }
    }

    impl FakeEnv {
        pub(crate) fn new() -> Self {
            let mut texts = HashMap::new();
            texts.insert(10, "hello from tab one\n".to_string());
            texts.insert(20, "tab two\n".to_string());
            Self {
                tabs: vec![
                    tab(10, "Shell", vec![pane(1, 100)]),
                    tab(20, "Build", vec![pane(2, 200)]),
                ],
                selected: Some(10),
                texts,
                pane_texts: HashMap::new(),
                typed: Vec::new(),
                pane_typed: Vec::new(),
                async_grid: false,
                terminal_size: None,
                viewport_changes: Vec::new(),
                grid_revision: 0,
                grid_requests: Vec::new(),
                resolved: Vec::new(),
                cleared: Vec::new(),
                telemetry: Vec::new(),
                now: Utc.timestamp_opt(1_760_000_000, 0).unwrap(),
                risky: Vec::new(),
                blocked: Vec::new(),
                holds: HashMap::new(),
                hold_count: 0,
            }
        }

        fn pane_or_main(&self, key: TabKey, pane: Option<u64>) -> Option<u64> {
            pane.or_else(|| {
                self.tabs
                    .iter()
                    .find(|tab| tab.key == key)
                    .and_then(|tab| tab.panes.get(tab.main_pane))
                    .map(|pane| pane.pane_id)
            })
        }

        /// The fake guard's admission: false when `text` is held or the
        /// pane already has a hold, like `TerminalView::send_guarded_steps`.
        fn admit(&mut self, key: TabKey, pane: u64, text: &str, to_pane: bool) -> bool {
            if self.holds.contains_key(&(key, pane)) {
                return false;
            }
            let blocked = self.blocked.iter().any(|word| text.contains(word));
            if !blocked && !self.risky.iter().any(|word| text.contains(word)) {
                return true;
            }
            self.hold_count += 1;
            self.holds.insert(
                (key, pane),
                FakeHold {
                    hold: InputHold {
                        id: format!("HOLD-{}", self.hold_count),
                        command: text.trim().to_string(),
                        note: "Matches the risky pattern `rm -rf`".into(),
                        blocked,
                    },
                    text: text.to_string(),
                    to_pane,
                    stale: false,
                },
            );
            false
        }
    }

    impl HostEnv for FakeEnv {
        fn tabs(&mut self) -> Vec<TabInfo> {
            self.tabs.clone()
        }
        fn selected(&mut self) -> Option<TabKey> {
            self.selected
        }
        fn select(&mut self, key: TabKey) -> bool {
            if self.tabs.iter().any(|t| t.key == key) {
                self.selected = Some(key);
                true
            } else {
                false
            }
        }
        fn queue_grid_snapshot(&mut self, key: TabKey, tab: u32, force: bool) -> Option<Vec<u8>> {
            if self.async_grid {
                self.grid_requests.push((key, tab, force));
                None
            } else {
                self.grid_snapshot(key)
            }
        }
        fn periodic_grid_snapshot(&mut self, key: TabKey, tab: u32) -> Option<Vec<u8>> {
            if self.async_grid {
                self.grid_requests.push((key, tab, false));
            }
            None
        }
        fn text_snapshot(&mut self, key: TabKey) -> Option<Vec<u8>> {
            self.texts.get(&key).map(|t| t.as_bytes().to_vec())
        }
        fn terminal_size(&mut self, _key: TabKey) -> Option<RemoteTerminalSizePayload> {
            self.terminal_size
        }
        fn grid_snapshot(&mut self, key: TabKey) -> Option<Vec<u8>> {
            Some(format!("GRID{key}.{}", self.grid_revision).into_bytes())
        }
        fn set_terminal_viewport(
            &mut self,
            _key: TabKey,
            session: u64,
            dimensions: Option<(u16, u16)>,
        ) -> bool {
            self.viewport_changes.push((session, dimensions));
            true
        }
        fn pane_text(&mut self, key: TabKey, pane_id: u64) -> Option<String> {
            self.pane_texts.get(&(key, pane_id)).cloned()
        }
        fn write_input(&mut self, key: TabKey, text: &str) -> bool {
            if let Some(pane) = self.pane_or_main(key, None)
                && !self.admit(key, pane, text, false)
            {
                return false;
            }
            self.typed.push((key, text.to_string()));
            true
        }
        fn write_pane_input(&mut self, key: TabKey, pane: u64, text: &str) -> bool {
            if !self
                .tabs
                .iter()
                .any(|tab| tab.key == key && tab.panes.iter().any(|value| value.pane_id == pane))
            {
                return false;
            }
            if !self.admit(key, pane, text, true) {
                return false;
            }
            self.pane_typed.push((key, pane, text.into()));
            true
        }
        fn write_codex_answer(
            &mut self,
            key: TabKey,
            pane: u64,
            _: &str,
            _: &str,
            answer: &str,
        ) -> bool {
            self.write_pane_input(key, pane, answer)
        }
        fn input_hold(&mut self, key: TabKey, pane: Option<u64>) -> Option<InputHold> {
            let pane = self.pane_or_main(key, pane)?;
            self.holds.get(&(key, pane)).map(|held| held.hold.clone())
        }
        fn resolve_input_hold(
            &mut self,
            key: TabKey,
            pane: Option<u64>,
            id: &str,
            approved: bool,
        ) -> HoldResolution {
            let Some(pane) = self.pane_or_main(key, pane) else {
                return HoldResolution::Gone;
            };
            if self
                .holds
                .get(&(key, pane))
                .map(|held| held.hold.id.as_str())
                != Some(id)
            {
                return HoldResolution::Gone;
            }
            let held = self.holds.remove(&(key, pane)).expect("checked above");
            if !approved || held.hold.blocked {
                HoldResolution::Dropped
            } else if held.stale {
                HoldResolution::Stale
            } else {
                if held.to_pane {
                    self.pane_typed.push((key, pane, held.text));
                } else {
                    self.typed.push((key, held.text));
                }
                HoldResolution::Delivered
            }
        }
        fn write_keys(&mut self, key: TabKey, pane: Option<u64>, keys: &[RemoteKey]) -> bool {
            let pane = pane.or_else(|| {
                self.tabs
                    .iter()
                    .find(|tab| tab.key == key)
                    .and_then(|tab| tab.panes.get(tab.main_pane))
                    .map(|pane| pane.pane_id)
            });
            let Some(pane) = pane else {
                return false;
            };
            let steps = chau7_next_core::remote::key_input::key_steps(keys, false);
            for step in steps {
                if !self.write_pane_input(key, pane, std::str::from_utf8(&step.bytes).unwrap()) {
                    return false;
                }
            }
            true
        }
        fn clear_persistent_style(&mut self, key: TabKey) {
            self.cleared.push(key);
        }
        fn resolve_approval(&mut self, request_id: &str, approved: bool) -> bool {
            self.resolved.push((request_id.to_string(), approved));
            true
        }
        fn store_telemetry(&mut self, event: RemoteClientTelemetryEvent) {
            self.telemetry.push(event);
        }
        fn spine_seq(&self) -> Option<u64> {
            Some(42)
        }
        fn now(&self) -> DateTime<Utc> {
            self.now
        }
    }

    fn types(frames: &[RemoteFrame]) -> Vec<RemoteFrameType> {
        frames.iter().filter_map(|f| f.frame_type()).collect()
    }

    fn frame(kind: RemoteFrameType, tab_id: u32, payload: &str) -> RemoteFrame {
        RemoteFrame::new(kind.raw_value(), tab_id, 1, payload.as_bytes().to_vec())
    }

    fn connected() -> (RemoteHost, FakeEnv, Vec<RemoteFrame>) {
        let mut host = RemoteHost::new();
        let mut env = FakeEnv::new();
        let mut out = Vec::new();
        host.on_connected(&mut env, &mut out);
        (host, env, out)
    }

    #[test]
    fn asynchronous_grids_force_resync_poll_idle_and_resolve_active_tab_zero() {
        let (mut host, mut env, _) = connected();
        env.async_grid = true;
        let mut out = Vec::new();
        host.send_snapshot(&mut env, &mut out, 0);
        assert_eq!(env.grid_requests, [(10, 1, true)]);
        assert_eq!(types(&out), [RemoteFrameType::Snapshot]);
        out.clear();
        env.grid_requests.clear();
        assert!(!host.record_output(100, b"output"));
        host.flush_output(&mut env, &mut out);
        assert_eq!(env.grid_requests, [(10, 1, false)]);
        assert_eq!(types(&out), [RemoteFrameType::Output]);
        out.clear();
        env.grid_requests.clear();
        host.refresh(&mut env, &mut out, true);
        assert_eq!(env.grid_requests, [(10, 1, false)]);
        assert!(out.is_empty());
        env.grid_requests.clear();
        host.stream_mode = RemoteClientStreamMode::ApprovalsOnly;
        host.send_snapshot(&mut env, &mut out, 1);
        host.refresh(&mut env, &mut out, true);
        assert!(env.grid_requests.is_empty());
        host.on_disconnected(&mut env);
        host.send_snapshot(&mut env, &mut out, 1);
        assert!(env.grid_requests.is_empty());
    }

    #[test]
    fn asynchronous_grid_delivery_validates_actual_selection_session_mode_and_epoch() {
        use chau7_next_core::remote::grid_delivery::GridCaptureScope;
        let (mut host, mut env, _) = connected();
        let scope = GridCaptureScope {
            epoch: 7,
            tab: 1,
            session: 100,
        };
        let mut out = Vec::new();
        let frame = |scope| super::super::snapshot::GridCaptureResult {
            scope,
            generation: 3,
            payload: Some(vec![1, 2, 3]),
        };
        assert!(host.deliver_grid_result(&mut env, &mut out, 7, frame(scope)));
        assert_eq!(out[0].tab_id, 1);
        assert_eq!(
            out[0].frame_type(),
            Some(RemoteFrameType::TerminalGridSnapshot)
        );
        out.clear();
        assert!(!host.deliver_grid_result(&mut env, &mut out, 8, frame(scope)));
        env.selected = Some(20); // Host's cached selected tab is still 1.
        assert!(!host.deliver_grid_result(&mut env, &mut out, 7, frame(scope)));
        env.selected = Some(10);
        env.tabs[0].panes[0].session_id = 999;
        assert!(!host.deliver_grid_result(&mut env, &mut out, 7, frame(scope)));
        env.tabs[0].panes[0].session_id = 100;
        host.stream_mode = RemoteClientStreamMode::ApprovalsOnly;
        assert!(!host.deliver_grid_result(&mut env, &mut out, 7, frame(scope)));
        host.stream_mode = RemoteClientStreamMode::Full;
        host.on_disconnected(&mut env);
        assert!(!host.deliver_grid_result(&mut env, &mut out, 7, frame(scope)));
        assert!(out.is_empty());
    }

    fn client_state(presentation: &str) -> RemoteFrame {
        frame(
            RemoteFrameType::ClientState,
            0,
            &format!(
                r#"{{"app_state":"foreground","stream_mode":"full","terminal_presentation":"{presentation}"}}"#
            ),
        )
    }

    fn iphone_viewport(tab: u32, cols: u16, rows: u16) -> RemoteFrame {
        frame(
            RemoteFrameType::TerminalViewport,
            tab,
            &format!(r#"{{"cols":{cols},"rows":{rows}}}"#),
        )
    }

    #[test]
    fn viewport_routes_live_output_without_switching_the_mac_tab() {
        let (mut host, mut env, mut out) = connected();
        host.handle_frame(client_state("replay"), &mut env, &mut out);
        out.clear();
        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        assert_eq!(env.viewport_changes, [(200, Some((42, 30)))]);
        assert_eq!(env.selected, Some(10));
        assert!(
            out.iter()
                .any(|f| f.frame_type() == Some(RemoteFrameType::Snapshot) && f.tab_id == 2)
        );
        assert_eq!(host.grid_capture_scope(&mut env, 1).unwrap().session, 200);

        // A Mac focus change only updates metadata while iPhone owns the stream.
        out.clear();
        env.selected = Some(20);
        host.refresh(&mut env, &mut out, false);
        assert!(types(&out).contains(&RemoteFrameType::TabList));
        assert!(!types(&out).contains(&RemoteFrameType::Snapshot));

        out.clear();
        host.record_output(100, b"Mac tab");
        host.record_output(200, b"phone tab");
        host.flush_output(&mut env, &mut out);
        assert_eq!(
            (out[0].tab_id, out[0].payload.as_slice()),
            (2, &b"phone tab"[..])
        );

        // Renewing is idempotent and a keyboard resize affects only this PTY.
        out.clear();
        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        host.handle_frame(iphone_viewport(2, 42, 22), &mut env, &mut out);
        assert_eq!(
            env.viewport_changes,
            [(200, Some((42, 30))), (200, Some((42, 22)))]
        );
        assert!(out.is_empty());

        host.handle_frame(iphone_viewport(1, 42, 22), &mut env, &mut out);
        assert_eq!(
            env.viewport_changes[2..],
            [(200, None), (100, Some((42, 22)))]
        );
        host.on_disconnected(&mut env);
        assert_eq!(env.viewport_changes.last(), Some(&(100, None)));
    }

    #[test]
    fn viewport_expires_and_restores_the_original_session_if_a_pane_changes() {
        let (mut host, mut env, mut out) = connected();
        host.handle_frame(client_state("replay"), &mut env, &mut out);
        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        host.terminal_viewport.as_mut().unwrap().expires_at = Instant::now();
        host.refresh(&mut env, &mut out, false);
        assert_eq!(env.viewport_changes, [(200, Some((42, 30))), (200, None)]);
        assert_eq!(host.stream_tab_id(), Some(1));

        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        env.tabs[1].panes[0].session_id = 201;
        host.refresh(&mut env, &mut out, false);
        assert_eq!(env.viewport_changes.last(), Some(&(200, None)));
        assert_eq!(host.stream_tab_id(), Some(1));
    }

    #[test]
    fn sharing_and_backgrounding_release_the_viewport_and_refuse_new_sizes() {
        let (mut host, mut env, mut out) = connected();
        host.handle_frame(client_state("replay"), &mut env, &mut out);
        host.handle_frame(iphone_viewport(2, 1, 30), &mut env, &mut out);
        assert!(env.viewport_changes.is_empty());
        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        host.set_viewer_state(true, true, &mut env, &mut out);
        assert_eq!(env.viewport_changes, [(200, Some((42, 30))), (200, None)]);
        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        assert_eq!(host.stream_tab_id(), Some(1));
        out.clear();
        host.handle_frame(
            frame(RemoteFrameType::CheckpointRequest, 2, ""),
            &mut env,
            &mut out,
        );
        assert!(out.is_empty());

        host.set_viewer_state(false, false, &mut env, &mut out);
        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        host.handle_frame(
            frame(
                RemoteFrameType::ClientState,
                0,
                r#"{"app_state":"background","stream_mode":"approvals_only"}"#,
            ),
            &mut env,
            &mut out,
        );
        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        assert_eq!(
            env.viewport_changes[2..],
            [(200, Some((42, 30))), (200, None)]
        );
        assert_eq!(host.stream_tab_id(), Some(1));
    }

    #[test]
    fn a_replay_client_gets_output_without_grids_until_a_full_screen_program_runs() {
        let (mut host, mut env, _) = connected();
        env.terminal_size = Some(RemoteTerminalSizePayload {
            cols: 120,
            rows: 40,
            alternate_screen_active: Some(false),
        });
        let mut out = Vec::new();
        host.handle_frame(client_state("replay"), &mut env, &mut out);
        // The checkpoint carries text and size; the phone replays the text.
        assert!(types(&out).contains(&RemoteFrameType::Snapshot));
        assert!(types(&out).contains(&RemoteFrameType::TerminalSize));
        assert!(!types(&out).contains(&RemoteFrameType::TerminalGridSnapshot));

        out.clear();
        host.record_output(100, b"ls\r\n");
        host.flush_output(&mut env, &mut out);
        host.refresh(&mut env, &mut out, true);
        assert_eq!(types(&out), [RemoteFrameType::Output]);

        // vim takes the alternate screen: size first, then a grid at once.
        out.clear();
        env.terminal_size.as_mut().unwrap().alternate_screen_active = Some(true);
        host.record_output(100, b"\x1b[?1049h");
        host.flush_output(&mut env, &mut out);
        assert_eq!(
            types(&out),
            [
                RemoteFrameType::Output,
                RemoteFrameType::TerminalSize,
                RemoteFrameType::TerminalGridSnapshot,
            ]
        );
        let size: RemoteTerminalSizePayload = serde_json::from_slice(&out[1].payload).unwrap();
        assert_eq!((size.cols, size.rows), (120, 40));
        assert_eq!(out[1].tab_id, 1);
    }

    #[test]
    fn a_text_client_never_gets_grids_and_an_older_client_still_does() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.record_output(100, b"legacy");
        host.flush_output(&mut env, &mut out);
        // The grid is unchanged since the connect checkpoint, so only output.
        assert_eq!(types(&out), [RemoteFrameType::Output]);

        out.clear();
        host.handle_frame(client_state("text"), &mut env, &mut out);
        host.record_output(100, b"text");
        host.flush_output(&mut env, &mut out);
        assert!(!types(&out).contains(&RemoteFrameType::TerminalGridSnapshot));
    }

    #[test]
    fn an_identical_grid_is_sent_once_and_again_with_a_checkpoint() {
        use chau7_next_core::remote::grid_delivery::GridCaptureScope;
        let (mut host, mut env, _) = connected();
        let scope = GridCaptureScope {
            epoch: 1,
            tab: 1,
            session: 100,
        };
        let result = |bytes: &[u8]| super::super::snapshot::GridCaptureResult {
            scope,
            generation: 1,
            payload: Some(bytes.to_vec()),
        };
        let mut out = Vec::new();
        assert!(host.deliver_grid_result(&mut env, &mut out, 1, result(b"idle")));
        // An idle terminal keeps producing the same grid; the phone has it.
        assert!(!host.deliver_grid_result(&mut env, &mut out, 1, result(b"idle")));
        assert!(host.deliver_grid_result(&mut env, &mut out, 1, result(b"changed")));
        assert_eq!(out.len(), 2);

        // A tab switch or reconnect checkpoint resends whatever is current.
        env.async_grid = true;
        host.send_snapshot(&mut env, &mut out, 1);
        assert!(host.deliver_grid_result(&mut env, &mut out, 1, result(b"changed")));
    }

    #[test]
    fn a_repeated_client_state_does_not_resend_the_terminal() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.handle_frame(client_state("replay"), &mut env, &mut out);
        assert!(types(&out).contains(&RemoteFrameType::Snapshot));
        out.clear();
        host.handle_frame(client_state("replay"), &mut env, &mut out);
        assert!(out.is_empty());
        // Coming back from the background does resend it.
        host.handle_frame(
            frame(
                RemoteFrameType::ClientState,
                0,
                r#"{"app_state":"background","stream_mode":"approvals_only"}"#,
            ),
            &mut env,
            &mut out,
        );
        out.clear();
        host.handle_frame(client_state("replay"), &mut env, &mut out);
        assert!(types(&out).contains(&RemoteFrameType::Snapshot));
    }

    #[test]
    fn a_checkpoint_request_resends_the_tab_and_an_unknown_presentation_is_legacy() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.handle_frame(client_state("holographic"), &mut env, &mut out);
        assert!(types(&out).contains(&RemoteFrameType::TerminalGridSnapshot));
        out.clear();
        host.handle_frame(
            frame(RemoteFrameType::CheckpointRequest, 1, ""),
            &mut env,
            &mut out,
        );
        assert_eq!(
            types(&out),
            [
                RemoteFrameType::Snapshot,
                RemoteFrameType::TerminalGridSnapshot
            ]
        );
    }

    #[test]
    fn viewport_renewal_is_silent_and_explicit_resume_does_not_duplicate_a_pending_batch() {
        let (mut host, mut env, mut out) = connected();
        host.handle_frame(
            frame(
                RemoteFrameType::SessionReady,
                0,
                r#"{"terminal_resume":true}"#,
            ),
            &mut env,
            &mut out,
        );
        host.handle_frame(client_state("replay"), &mut env, &mut out);
        out.clear();
        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        let snap = out
            .iter()
            .find(|f| f.frame_type() == Some(RemoteFrameType::Snapshot))
            .unwrap();
        let stream = uuid::Uuid::from_slice(&snap.payload[1..17]).unwrap();
        out.clear();
        host.record_output(200, b"pending");
        host.handle_frame(iphone_viewport(2, 42, 30), &mut env, &mut out);
        assert!(out.is_empty());
        let request = serde_json::json!({"cols":42, "rows":30, "subscribe":true,
            "resume":{"stream":stream,"offset":0}});
        host.handle_frame(
            frame(RemoteFrameType::TerminalViewport, 2, &request.to_string()),
            &mut env,
            &mut out,
        );
        assert_eq!(&out[0].payload[25..], b"pending");
        assert!(!host.has_pending_output());
        assert_eq!(env.selected, Some(10));
        env.tabs.pop();
        host.send_tab_list(&mut env, &mut out, false);
        assert!(host.replay.append(200, b"closed").is_none());
    }

    #[test]
    fn negotiated_resume_skips_initial_screen_and_returns_only_missed_bytes() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        let ready = || {
            frame(
                RemoteFrameType::SessionReady,
                0,
                r#"{"terminal_resume":true}"#,
            )
        };
        host.handle_frame(ready(), &mut env, &mut out);
        assert!(!types(&out).contains(&RemoteFrameType::Snapshot));
        host.handle_frame(
            frame(RemoteFrameType::TabSwitch, 0, r#"{"tab_id":1}"#),
            &mut env,
            &mut out,
        );
        let snap = out
            .iter()
            .find(|f| f.frame_type() == Some(RemoteFrameType::Snapshot))
            .unwrap();
        assert_eq!(snap.flags, 4);
        assert_eq!(snap.payload[0], 0);
        let stream = uuid::Uuid::from_slice(&snap.payload[1..17]).unwrap();
        host.record_output(100, b"seen");
        out.clear();
        host.flush_output(&mut env, &mut out);
        assert_eq!(&out[0].payload[25..], b"seen");
        host.on_disconnected(&mut env);
        host.remember_output(100, b"missed");
        host.handle_frame(ready(), &mut env, &mut out);
        let request = serde_json::json!({"tab_id":1,"resume":{"stream":stream,"offset":4}});
        out.clear();
        host.handle_frame(
            frame(RemoteFrameType::TabSwitch, 0, &request.to_string()),
            &mut env,
            &mut out,
        );
        assert_eq!(out[0].payload[0], 1);
        assert_eq!(&out[0].payload[25..], b"missed");
        env.tabs[0].panes[0].session_id = 999;
        out.clear();
        host.handle_frame(
            frame(RemoteFrameType::TabSwitch, 0, &request.to_string()),
            &mut env,
            &mut out,
        );
        assert_eq!(out[0].payload[0], 0);
    }

    #[test]
    fn initial_state_sends_tabs_snapshots_activity_and_prompts() {
        let (_, _, out) = connected();
        assert_eq!(
            types(&out),
            [
                RemoteFrameType::TabList,
                RemoteFrameType::Snapshot,
                RemoteFrameType::TerminalGridSnapshot,
                RemoteFrameType::ActivityCleared,
                RemoteFrameType::InteractivePromptList,
            ]
        );
        let list: RemoteTabListPayload = serde_json::from_slice(&out[0].payload).unwrap();
        assert_eq!(list.tabs.len(), 2);
        assert_eq!(list.tabs[0].tab_id, 1);
        assert!(list.tabs[0].is_active);
        assert_eq!(list.tabs[0].project_name.as_deref(), Some("Chau7"));
        assert_eq!(out[1].tab_id, 1);
        assert_eq!(out[1].payload, b"hello from tab one\n");
        // Sequence numbers start at 1 and grow.
        assert_eq!(
            out.iter().map(|f| f.seq).collect::<Vec<_>>(),
            [1, 2, 3, 4, 5]
        );
        assert!(out.iter().all(|f| f.flags == 0));
    }

    #[test]
    fn tab_switch_selects_and_snapshots_or_errors() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.handle_frame(
            frame(RemoteFrameType::TabSwitch, 0, r#"{"tab_id":2}"#),
            &mut env,
            &mut out,
        );
        assert_eq!(env.selected, Some(20));
        assert_eq!(
            types(&out),
            [
                RemoteFrameType::Snapshot,
                RemoteFrameType::TerminalGridSnapshot
            ]
        );
        assert_eq!(out[0].payload, b"tab two\n");

        out.clear();
        host.handle_frame(
            frame(RemoteFrameType::TabSwitch, 0, r#"{"tab_id":99}"#),
            &mut env,
            &mut out,
        );
        let error: RemoteErrorPayload = serde_json::from_slice(&out[0].payload).unwrap();
        assert_eq!(error.code, "tab_unavailable");
        assert_eq!(out[0].tab_id, 99);
    }

    #[test]
    fn input_goes_to_the_tab_and_bad_input_errors() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.handle_frame(frame(RemoteFrameType::Input, 0, "ls\n"), &mut env, &mut out);
        host.handle_frame(
            frame(RemoteFrameType::Input, 2, "make\n"),
            &mut env,
            &mut out,
        );
        assert_eq!(
            env.typed,
            [(10, "ls\n".to_string()), (20, "make\n".to_string())]
        );
        assert!(out.is_empty());

        let bad = RemoteFrame::new(RemoteFrameType::Input.raw_value(), 0, 1, vec![0xff, 0xfe]);
        host.handle_frame(bad, &mut env, &mut out);
        host.handle_frame(frame(RemoteFrameType::Input, 7, "x"), &mut env, &mut out);
        let codes: Vec<String> = out
            .iter()
            .map(|f| {
                serde_json::from_slice::<RemoteErrorPayload>(&f.payload)
                    .unwrap()
                    .code
            })
            .collect();
        assert_eq!(codes, ["invalid_input_encoding", "tab_unavailable"]);
    }

    #[test]
    fn protected_input_waits_for_approval() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.handle_frame(
            frame(RemoteFrameType::Input, 0, "killall chau7\n"),
            &mut env,
            &mut out,
        );
        assert!(env.typed.is_empty());
        let request: ApprovalRequestPayload = serde_json::from_slice(&out[0].payload).unwrap();
        assert_eq!(out[0].frame_type(), Some(RemoteFrameType::ApprovalRequest));
        assert_eq!(request.command, "killall chau7");
        assert_eq!(request.flagged_command, "Terminate Chau7 on Mac");
        assert_eq!(request.tab_title.as_deref(), Some("Shell"));
        assert_eq!(request.context_note, None);
        // The approval becomes the activity.
        let activity = host.activity.clone().unwrap();
        assert_eq!(activity.activity_id, "tab-1-approval");
        assert_eq!(activity.headline, "Approval required");

        out.clear();
        let response = format!(
            r#"{{"request_id":"{}","approved":true}}"#,
            request.request_id
        );
        host.handle_frame(
            frame(RemoteFrameType::ApprovalResponse, 0, &response),
            &mut env,
            &mut out,
        );
        assert_eq!(env.typed, [(10, "killall chau7\n".to_string())]);
        assert!(host.pending_approval_ids().is_empty());
        assert!(env.resolved.is_empty());
    }

    fn error_codes(frames: &[RemoteFrame]) -> Vec<String> {
        frames
            .iter()
            .filter(|f| f.frame_type() == Some(RemoteFrameType::Error))
            .map(|f| {
                serde_json::from_slice::<RemoteErrorPayload>(&f.payload)
                    .unwrap()
                    .code
            })
            .collect()
    }

    fn approval_requests(frames: &[RemoteFrame]) -> Vec<ApprovalRequestPayload> {
        frames
            .iter()
            .filter(|f| f.frame_type() == Some(RemoteFrameType::ApprovalRequest))
            .map(|f| serde_json::from_slice(&f.payload).unwrap())
            .collect()
    }

    fn answer(
        host: &mut RemoteHost,
        env: &mut FakeEnv,
        id: &str,
        approved: bool,
    ) -> Vec<RemoteFrame> {
        let mut out = Vec::new();
        host.handle_frame(
            frame(
                RemoteFrameType::ApprovalResponse,
                0,
                &format!(r#"{{"request_id":"{id}","approved":{approved}}}"#),
            ),
            env,
            &mut out,
        );
        out
    }

    #[test]
    fn approval_receipt_replays_the_first_result_without_resolving_twice() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.send_approval_request(
            &ApprovalRequestPayload::new("receipt", "git status", "git status", iso8601(env.now)),
            None,
            &mut env,
            &mut out,
        );
        let request: serde_json::Value = serde_json::from_slice(&out[0].payload).unwrap();
        assert_eq!(request["response_confirmation"], true);

        for approved in [true, false] {
            out.clear();
            host.handle_frame(
                frame(
                    RemoteFrameType::ApprovalResponse,
                    0,
                    &serde_json::json!({
                        "request_id": "receipt",
                        "approved": approved,
                        "expects_result": true,
                    })
                    .to_string(),
                ),
                &mut env,
                &mut out,
            );
            let receipt = out
                .iter()
                .find(|f| f.frame_type() == Some(RemoteFrameType::ApprovalResult))
                .unwrap();
            let receipt: ApprovalResultPayload = serde_json::from_slice(&receipt.payload).unwrap();
            assert_eq!(receipt.request_id, "receipt");
            assert!(receipt.accepted && receipt.approved);
        }
        assert_eq!(env.resolved, vec![("receipt".into(), true)]);
    }

    /// Phone input the Mac's command guard holds is not refused: the phone
    /// gets an approval for it, and approving types it.
    #[test]
    fn guarded_phone_input_becomes_an_approval_and_is_typed_when_approved() {
        let (mut host, mut env, _) = connected();
        env.risky = vec!["rm -rf"];
        let mut out = Vec::new();
        host.handle_frame(
            frame(RemoteFrameType::Input, 0, "rm -rf build\n"),
            &mut env,
            &mut out,
        );
        assert!(env.typed.is_empty(), "held, not typed");
        assert!(error_codes(&out).is_empty(), "the phone is not turned away");
        let requests = approval_requests(&out);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].request_id, "HOLD-1");
        assert_eq!(requests[0].command, "rm -rf build");
        assert_eq!(requests[0].flagged_command, "rm -rf build");
        assert_eq!(requests[0].tab_title.as_deref(), Some("Shell"));
        assert_eq!(
            requests[0].context_note.as_deref(),
            Some("Held by the Mac's command guard. Matches the risky pattern `rm -rf`")
        );
        assert_eq!(host.pending_approval_ids(), ["HOLD-1"]);
        assert_eq!(
            host.activity.as_ref().map(|a| a.activity_id.as_str()),
            Some("tab-1-approval")
        );

        let out = answer(&mut host, &mut env, "HOLD-1", true);
        assert_eq!(env.typed, [(10, "rm -rf build\n".to_string())]);
        assert!(error_codes(&out).is_empty());
        assert!(host.pending_approval_ids().is_empty());
        assert!(env.holds.is_empty());
        assert!(env.resolved.is_empty(), "not an MCP approval");
        // A second answer to the same request types nothing more.
        answer(&mut host, &mut env, "HOLD-1", true);
        assert_eq!(env.typed.len(), 1);
    }

    #[test]
    fn denied_guarded_input_is_dropped_and_the_tab_takes_input_again() {
        let (mut host, mut env, _) = connected();
        env.risky = vec!["rm -rf"];
        let mut out = Vec::new();
        host.handle_frame(
            frame(RemoteFrameType::Input, 1, "rm -rf build\n"),
            &mut env,
            &mut out,
        );
        // More input while the approval waits is refused, and the approval is
        // sent again so the phone can always answer it.
        out.clear();
        host.handle_frame(frame(RemoteFrameType::Input, 1, "ls\n"), &mut env, &mut out);
        assert!(env.typed.is_empty());
        assert_eq!(error_codes(&out), ["input_held"]);
        assert_eq!(approval_requests(&out).len(), 1);
        assert_eq!(host.pending_approval_ids(), ["HOLD-1"]);

        let out = answer(&mut host, &mut env, "HOLD-1", false);
        assert!(env.typed.is_empty(), "denied input is dropped");
        assert!(error_codes(&out).is_empty());
        assert!(host.pending_approval_ids().is_empty() && env.holds.is_empty());

        let mut out = Vec::new();
        host.handle_frame(frame(RemoteFrameType::Input, 1, "ls\n"), &mut env, &mut out);
        assert_eq!(env.typed, [(10, "ls\n".to_string())]);
        assert!(out.is_empty());
    }

    #[test]
    fn a_blocked_command_is_refused_with_its_reason_and_never_strands_the_tab() {
        let (mut host, mut env, _) = connected();
        env.blocked = vec!["mkfs"];
        let mut out = Vec::new();
        host.handle_frame(
            frame(RemoteFrameType::Input, 0, "mkfs /dev/disk0\n"),
            &mut env,
            &mut out,
        );
        assert!(env.typed.is_empty());
        assert_eq!(error_codes(&out), ["command_blocked"]);
        assert!(approval_requests(&out).is_empty(), "no approval can run it");
        assert!(host.pending_approval_ids().is_empty());
        assert!(env.holds.is_empty(), "the Mac's notice is dismissed");

        // A notice left by the Mac's own keyboard does not eat phone input.
        env.admit(10, 1, "mkfs /dev/disk1", false);
        assert_eq!(env.holds.len(), 1);
        out.clear();
        host.handle_frame(frame(RemoteFrameType::Input, 0, "ls\n"), &mut env, &mut out);
        assert_eq!(env.typed, [(10, "ls\n".to_string())]);
        assert!(out.is_empty() && env.holds.is_empty());
    }

    #[test]
    fn a_hold_typed_at_the_mac_is_offered_to_the_phone_and_withdrawn_when_answered_there() {
        let (mut host, mut env, _) = connected();
        env.risky = vec!["rm -rf"];
        // Typed on the Mac's keyboard; the confirmation waits in the tab.
        env.admit(10, 1, "rm -rf target", false);
        let mut out = Vec::new();
        host.handle_frame(frame(RemoteFrameType::Input, 0, "ls\n"), &mut env, &mut out);
        assert!(env.typed.is_empty());
        assert_eq!(error_codes(&out), ["input_held"]);
        assert_eq!(approval_requests(&out)[0].command, "rm -rf target");
        assert_eq!(host.pending_approval_ids(), ["HOLD-1"]);

        // Answered on the Mac: the phone's approval goes away.
        env.holds.clear();
        out.clear();
        host.refresh(&mut env, &mut out, false);
        assert!(host.pending_approval_ids().is_empty());
        assert!(host.activity.is_none());
        // A late answer from the phone types nothing and says why.
        let out = answer(&mut host, &mut env, "HOLD-1", true);
        assert!(env.typed.is_empty() && env.resolved == [("HOLD-1".to_string(), true)]);
        assert!(error_codes(&out).is_empty());
    }

    #[test]
    fn an_approval_for_a_terminal_that_changed_types_nothing_and_tells_the_phone() {
        let (mut host, mut env, _) = connected();
        env.risky = vec!["rm -rf"];
        let mut out = Vec::new();
        host.handle_frame(
            frame(RemoteFrameType::Input, 0, "rm -rf build\n"),
            &mut env,
            &mut out,
        );
        env.holds.get_mut(&(10, 1)).unwrap().stale = true;
        let out = answer(&mut host, &mut env, "HOLD-1", true);
        assert!(env.typed.is_empty());
        assert_eq!(error_codes(&out), ["approval_stale"]);
        assert!(host.pending_approval_ids().is_empty() && env.holds.is_empty());
    }

    #[test]
    fn guarded_keys_and_pane_input_are_held_for_approval_in_their_pane() {
        let (mut host, mut env, _) = connected();
        env.tabs[0].panes.push(pane(3, 300));
        env.risky = vec!["\r"];
        let mut out = Vec::new();
        // Enter on a risky line typed earlier: the key is what is held.
        host.handle_frame(
            frame(
                RemoteFrameType::KeyInput,
                1,
                r#"{"keys":[{"key":"enter"}]}"#,
            ),
            &mut env,
            &mut out,
        );
        assert!(env.pane_typed.is_empty());
        assert!(error_codes(&out).is_empty());
        assert_eq!(approval_requests(&out).len(), 1);
        let out = answer(&mut host, &mut env, "HOLD-1", true);
        assert_eq!(env.pane_typed, [(10, 1, "\r".to_string())]);
        assert!(error_codes(&out).is_empty());

        env.risky = vec!["rm -rf"];
        let payload = format!(
            r#"{{"pane_id":"{}","text":"rm -rf other\n"}}"#,
            pane_uuid(3)
        );
        let mut out = Vec::new();
        host.handle_frame(
            frame(RemoteFrameType::PaneInput, 1, &payload),
            &mut env,
            &mut out,
        );
        assert_eq!(env.pane_typed.len(), 1, "held");
        assert_eq!(approval_requests(&out)[0].request_id, "HOLD-2");
        assert!(env.holds.contains_key(&(10, 3)));
        // The other pane of the tab is not held.
        host.handle_frame(frame(RemoteFrameType::Input, 1, "ls\n"), &mut env, &mut out);
        assert_eq!(env.typed, [(10, "ls\n".to_string())]);
        answer(&mut host, &mut env, "HOLD-2", true);
        assert_eq!(env.pane_typed[1], (10, 3, "rm -rf other\n".to_string()));
    }

    #[test]
    fn protected_inputs_expire_and_are_capped() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        let mut requested = Vec::new();
        for _ in 0..25 {
            let start = out.len();
            host.handle_frame(
                frame(RemoteFrameType::Input, 0, "pkill chau7"),
                &mut env,
                &mut out,
            );
            let approval = out[start..]
                .iter()
                .find(|frame| frame.frame_type() == Some(RemoteFrameType::ApprovalRequest))
                .expect("protected input should request approval");
            let request: ApprovalRequestPayload =
                serde_json::from_slice(&approval.payload).unwrap();
            requested.push(request.request_id);
            env.now += chrono::Duration::seconds(1);
        }
        assert_eq!(host.pending_protected.len(), 20);
        assert_eq!(host.approvals.len(), 20);
        let protected_ids: std::collections::HashSet<_> =
            host.pending_protected.keys().cloned().collect();
        let approval_ids: std::collections::HashSet<_> = host.approvals.keys().cloned().collect();
        let expected_ids: std::collections::HashSet<_> = requested.into_iter().skip(5).collect();
        assert_eq!(protected_ids, expected_ids);
        assert_eq!(approval_ids, expected_ids);

        // A reconnect must not resurrect cards whose input was evicted.
        host.on_disconnected(&mut env);
        out.clear();
        host.on_connected(&mut env, &mut out);
        let replayed_ids: std::collections::HashSet<_> = out
            .iter()
            .filter(|frame| frame.frame_type() == Some(RemoteFrameType::ApprovalRequest))
            .map(|frame| {
                serde_json::from_slice::<ApprovalRequestPayload>(&frame.payload)
                    .unwrap()
                    .request_id
            })
            .collect();
        assert_eq!(replayed_ids, expected_ids);

        env.now += chrono::Duration::seconds(121);
        let response = r#"{"request_id":"other","approved":true}"#;
        host.handle_frame(
            frame(RemoteFrameType::ApprovalResponse, 0, response),
            &mut env,
            &mut out,
        );
        assert!(host.pending_protected.is_empty());
        assert!(env.typed.is_empty());
        // Not a protected input: handed to the MCP resolver.
        assert_eq!(env.resolved, [("other".to_string(), true)]);
    }

    #[test]
    fn mcp_approvals_are_registered_resent_and_cleared() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        let mut request =
            ApprovalRequestPayload::new("REQ-1", "rm -rf build", "rm -rf", iso8601(env.now));
        request.context_note = Some("Permissions source: global settings".into());
        host.send_approval_request(&request, None, &mut env, &mut out);
        assert_eq!(out[0].frame_type(), Some(RemoteFrameType::ApprovalRequest));
        assert_eq!(host.pending_approval_ids(), ["REQ-1"]);
        let initial: serde_json::Value = serde_json::from_slice(&out[0].payload).unwrap();
        assert_eq!(initial["command"], "rm -rf build");
        assert_eq!(initial["push_body"], "rm -rf");
        assert_eq!(initial["severity"], "destructive");
        assert_eq!(initial["spine_seq"], 42);

        // Reconnect: pending approvals are sent first.
        host.on_disconnected(&mut env);
        out.clear();
        host.on_connected(&mut env, &mut out);
        assert_eq!(out[0].frame_type(), Some(RemoteFrameType::ApprovalRequest));
        let resent: ApprovalRequestPayload = serde_json::from_slice(&out[0].payload).unwrap();
        assert_eq!(resent.tab_title.as_deref(), Some("Shell"));
        let wire: serde_json::Value = serde_json::from_slice(&out[0].payload).unwrap();
        assert_eq!(wire["push_title"], "Protected action needs approval");
        assert_eq!(wire["push_body"], "rm -rf");
        assert_eq!(wire["severity"], "destructive");
        assert_eq!(wire["spine_seq"], 42);
        assert!(wire["push_subtitle"].as_str().unwrap().contains("Shell"));
        assert_eq!(
            resent.context_note.as_deref(),
            Some("Permissions source: global settings")
        );

        out.clear();
        host.handle_frame(
            frame(
                RemoteFrameType::ApprovalResponse,
                0,
                r#"{"request_id":"REQ-1","approved":false}"#,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(env.resolved, [("REQ-1".to_string(), false)]);
        assert_eq!(env.cleared, [10]);
        assert!(types(&out).contains(&RemoteFrameType::ActivityCleared));

        // Not registered while the agent is away.
        host.on_disconnected(&mut env);
        host.send_approval_request(&request, None, &mut env, &mut out);
        assert!(host.pending_approval_ids().is_empty());
    }

    #[test]
    fn mcp_approval_context_uses_its_target_tab_and_skips_a_closed_target() {
        let (mut host, mut env, _) = connected();
        env.tabs[1].title = "Build tab".into();
        env.tabs[1].panes[0].cwd = Some("/work/build".into());
        env.tabs[1].panes[0].git_branch = Some("feature/build".into());
        let mut out = Vec::new();
        let request =
            ApprovalRequestPayload::new("REQ-TARGET", "rm -rf build", "rm", iso8601(env.now));

        // Tab 10 is selected, while the MCP command targets tab 20.
        host.send_approval_request(&request, Some(20), &mut env, &mut out);
        assert_eq!(host.pending_approval_ids(), ["REQ-TARGET"]);
        let initial: ApprovalRequestPayload = out
            .iter()
            .find(|frame| frame.frame_type() == Some(RemoteFrameType::ApprovalRequest))
            .map(|frame| serde_json::from_slice(&frame.payload).unwrap())
            .unwrap();
        assert_eq!(initial.tab_title.as_deref(), Some("Build tab"));
        assert_eq!(initial.current_directory.as_deref(), Some("/work/build"));
        assert_eq!(initial.branch_name.as_deref(), Some("feature/build"));

        host.on_disconnected(&mut env);
        out.clear();
        host.on_connected(&mut env, &mut out);
        let resent: ApprovalRequestPayload = out
            .iter()
            .find(|frame| frame.frame_type() == Some(RemoteFrameType::ApprovalRequest))
            .map(|frame| serde_json::from_slice(&frame.payload).unwrap())
            .unwrap();
        assert_eq!(resent.tab_title.as_deref(), Some("Build tab"));
        assert_eq!(resent.current_directory.as_deref(), Some("/work/build"));
        assert_eq!(resent.branch_name.as_deref(), Some("feature/build"));

        let (mut closed_host, mut closed_env, _) = connected();
        closed_env.tabs.retain(|tab| tab.key != 20);
        out.clear();
        let closed_request = ApprovalRequestPayload::new(
            "REQ-CLOSED",
            "rm -rf build",
            "rm",
            iso8601(closed_env.now),
        );
        closed_host.send_approval_request(&closed_request, Some(20), &mut closed_env, &mut out);
        assert!(
            out.iter()
                .all(|frame| frame.frame_type() != Some(RemoteFrameType::ApprovalRequest))
        );
        assert!(closed_host.pending_approval_ids().is_empty());
    }

    #[test]
    fn approvals_only_mode_stops_live_frames() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.handle_frame(
            frame(
                RemoteFrameType::ClientState,
                0,
                r#"{"app_state":"background","stream_mode":"approvals_only","notifications_authorized":false}"#,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(types(&out), [RemoteFrameType::InteractivePromptList]);
        out.clear();
        assert!(!host.record_output(100, b"data"));
        env.tabs[0].title = "Renamed".into();
        host.refresh(&mut env, &mut out, true);
        assert!(out.is_empty());
        host.handle_frame(
            frame(
                RemoteFrameType::ClientState,
                0,
                r#"{"app_state":"foreground","stream_mode":"full","notifications_authorized":true}"#,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(types(&out)[0], RemoteFrameType::TabList);
    }

    #[test]
    fn output_timing_is_negotiated_per_phone_and_never_sent_to_viewers() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.handle_frame(
            frame(
                RemoteFrameType::ClientState,
                0,
                r#"{"app_state":"foreground","stream_mode":"full","supports_output_timing":true}"#,
            ),
            &mut env,
            &mut out,
        );
        out.clear();
        host.record_output(100, b"one ");
        let first = host.pending_output.as_ref().unwrap().captured_us.unwrap();
        host.record_output(100, b"two");
        let raw = host.flush_output(&mut env, &mut out).unwrap();
        assert_eq!(raw, b"one two");
        assert_eq!(out[0].flags, RemoteFrame::FLAG_OUTPUT_TIMING);
        assert_eq!(&out[0].payload[8..16], &first.to_le_bytes());
        assert_eq!(&out[0].payload[24..], raw.as_slice());

        host.record_output(100, b"old");
        host.handle_frame(
            frame(RemoteFrameType::SessionReady, 0, "{}"),
            &mut env,
            &mut out,
        );
        assert!(!host.has_pending_output());
        out.clear();
        host.record_output(100, b"legacy");
        host.flush_output(&mut env, &mut out).unwrap();
        assert_eq!(out[0].flags, 0);
        assert_eq!(out[0].payload, b"legacy");
    }

    #[test]
    fn output_of_the_selected_tab_is_batched_then_flushed_with_a_grid() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        assert!(!host.record_output(200, b"other tab"));
        assert!(!host.has_pending_output());
        assert!(!host.record_output(100, b"one "));
        assert!(!host.record_output(100, b"two"));
        assert!(host.record_output(100, &vec![b'x'; 40_000]));
        env.grid_revision += 1; // The output changed the screen.
        let sent = host.flush_output(&mut env, &mut out).unwrap();
        assert!(sent.starts_with(b"one two"));
        assert_eq!(
            types(&out),
            [
                RemoteFrameType::Output,
                RemoteFrameType::TerminalGridSnapshot
            ]
        );
        assert_eq!(out[0].tab_id, 1);
        assert!(host.flush_output(&mut env, &mut out).is_none());
    }

    #[test]
    fn refresh_resends_tabs_on_change_and_snapshot_on_selection() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.refresh(&mut env, &mut out, true);
        assert!(out.is_empty());
        env.selected = Some(20);
        host.refresh(&mut env, &mut out, true);
        assert_eq!(
            types(&out),
            [
                RemoteFrameType::TabList,
                RemoteFrameType::Snapshot,
                RemoteFrameType::TerminalGridSnapshot
            ]
        );
        assert_eq!(out[1].tab_id, 2);
    }

    #[test]
    fn idle_refresh_keeps_metadata_without_polling_the_terminal() {
        let (mut host, mut env, _) = connected();
        env.async_grid = true;
        let mut out = Vec::new();
        assert!(
            !host.live_terminal(),
            "a helper socket is not a ready phone"
        );
        host.refresh(&mut env, &mut out, false);
        assert!(env.grid_requests.is_empty());
        env.tabs[1].panes[0].ai_app = Some("Claude".into());
        env.tabs[1].panes[0].status = CommandStatus::WaitingForInput;
        host.refresh(&mut env, &mut out, false);
        assert!(types(&out).contains(&RemoteFrameType::ActivityState));
        env.grid_requests.clear();
        host.session_status = Some("ready".into());
        assert!(host.live_terminal());
        host.refresh(&mut env, &mut out, true);
        assert_eq!(env.grid_requests, [(10, 1, false)]);
        host.on_disconnected(&mut env);
        assert!(!host.live_terminal());
    }

    #[test]
    fn activity_follows_ai_panes() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        env.tabs[1].panes[0].ai_app = Some("Claude".into());
        env.tabs[1].panes[0].status = CommandStatus::WaitingForInput;
        host.refresh(&mut env, &mut out, true);
        let activity: RemoteActivityState = serde_json::from_slice(&out[0].payload).unwrap();
        assert_eq!(out[0].frame_type(), Some(RemoteFrameType::ActivityState));
        assert_eq!(out[0].tab_id, 2);
        assert_eq!(activity.headline, "Claude needs input");
        assert_eq!(activity.detail.as_deref(), Some("Waiting at prompt"));
        assert_eq!(activity.activity_id, format!("tab-2-pane-{}", pane_uuid(2)));

        // A failed command within 20 s.
        out.clear();
        env.tabs[1].panes[0].status = CommandStatus::Idle;
        env.tabs[1].panes[0].ai_app = None;
        env.tabs[1].panes[0].ai_provider = Some("codex".into());
        env.tabs[1].last_command = Some(LastCommandInfo {
            command: "cargo test".into(),
            start_time: env.now - chrono::Duration::seconds(30),
            end_time: Some(env.now - chrono::Duration::seconds(5)),
            exit_code: Some(101),
        });
        host.refresh(&mut env, &mut out, true);
        let activity: RemoteActivityState = serde_json::from_slice(&out[0].payload).unwrap();
        assert_eq!(activity.status, RemoteActivityStatus::Failed);
        assert_eq!(activity.tool_name, "Codex");
        assert_eq!(activity.detail.as_deref(), Some("Exit 101: cargo test"));

        out.clear();
        env.now += chrono::Duration::seconds(30);
        host.refresh(&mut env, &mut out, true);
        assert_eq!(types(&out), [RemoteFrameType::ActivityCleared]);
    }

    #[test]
    fn interactive_prompts_are_detected_for_waiting_panes() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        env.tabs[0].panes[0].ai_app = Some("Claude".into());
        env.tabs[0].panes[0].status = CommandStatus::WaitingForInput;
        env.pane_texts.insert(
            (10, 1),
            "Do you want to proceed?\n❯ 1. Yes\n  2. No, and tell Claude what to do differently\n"
                .into(),
        );
        host.refresh(&mut env, &mut out, true);
        let list = out
            .iter()
            .find(|f| f.frame_type() == Some(RemoteFrameType::InteractivePromptList))
            .unwrap();
        let payload: RemoteInteractivePromptListPayload =
            serde_json::from_slice(&list.payload).unwrap();
        assert_eq!(payload.prompts.len(), 1);
        let wire: serde_json::Value = serde_json::from_slice(&list.payload).unwrap();
        assert_eq!(wire["prompts"][0]["push_title"], "Claude needs input");
        assert!(
            wire["prompts"][0]["push_subtitle"]
                .as_str()
                .unwrap()
                .contains("Shell")
        );
        let prompt = &payload.prompts[0];
        assert_eq!(prompt.prompt, "Do you want to proceed?");
        assert_eq!(prompt.options[0].response, "1\r");
        assert!(
            prompt
                .id
                .starts_with(&format!("tab-1-pane-{}-", pane_uuid(1)))
        );
        // Unchanged: not sent again.
        out.clear();
        host.refresh(&mut env, &mut out, true);
        assert!(!types(&out).contains(&RemoteFrameType::InteractivePromptList));
    }

    #[test]
    fn agent_frames_update_status() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        host.handle_frame(
            frame(
                RemoteFrameType::PairingInfo,
                0,
                r#"{"device_id":"d","mac_pub":"k","pairing_code":"123456","expires_at":"x","relay_url":"wss://r"}"#,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(host.pairing_info.as_ref().unwrap().pairing_code, "123456");
        host.handle_frame(
            frame(
                RemoteFrameType::SessionStatus,
                0,
                r#"{"status":"ready","paired_device_id":"fp","paired_device_name":"iPhone"}"#,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(host.session_status.as_deref(), Some("ready"));
        assert_eq!(host.connected_device_id.as_deref(), Some("fp"));
        assert_eq!(types(&out)[0], RemoteFrameType::TabList);
        out.clear();
        host.handle_frame(frame(RemoteFrameType::Ping, 3, "abc"), &mut env, &mut out);
        assert_eq!(out[0].frame_type(), Some(RemoteFrameType::Pong));
        assert_eq!((out[0].tab_id, out[0].payload.as_slice()), (3, &b"abc"[..]));
        host.handle_frame(
            frame(RemoteFrameType::Error, 0, "relay down"),
            &mut env,
            &mut out,
        );
        assert_eq!(host.last_error.as_deref(), Some("relay down"));
        host.on_device_revoked("fp");
        assert_eq!(host.session_status.as_deref(), Some("disconnected"));
        host.on_disconnected(&mut env);
        assert_eq!(host.session_status, None);
    }

    #[test]
    fn telemetry_events_are_stored() {
        let (mut host, mut env, _) = connected();
        let mut out = Vec::new();
        let event = RemoteClientTelemetryEvent::new(
            "1.0",
            chau7_next_core::telemetry::remote_client_event::RemoteClientTelemetryEventType::TabSwitched,
        );
        let payload = serde_json::to_string(&event).unwrap();
        host.handle_frame(
            frame(RemoteFrameType::RemoteTelemetry, 0, &payload),
            &mut env,
            &mut out,
        );
        assert_eq!(env.telemetry.len(), 1);
    }

    #[test]
    fn helpers_match_swift() {
        assert_eq!(capitalized("claude code"), "Claude Code");
        assert_eq!(pane_uuid(255), "00000000-0000-0000-0000-0000000000ff");
        assert_eq!(
            iso8601(Utc.timestamp_opt(0, 500).unwrap()),
            "1970-01-01T00:00:00Z"
        );
    }
    #[test]
    fn structured_response_targets_pane_and_rejects_replay_or_stale_pane() {
        let mut env = FakeEnv::new();
        let mut host = RemoteHost::new();
        let mut out = Vec::new();
        env.tabs[0].panes.push(pane(3, 300));
        env.tabs[0].panes[1].ai_session_id = Some("s".into());
        host.handle_frame(
            frame(RemoteFrameType::SessionReady, 0, ""),
            &mut env,
            &mut out,
        );
        let event=chau7_next_core::monitoring::claude_code::parse_event_line(r#"{"type":"tool_start","sessionId":"s","toolName":"AskUserQuestion","toolUseID":"q","toolInput":{"questions":[{"question":"Choose","options":[{"label":"Keep"},{"label":"Cancel"}]}]}}"#,0.).unwrap();
        host.ingest_claude_event(&event, Some(10), env.now);
        host.refresh(&mut env, &mut out, true);
        let prompt = host.prompts[0].clone();
        assert_eq!(prompt.pane_id, Some(uuid::Uuid::from_u64_pair(0, 3)));
        let payload=serde_json::json!({"prompt_id":prompt.id,"pane_id":prompt.pane_id,"action":"select","option_id":"1"}).to_string();
        host.handle_frame(
            frame(
                RemoteFrameType::InteractivePromptResponse,
                prompt.tab_id,
                &payload,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(env.pane_typed, vec![(10, 3, "1".into())]);
        assert!(env.typed.is_empty());
        assert!(host.prompts.is_empty());
        host.handle_frame(
            frame(
                RemoteFrameType::InteractivePromptResponse,
                prompt.tab_id,
                &payload,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(env.pane_typed.len(), 1);
        env.tabs[0].panes.pop();
        host.handle_frame(
            frame(
                RemoteFrameType::PaneInput,
                prompt.tab_id,
                &serde_json::json!({"pane_id":prompt.pane_id,"text":"stale"}).to_string(),
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(env.pane_typed.len(), 1);
    }

    #[test]
    fn unverified_codex_prompts_do_not_fall_back_to_typing() {
        let mut env = FakeEnv::new();
        let mut host = RemoteHost::new();
        let mut out = Vec::new();
        let pane = &mut env.tabs[0].panes[0];
        pane.ai_provider = Some("codex".into());
        pane.ai_session_id = Some("thread".into());
        pane.status = CommandStatus::WaitingForInput;
        env.pane_texts.insert(
            (10, 1),
            "Which option should I choose?\n1. Main\n2. Release\n\n› Continue the task".into(),
        );
        host.handle_frame(
            frame(RemoteFrameType::SessionReady, 0, ""),
            &mut env,
            &mut out,
        );
        let prompt = host.prompts[0].clone();
        for action in ["select", "codex_answer"] {
            let payload = serde_json::json!({
                "prompt_id": prompt.id, "pane_id": prompt.pane_id,
                "action": action, "option_id": "1"
            })
            .to_string();
            host.handle_frame(
                frame(
                    RemoteFrameType::InteractivePromptResponse,
                    prompt.tab_id,
                    &payload,
                ),
                &mut env,
                &mut out,
            );
        }
        assert!(env.pane_typed.is_empty());
        assert!(env.typed.is_empty());
        assert_eq!(host.prompts, [prompt]);
        assert!(out.iter().any(|frame| {
            frame.type_ == RemoteFrameType::Error as u8
                && String::from_utf8_lossy(&frame.payload).contains("codex_question_unavailable")
        }));
    }

    #[test]
    fn codex_replies_send_the_selected_label_and_wait_for_confirmation() {
        let mut env = FakeEnv::new();
        let mut host = RemoteHost::new();
        let mut out = Vec::new();
        env.tabs[0].panes[0].ai_session_id = Some("thread".into());
        host.handle_frame(
            frame(RemoteFrameType::SessionReady, 0, ""),
            &mut env,
            &mut out,
        );
        let question = chau7_next_core::runtime::codex_feedback::Prompt {
            call_id: "call_1".into(),
            message: "May I merge the branch?".into(),
            options: vec!["Merge".into(), "Leave it".into()],
            single_question: true,
        };
        host.ingest_codex_question(10, "thread", &question, env.now);
        host.refresh(&mut env, &mut out, true);
        let prompt = host.prompts[0].clone();
        assert_eq!(prompt.prompt, "May I merge the branch?");
        let labels: Vec<_> = prompt.options.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(labels, ["Merge", "Leave it"]);
        let payload = serde_json::json!({"prompt_id":prompt.id,"pane_id":prompt.pane_id,"action":"codex_answer","option_id":"2"}).to_string();
        host.handle_frame(
            frame(
                RemoteFrameType::InteractivePromptResponse,
                prompt.tab_id,
                &payload,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(env.pane_typed.len(), 1);
        assert_eq!(env.pane_typed[0].2, "Leave it");
        assert_eq!(host.prompts, [prompt]);
        host.resolve_codex_question("thread", "call_1");
        host.refresh(&mut env, &mut out, true);
        assert!(host.prompts.is_empty());

        let free_text = chau7_next_core::runtime::codex_feedback::Prompt {
            call_id: "call_2".into(),
            message: "Which branch?".into(),
            options: Vec::new(),
            single_question: true,
        };
        host.ingest_codex_question(10, "thread", &free_text, env.now);
        host.refresh(&mut env, &mut out, true);
        let prompt = host.prompts[0].clone();
        assert!(
            prompt.options.is_empty(),
            "a free-text question still gets a card"
        );
        let payload = serde_json::json!({"prompt_id":prompt.id,"pane_id":prompt.pane_id,"action":"custom","custom_text":"main"}).to_string();
        host.handle_frame(
            frame(
                RemoteFrameType::InteractivePromptResponse,
                prompt.tab_id,
                &payload,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(
            env.pane_typed[1].2, "main",
            "submit only the validated answer to the Codex editor"
        );

        assert_eq!(host.prompts.as_slice(), std::slice::from_ref(&prompt));
        host.handle_frame(
            frame(
                RemoteFrameType::InteractivePromptResponse,
                prompt.tab_id,
                &payload,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(env.pane_typed.len(), 2, "deduplicate an in-flight reply");
        env.now += chrono::Duration::seconds(5);
        host.handle_frame(
            frame(
                RemoteFrameType::InteractivePromptResponse,
                prompt.tab_id,
                &payload,
            ),
            &mut env,
            &mut out,
        );
        assert_eq!(
            env.pane_typed.len(),
            3,
            "an unconfirmed answer can be retried"
        );
        host.resolve_codex_question("thread", "call_2");
        host.refresh(&mut env, &mut out, true);
        assert!(host.prompts.is_empty(), "Codex's reply clears the phone");
    }
}
