//! [`HostEnv`] over the app's windows, tabs and terminal sessions.
//!
//! Every terminal window takes part (Swift serves the tabs of its one
//! overlay model). The "selected tab" is the selected tab of the window used
//! last: the active window, else the window remote control last selected in.

use std::collections::HashMap;
use std::time::Instant;

use chau7_next_core::telemetry::remote_client_event::RemoteClientTelemetryEvent;
use chrono::{DateTime, Utc};
use gpui::{AnyWindowHandle, App, Entity};

use super::host::{HoldResolution, HostEnv, InputHold, LastCommandInfo, PaneInfo, TabInfo, TabKey};
use super::snapshot;
use crate::pane::PaneTree;
use crate::terminal::session::TerminalSession;
use crate::terminal::view::{GuardResolution, TerminalView};
use crate::workspace::{AppData, Workspace};
use chau7_next_core::remote::key_input::{
    CodexQuestionEditor, InputStep, RemoteKey, codex_answer_steps, codex_question_editor,
    key_steps, text_steps,
};

/// Lines of a pane given to the prompt detector (it reads the last 80).
const PROMPT_LINES: i32 = 80;

struct CachedTab {
    window: AnyWindowHandle,
    workspace: Entity<Workspace>,
    panes: Entity<PaneTree>,
    /// (pane id, session) in visual order.
    sessions: Vec<(u64, Entity<TerminalSession>)>,
    main: usize,
}

pub struct GpuiEnv<'a> {
    pub cx: &'a mut App,
    /// The window remote control follows when no window is active.
    pub focus_window: &'a mut Option<AnyWindowHandle>,
    approval_resolver: Option<&'a super::ApprovalResolver>,
    pub telemetry: Vec<RemoteClientTelemetryEvent>,
    cache: Option<(Vec<TabInfo>, HashMap<TabKey, CachedTab>)>,
    now: DateTime<Utc>,
    grid_worker: &'a mut snapshot::GridSnapshotWorker,
    grid_epoch: u64,
}

impl<'a> GpuiEnv<'a> {
    pub fn new(
        cx: &'a mut App,
        focus_window: &'a mut Option<AnyWindowHandle>,
        grid_worker: &'a mut snapshot::GridSnapshotWorker,
        grid_epoch: u64,
        approval_resolver: Option<&'a super::ApprovalResolver>,
    ) -> Self {
        Self {
            cx,
            focus_window,
            approval_resolver,
            telemetry: Vec::new(),
            cache: None,
            now: Utc::now(),
            grid_worker,
            grid_epoch,
        }
    }

    pub fn reset_grid_epoch(&mut self, epoch: u64) {
        self.grid_worker.invalidate();
        self.grid_epoch = epoch;
    }
    pub fn take_grid_result(&mut self) -> Option<snapshot::GridCaptureResult> {
        self.grid_worker.take_result()
    }

    fn input_view(&mut self, key: TabKey, pane_id: Option<u64>) -> Option<Entity<TerminalView>> {
        let tab = self.tab(key)?;
        let session = if let Some(pane) = pane_id {
            tab.sessions.iter().find(|(id, _)| *id == pane)?.1.clone()
        } else {
            tab.sessions.get(tab.main)?.1.clone()
        };
        let panes = tab.panes.clone();
        let session_id = session.read(self.cx).id;
        panes
            .read(self.cx)
            .views()
            .into_iter()
            .find(|view| view.read(self.cx).session.read(self.cx).id == session_id)
    }
    fn dispatch_steps(&mut self, view: Entity<TerminalView>, steps: Vec<InputStep>) -> bool {
        let admitted = view.update(self.cx, |view, cx| view.send_guarded_steps(steps, cx));
        if admitted {
            self.cache = None;
        }
        admitted
    }
    fn send_text(&mut self, key: TabKey, pane: Option<u64>, text: &str) -> bool {
        let Some(view) = self.input_view(key, pane) else {
            return false;
        };
        let session = view.read(self.cx).session.read(self.cx);
        let codex = session
            .shell()
            .effective_provider()
            .is_some_and(|provider| provider.eq_ignore_ascii_case("codex"));
        let steps = text_steps(text, codex, session.is_bracketed_paste());
        self.dispatch_steps(view, steps)
    }

