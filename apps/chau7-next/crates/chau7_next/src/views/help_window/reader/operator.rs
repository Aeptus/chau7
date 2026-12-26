//! Operator commands are explicit. Only the exact preview can be confirmed.
//! Draft text lives in this panel, never in the query, history or a terminal.
use super::*;
use gpui_kit::component::input::{Textarea, TextareaState};
use serde_json::{Value, json};
mod panel;

#[derive(Default)]
pub(super) struct State {
    ticket: u64,
    busy: bool,
    form: Option<Form>,
    reply: Value,
    error: Option<&'static str>,
}

struct Form {
    action: &'static str,
    reason: Entity<InputState>,
    body: Entity<TextareaState>,
}

impl State {
    pub(super) fn reset(&mut self) {
        *self = Self {
            ticket: self.ticket.wrapping_add(1),
            ..Default::default()
        };
    }

    fn result(&mut self, response: Result<Value, Failure>) -> Option<Query> {
        self.busy = false;
        let Ok(value) = response else {
            self.error = Some("The operation could not be verified. Refresh before retrying.");
            return None;
        };
        if value["ok"] != true {
            self.error = Some(match value["status"].as_str() {
                Some("approval_required") => {
                    "A trusted reviewer must sign this exact statement. Retry after the detached signature is available."
                }
                Some("stale") => {
                    "The catalogue changed. Open the latest edition and preview again."
                }
                Some("invalid") => {
                    "Use a nonempty body up to 4096 bytes and a reason of 8 to 512 bytes."
                }
                Some("denied") => {
                    "This action is unavailable for the current record, stage or host."
                }
                Some("blocked") => {
                    "Policy blocked the change. Review evidence and outstanding approvals."
                }
                Some("unchanged") => "This amendment has no changes.",
                _ => "The action failed. Refresh the current stage and check the pinned inputs.",
            });
            return None;
        }
        self.form = None;
        self.reply = value;
        let result = &self.reply["result"];
        if result["preview"] != false {
            return None;
        }
        let withdrawn = result["action"] == "withdraw";
        Some(Query {
            operation: if withdrawn { "health" } else { "review" },
            text: if withdrawn {
                String::new()
            } else {
                result["id"].as_str()?.to_owned()
            },
            revision: Some(self.reply["revision"].as_str()?.to_owned()),
            cursor: 0,
        })
    }
}

impl HelpView {
    fn control(&mut self, action: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(room) = self.room.as_mut() else {
            return;
        };
        let Some(page) = &room.page else { return };
        let state = &mut room.operator;
        if state.busy {
            return;
        }
        if action == "discard" {
            state.reset();
            cx.notify();
            return;
        }
        let frame = if page.query.operation == "telemetry" {
            json!({"action":action,"revision":state.reply["revision"]})
        } else if action == "confirm" {
            let frame = &state.reply["result"]["confirmation"];
            if frame["edit"]["action"] != state.reply["result"]["action"]
                || (matches!(
                    frame["edit"]["action"].as_str(),
                    Some("propose" | "correct" | "amend")
                ) && (frame["edit"]["body"] != state.reply["result"]["after"]
                    || frame["edit"]["rationale"] != state.reply["result"]["rationale"]))
                || frame["operation"] != "editorial"
                || frame["revision"] != page.revision
                || frame["request"] != page.query.text
                || !frame["edit"]["confirm"].is_string()
                || frame["edit"]["confirm"] != state.reply["result"]["candidate_revision"]
            {
                return;
            }
            frame.clone()
        } else {
            let edit = match action {
                "propose" | "correct" | "amend" => {
                    let initial = if action == "propose" {
                        String::new()
                    } else {
                        let Some(text) = state.reply["result"]["body"].as_str() else {
                            return;
                        };
                        text.to_owned()
                    };
                    let prior = if action == "amend" {
                        state.reply["result"]["rationale"]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned()
                    } else {
                        String::new()
                    };
                    state.reset();
                    let reason = cx.new(|cx| {
                        InputState::new(window, cx)
                            .placeholder("Why this change? (8–512 bytes)")
                            .default_value(prior)
                    });
                    let body = cx.new(|cx| {
                        TextareaState::new(window, cx)
                            .rows(5)
                            .placeholder("Complete proposed wording (up to 4096 bytes)")
                            .default_value(initial)
                    });
                    state.form = Some(Form {
                        action,
                        reason,
                        body,
                    });
                    cx.notify();
                    return;
                }
                "preview" => {
                    let Some(form) = &state.form else { return };
                    json!({"action":form.action,"body":form.body.read(cx).value().to_string(),"rationale":form.reason.read(cx).value().to_string()})
                }
                "more" => json!({"action":"pending"}),
                _ => json!({"action":action}),
            };
            json!({"schema_version":1,"operation":"editorial","request":match action{"pending"=>"","more"=>state.reply["result"]["after"].as_str().unwrap_or_default(),_=>page.query.text.as_str()},"revision":page.revision,"edit":edit})
        };
        state.busy = true;
        state.error = None;
        let ticket = state.ticket;
        let client = room.client.clone();
        let task = cx.background_spawn(async move { client.operate(&frame) });
        cx.spawn(async move |this, cx| {
            let response = task.await;
            let _ = this.update(cx, |this, cx| {
                let Some(room) = this.room.as_mut() else {
                    return;
                };
                if room.operator.ticket != ticket {
                    return;
                }
                if let Some(q) = room.operator.result(response) {
                    this.load_page(q, cx)
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(all(feature = "native-parity-fixture", target_os = "macos"))]
impl State {
    pub(super) fn fixture_response(&self) -> Option<Result<Value, &'static str>> {
        (!self.busy).then(|| match self.error {
            Some(message) => Err(message),
            None => Ok(self.reply.clone()),
        })
    }

    pub(super) fn fixture_inputs(&self) -> Option<(Entity<InputState>, Entity<TextareaState>)> {
        self.form
            .as_ref()
            .map(|form| (form.reason.clone(), form.body.clone()))
    }
}
