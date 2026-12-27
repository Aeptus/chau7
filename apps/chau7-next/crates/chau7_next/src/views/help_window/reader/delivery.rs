//! Insert a reviewed draft in exactly one selected, live agent pane, without Enter.
use super::*;
use crate::{terminal::view::TerminalView, workspace::AppData};
use chau7_next_core::{key_encoding, remote::key_input::InputStep, shell_session::CommandStatus};
use handoff::Target;

fn destinations(cx: &App) -> Vec<(Target, String, Entity<TerminalView>)> {
    if !cx.has_global::<AppData>() {
        return Vec::new();
    }
    AppData::live(cx)
        .into_iter()
        .filter_map(|(_, workspace)| {
            let ws = workspace.read(cx);
            let tab = ws.selected_tab_id()?;
            let view = ws.selected_panes()?.read(cx).focused_view()?;
            let session = view.read(cx).session.read(cx);
            if !session.is_ai_running()
                || !session.is_bracketed_paste()
                || session.exited.is_some()
                || session.ssh_host().is_some()
                || !matches!(session.status(), CommandStatus::Done | CommandStatus::Idle)
            {
                return None;
            }
            let provider = session.shell().effective_provider()?;
            let agent = session
                .shell()
                .ai_session_id()
                .filter(|id| !id.is_empty())?;
            let target = Target {
                tab_id: tab.to_string(),
                revision: format!(
                    "{}:{}:{}:{}",
                    session.id,
                    session.shell_pid(),
                    provider,
                    agent
                ),
            };
            let name = format!(
                "Tab {tab} · {provider} · {}",
                ws.tab_title(tab, cx).chars().take(52).collect::<String>()
            );
            Some((target, name, view))
        })
        .collect()
}

impl HelpView {
    pub(super) fn delivery_controls(
        &self,
        room: &ReadingRoom,
        chrome: Chrome,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut controls = div().flex().flex_col().gap_1();
        if let Some(message) = &room.delivery_status {
            controls = controls.child(message.clone());
        }
        let targets = destinations(cx);
        if targets.is_empty() {
            return controls.child("Select an idle, local agent tab with bracketed paste to insert a draft. You can also copy the preview.");
        }
        controls =
            controls.child("Choose a destination. Inserting a draft leaves submission to you.");
        for (target, name, _) in targets {
            let selected = room.destination.as_ref() == Some(&target);
            let label = if selected {
                format!("Confirm draft for {name}")
            } else {
                name
            };
            controls = controls.child(
                button(format!("review-tab-{}", target.tab_id), label, chrome).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if selected {
                            this.insert_review(target.clone(), cx);
                        } else if let Some(room) = this.room.as_mut() {
                            if room.pending.is_some() {
                                return;
                            }
                            room.destination = Some(target.clone());
                            room.delivery_status = None;
                            cx.notify();
                        }
                    }),
                ),
            );
        }
        controls
    }

    fn insert_review(&mut self, expected: Target, cx: &mut Context<Self>) {
        let Some(room) = self.room.as_mut() else {
            return;
        };
        if room.destination.as_ref() != Some(&expected) || room.pending.is_some() {
            return;
        }
        let (Some((action, preview)), Some(page)) =
            (room.review_preview.ready(), room.page.as_ref())
        else {
            return;
        };
        let preview = preview.to_owned();
        let query = page.query.clone();
        let selected = room.review_selection.clone();
        let client = room.client.clone();
        let cancel = Cancellation::default();
        room.pending = Some(cancel.clone());
        let token = cancel.clone();
        let job = cx.background_spawn(async move { client.fetch(query, &token) });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |this, cx| {
                if cancel.stopped() {
                    return;
                }
                let Some(room) = this.room.as_mut() else {
                    return;
                };
                room.pending = None;
                if !expected.consume(&mut room.destination) {
                    cx.notify();
                    return;
                }
                let accepted = result.ok().is_some_and(|page| {
                    if selected != room.review_selection
                        || room.review_preview.ready() != Some((action, preview.as_str()))
                    {
                        return false;
                    }
                    let Some((live, _, view)) = destinations(cx)
                        .into_iter()
                        .find(|(t, _, _)| t == &expected)
                    else {
                        return false;
                    };
                    let Ok(packet) = handoff::prepare(
                        action,
                        &expected,
                        &live,
                        &page.query,
                        &page.revision,
                        &page.items,
                        &selected,
                    ) else {
                        return false;
                    };
                    if packet.text != preview {
                        return false;
                    }
                    let draft = handoff::single_line(&packet);
                    if draft.is_empty() {
                        return false;
                    }
                    let bytes = key_encoding::encode_paste(&draft, true);
                    view.update(cx, |v, cx| {
                        v.send_guarded_steps(vec![InputStep { bytes, delay_ms: 0 }], cx)
                    })
                });
                let message = if accepted {
                    "Draft passed to the tab’s input guard. Check the tab before submitting."
                } else {
                    "Draft withheld. Refresh the evidence and select the intended idle agent again."
                };
                room.delivery_status = Some(message.into());
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