    fn current_codex_editor(
        session: &TerminalSession,
        native_id: &str,
        title: &str,
    ) -> Option<CodexQuestionEditor> {
        let shell = session.shell();
        if session.exited.is_some()
            || !session.is_bracketed_paste()
            || !shell
                .effective_provider()
                .is_some_and(|provider| provider.eq_ignore_ascii_case("codex"))
            || shell.ai_session_id() != Some(native_id)
        {
            return None;
        }
        let rows = i32::from(session.grid.rows);
        let screen = (0..rows)
            .filter_map(|line| session.line_text(line))
            .collect::<Vec<_>>()
            .join("\n");
        codex_question_editor(&screen, title)
    }

    fn date_of(&self, instant: Instant) -> DateTime<Utc> {
        let ago = instant.elapsed();
        self.now - chrono::Duration::from_std(ago).unwrap_or_default()
    }

    fn pane_info(&self, pane_id: u64, session: &TerminalSession) -> PaneInfo {
        let shell = session.shell();
        PaneInfo {
            pane_id,
            session_id: session.id,
            ai_app: session.ai_app.clone().filter(|a| !a.is_empty()),
            ai_provider: shell.effective_provider(),
            ai_session_id: shell.ai_session_id().map(str::to_string),
            status: session.status(),
            at_prompt: session.is_at_prompt(),
            cwd: session
                .cwd
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            git_branch: session.git_branch.clone(),
            last_output_at: Some(self.date_of(session.last_activity)),
        }
    }

    fn build(&mut self) -> &(Vec<TabInfo>, HashMap<TabKey, CachedTab>) {
        if self.cache.is_none() {
            let mut infos = Vec::new();
            let mut cached = HashMap::new();
            for (window, workspace) in AppData::live(self.cx) {
                let sources = workspace.read(self.cx).remote_tabs(self.cx);
                for source in sources {
                    let tree = source.panes.read(self.cx);
                    let sessions = tree.pane_sessions(self.cx);
                    if sessions.is_empty() {
                        continue;
                    }
                    let focused = tree.focused_pane_id();
                    let main = sessions
                        .iter()
                        .position(|(id, _)| Some(*id) == focused)
                        .unwrap_or(0);
                    let panes: Vec<PaneInfo> = sessions
                        .iter()
                        .map(|(id, s)| self.pane_info(*id, s.read(self.cx)))
                        .collect();
                    let last_command =
                        sessions[main]
                            .1
                            .read(self.cx)
                            .blocks()
                            .blocks()
                            .last()
                            .map(|b| LastCommandInfo {
                                command: b.command.clone(),
                                start_time: b.start_time,
                                end_time: b.end_time,
                                exit_code: b.exit_code,
                            });
                    infos.push(TabInfo {
                        key: source.id,
                        title: source.title,
                        custom_title: source.custom_title,
                        is_mcp_controlled: source.mcp_controlled,
                        main_pane: main,
                        panes,
                        last_command,
                    });
                    cached.insert(
                        source.id,
                        CachedTab {
                            window,
                            workspace: workspace.clone(),
                            panes: source.panes.clone(),
                            sessions,
                            main,
                        },
                    );
                }
            }
            self.cache = Some((infos, cached));
        }
        self.cache.as_ref().expect("built above")
    }

    fn tab(&mut self, key: TabKey) -> Option<&CachedTab> {
        self.build().1.get(&key)
    }

    fn main_session(&mut self, key: TabKey) -> Option<Entity<TerminalSession>> {
        let tab = self.tab(key)?;
        tab.sessions.get(tab.main).map(|(_, s)| s.clone())
    }

    /// The window remote control follows.
    fn focus_workspace(&mut self) -> Option<Entity<Workspace>> {
        let live = AppData::live(self.cx);
        if let Some(active) = self.cx.active_window()
            && live.iter().any(|(h, _)| *h == active)
        {
            *self.focus_window = Some(active);
        }
        let chosen = self
            .focus_window
            .and_then(|f| live.iter().find(|(h, _)| *h == f).cloned())
            .or_else(|| live.first().cloned())?;
        *self.focus_window = Some(chosen.0);
        Some(chosen.1)
    }
}

