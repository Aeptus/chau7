use super::*;

impl HelpView {
    pub(in super::super::super) fn operator_panel(
        &self,
        room: &ReadingRoom,
        page: &Page,
        chrome: Chrome,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let mut panel = div().flex().flex_col().gap_1();
        let state = &room.operator;
        let mut actions = vec![];
        if let Some(err) = state.error {
            panel = panel.child(err);
        }
        if state.busy {
            return panel.child("Checking the pinned request…");
        }
        if page.query.operation == "telemetry" && room.client.experiment_enabled() {
            panel = panel.child("Experiment · replay configured evidence in the isolated ledger");
            actions.push(("inspect", "Refresh experiment"));
            let reply = &state.reply;
            if let Some(stage) = reply["status"].as_str() {
                let display = |key: &str| {
                    reply[key]
                        .as_f64()
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "unknown".into())
                };
                panel = panel.child(format!(
                    "{} · gain {} · cost {} · {} ms",
                    stage,
                    display("gain"),
                    display("cost"),
                    display("duration_ms")
                ));
                if let Some(decision) = reply["verification"]
                    .as_str()
                    .or_else(|| reply["decision"].as_str())
                {
                    panel = panel.child(format!(
                        "Outcome · {decision} · {}",
                        if reply["verified_gain"] == true {
                            "verified gain"
                        } else {
                            "gain unverified"
                        }
                    ));
                }
                match stage {
                    "ready" | "verified" | "reverted" => actions.push(("plan", "Plan")),
                    "paused" => actions.push(("resume", "Resume")),
                    "planned" => actions.push(("baseline", "Record baseline")),
                    "baseline" => actions.push(("start", "Run replay")),
                    "run" => actions.push(("compare", "Compare")),
                    "compare" => actions.push(("verify", "Verify")),
                    _ => {}
                }
                if !matches!(stage, "ready" | "verified" | "reverted") {
                    if stage != "paused" {
                        actions.push(("pause", "Pause"));
                    }
                    actions.push(("stop", "Stop and revert"));
                }
            }
        } else if matches!(page.query.operation, "health" | "review")
            && room.client.editor_enabled()
        {
            panel =
                panel.child("Editorial review · separate public proposals preserve the original");
            let r = &state.reply["result"];
            if let Some(form) = &state.form {
                panel = panel
                    .child(format!("{} · enter the full replacement text", form.action))
                    .child(Input::new(&form.reason))
                    .child(Textarea::new(&form.body).h(px(110.)));
                actions.extend([("preview", "Preview change"), ("discard", "Discard")]);
            } else if r["preview"] == true {
                let field = |k: &str| r[k].as_str().unwrap_or_default().to_owned();
                panel = panel
                    .child(format!(
                        "{} · {} · {}",
                        field("action"),
                        field("id"),
                        field("title")
                    ))
                    .child(format!("Before\n{}", field("before")))
                    .child(format!("After\n{}", field("after")))
                    .child(format!("Reason · {}", field("rationale")))
                    .child(format!("Candidate · {}", field("candidate_revision")));
                if let Some(statement) = r["statement"].as_str() {
                    let message = statement.to_owned();
                    panel = panel.child(
                        button("library-copy-statement", "Copy signature request", chrome)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    message.clone(),
                                ))
                            })),
                    );
                }
                actions.extend([("confirm", "Confirm this change"), ("discard", "Discard")]);
            } else {
                actions.push(("pending", "Pending proposals"));
                if page.query.operation == "review" && !page.items.is_empty() {
                    if let Some(allowed) = r["actions"].as_array() {
                        panel = panel.child(format!(
                            "Current stage · {}",
                            r["editorial"].as_str().unwrap_or_default()
                        ));
                        for (action, label) in [
                            ("propose", "Propose"),
                            ("correct", "Correct"),
                            ("amend", "Amend"),
                            ("submit", "Submit for review"),
                            ("return", "Return to draft"),
                            ("approve", "Review approval"),
                            ("withdraw", "Withdraw"),
                        ] {
                            if allowed.iter().any(|a| a.as_str() == Some(action)) {
                                actions.push((action, label));
                            }
                        }
                    } else {
                        actions.push(("inspect", "Edit or review this record"));
                    }
                }
                if r["after"].is_string() {
                    actions.push(("more", "Next proposals"));
                }
                if let Some(rows) = r["pending"].as_array() {
                    panel = panel.child(format!(
                        "{} pending shown · {} more",
                        rows.len(),
                        r["omitted"]
                    ));
                    for row in rows {
                        let Some(id) = row["id"].as_str() else {
                            continue;
                        };
                        let q = Query {
                            operation: "review",
                            text: id.to_owned(),
                            revision: Some(page.revision.clone()),
                            cursor: 0,
                        };
                        panel = panel.child(
                            button(
                                format!("library-proposal-{id}"),
                                format!(
                                    "{} · {}",
                                    row["editorial"].as_str().unwrap_or_default(),
                                    row["title"].as_str().unwrap_or(id)
                                ),
                                chrome,
                            )
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.load_page(q.clone(), cx)),
                            ),
                        );
                    }
                }
            }
        } else {
            return panel;
        }
        let mut buttons = div().flex().flex_wrap().gap_1();
        for (action, label) in actions {
            buttons = buttons.child(
                button(format!("library-control-{action}"), label, chrome).on_click(
                    cx.listener(move |this, _, window, cx| this.control(action, window, cx)),
                ),
            );
        }
        panel.child(buttons)
    }
}