impl HostEnv for GpuiEnv<'_> {
    fn tabs(&mut self) -> Vec<TabInfo> {
        self.build().0.clone()
    }

    fn selected(&mut self) -> Option<TabKey> {
        let workspace = self.focus_workspace()?;
        workspace.read(self.cx).selected_tab_id()
    }

    fn select(&mut self, key: TabKey) -> bool {
        let Some((window, workspace)) = self.tab(key).map(|t| (t.window, t.workspace.clone()))
        else {
            return false;
        };
        let done = window
            .update(self.cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| ws.select_tab(key, window, cx));
            })
            .is_ok();
        if done {
            *self.focus_window = Some(window);
        }
        done
    }

    fn text_snapshot(&mut self, key: TabKey) -> Option<Vec<u8>> {
        let session = self.main_session(key)?;
        Some(session.read(self.cx).buffer_text().into_bytes())
    }

    fn grid_snapshot(&mut self, _key: TabKey) -> Option<Vec<u8>> {
        // The actual app never constructs a grid payload on the UI thread.
        None
    }
    fn queue_grid_snapshot(&mut self, key: TabKey, tab_id: u32, force: bool) -> Option<Vec<u8>> {
        let entity = self.main_session(key)?;
        let session = entity.read(self.cx);
        let scope = chau7_next_core::remote::grid_delivery::GridCaptureScope {
            epoch: self.grid_epoch,
            tab: tab_id,
            session: session.id,
        };
        let terminal = session.remote_terminal();
        self.grid_worker.request(scope, terminal, force);
        None
    }
    fn periodic_grid_snapshot(&mut self, key: TabKey, tab_id: u32) -> Option<Vec<u8>> {
        self.queue_grid_snapshot(key, tab_id, false)
    }
    fn main_session_id(&mut self, key: TabKey) -> Option<u64> {
        let entity = self.main_session(key)?;
        Some(entity.read(self.cx).id)
    }
    fn terminal_size(
        &mut self,
        key: TabKey,
    ) -> Option<chau7_next_core::remote::models::RemoteTerminalSizePayload> {
        let entity = self.main_session(key)?;
        let session = entity.read(self.cx);
        let (cols, rows) = (u32::from(session.grid.cols), u32::from(session.grid.rows));
        (cols > 0 && rows > 0).then(
            || chau7_next_core::remote::models::RemoteTerminalSizePayload {
                cols,
                rows,
                alternate_screen_active: Some(session.is_alternate_screen_active()),
            },
        )
    }

    fn set_terminal_viewport(
        &mut self,
        key: TabKey,
        session_id: u64,
        dimensions: Option<(u16, u16)>,
    ) -> bool {
        let session = if dimensions.is_some() {
            self.main_session(key)
                .filter(|entity| entity.read(self.cx).id == session_id)
        } else {
            // A pane can move to another tab before the phone releases it.
            self.build();
            let cx: &App = self.cx;
            self.cache.as_ref().and_then(|(_, tabs)| {
                tabs.values()
                    .flat_map(|tab| &tab.sessions)
                    .find(|(_, entity)| entity.read(cx).id == session_id)
                    .map(|(_, entity)| entity.clone())
            })
        };
        let Some(session) = session else {
            return false;
        };
        session.update(self.cx, |terminal, cx| {
            terminal.set_remote_viewport(dimensions);
            cx.notify();
        });
        true
    }

    fn pane_text(&mut self, key: TabKey, pane_id: u64) -> Option<String> {
        let session = self
            .tab(key)?
            .sessions
            .iter()
            .find(|(id, _)| *id == pane_id)
            .map(|(_, s)| s.clone())?;
        let session = session.read(self.cx);
        let rows = i32::from(session.grid.rows);
        let lines: Vec<String> = (rows - PROMPT_LINES..rows)
            .filter_map(|line| session.line_text(line))
            .collect();
        Some(lines.join("\n"))
    }

    fn write_input(&mut self, key: TabKey, text: &str) -> bool {
        self.send_text(key, None, text)
    }
    fn write_pane_input(&mut self, key: TabKey, pane: u64, text: &str) -> bool {
        self.send_text(key, Some(pane), text)
    }
    fn write_codex_answer(
        &mut self,
        key: TabKey,
        pane: u64,
        native_id: &str,
        title: &str,
        answer: &str,
    ) -> bool {
        let Some(view) = self.input_view(key, Some(pane)) else {
            return false;
        };
        let session = view.read(self.cx).session.read(self.cx);
        let answer = codex_answer_steps(answer);
        match Self::current_codex_editor(session, native_id, title) {
            Some(CodexQuestionEditor::Ready) => self.dispatch_steps(view, answer),
            Some(CodexQuestionEditor::Collapsed) => {
                let open = key_steps(
                    &[RemoteKey {
                        key: "left".into(),
                        modifiers: Some(vec!["shift".into()]),
                    }],
                    session.is_app_cursor(),
                );
                let (native_id, title) = (native_id.to_owned(), title.to_owned());
                view.update(self.cx, |view, cx| {
                    if !view.send_guarded_steps(open, cx) {
                        return false;
                    }
                    let input_revision = view.session.read(cx).input_revision();
                    cx.spawn(async move |view, cx| {
                        // Opening the editor requires a PTY redraw. Check the
                        // new screen before sending any reply bytes.
                        for _ in 0..30 {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(100))
                                .await;
                            let Ok(waiting) = view.update(cx, |view, cx| {
                                let session = view.session.read(cx);
                                if session.input_revision() != input_revision {
                                    return false;
                                }
                                if Self::current_codex_editor(session, &native_id, &title)
                                    == Some(CodexQuestionEditor::Ready)
                                {
                                    view.send_guarded_steps(answer.clone(), cx);
                                    return false;
                                }
                                // A redraw can be incomplete when this poll runs.
                                true
                            }) else {
                                break;
                            };
                            if !waiting {
                                break;
                            }
                        }
                    })
                    .detach();
                    true
                })
            }
            None => false,
        }
    }
    fn write_keys(&mut self, key: TabKey, pane: Option<u64>, keys: &[RemoteKey]) -> bool {
        let Some(view) = self.input_view(key, pane) else {
            return false;
        };
        let app_cursor = view.read(self.cx).session.read(self.cx).is_app_cursor();
        self.dispatch_steps(view, key_steps(keys, app_cursor))
    }

    fn input_hold(&mut self, key: TabKey, pane: Option<u64>) -> Option<InputHold> {
        let hold = self.input_view(key, pane)?.read(self.cx).held_input()?;
        let note = match (&hold.reason, &hold.pattern) {
            (Some(reason), _) => reason.clone(),
            (None, Some(pattern)) => format!("Matches the risky pattern `{pattern}`"),
            (None, None) => "On the Mac's block list".to_string(),
        };
        Some(InputHold {
            id: hold.id,
            command: hold.command,
            note,
            blocked: hold.blocked,
        })
    }
    fn resolve_input_hold(
        &mut self,
        key: TabKey,
        pane: Option<u64>,
        id: &str,
        approved: bool,
    ) -> HoldResolution {
        let Some(view) = self.input_view(key, pane) else {
            return HoldResolution::Gone;
        };
        let outcome = view.update(self.cx, |view, cx| {
            view.resolve_guard_hold(id, approved, cx)
        });
        self.cache = None;
        match outcome {
            GuardResolution::Delivered => HoldResolution::Delivered,
            GuardResolution::Dropped => HoldResolution::Dropped,
            GuardResolution::Stale => HoldResolution::Stale,
            GuardResolution::Gone => HoldResolution::Gone,
        }
    }

    fn clear_persistent_style(&mut self, key: TabKey) {
        if let Some(workspace) = self.tab(key).map(|t| t.workspace.clone()) {
            workspace.update(self.cx, |ws, cx| {
                ws.clear_persistent_style(key, cx);
            });
        }
    }

    fn resolve_approval(&mut self, request_id: &str, approved: bool) -> bool {
        self.approval_resolver
            .is_some_and(|resolve| resolve(request_id, approved))
    }

    fn store_telemetry(&mut self, event: RemoteClientTelemetryEvent) {
        self.telemetry.push(event);
    }

    fn spine_seq(&self) -> Option<u64> {
        crate::observability::journal(self.cx).map(|journal| journal.latest_seq())
    }
    fn now(&self) -> DateTime<Utc> {
        self.now
    }
}
