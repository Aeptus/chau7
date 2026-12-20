use super::*;

impl HelpView {
    pub(in super::super) fn library_results(
        &self,
        chrome: Chrome,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let room = self.room.as_ref()?;
        let mut panel = div().flex().flex_col().gap_3().text_sm();
        if room.pending.is_some() {
            return Some(panel.child("Loading library…").into_any_element());
        }
        if let Some(error) = &room.error {
            let message = match error {
                Failure::Stale => "This edition changed. Search again to read the new revision.",
                Failure::Incompatible => {
                    "Update Aethyme and Chau7 together to read this collection."
                }
                Failure::Denied => "Access denied. Ask the collection owner to review access.",
                Failure::Cancelled => "Request cancelled.",
                Failure::Invalid => "Check the search length, visible result number or record ID.",
                Failure::Timeout => "Aethyme timed out. Try again or choose a bundled topic.",
                _ => {
                    "Library unavailable. Choose a bundled topic or check the Aethyme installation."
                }
            };
            return Some(
                panel
                    .child(observed(div().id("library-error").child(message)))
                    .into_any_element(),
            );
        }
        let page = room.page.as_ref()?;
        panel = panel
            .child(observed(
                div()
                    .id("library-page-header")
                    .font_weight(FontWeight::BOLD)
                    .child(format!(
                        "Library · {}   {}",
                        page.query.operation, page.query.text
                    )),
            ))
            .child(div().text_xs().text_color(chrome.text_muted).child(format!(
                "{} · {} ms · {} B · {}",
                page.revision.chars().take(12).collect::<String>(),
                page.elapsed_ms,
                page.response_bytes,
                if page.partial {
                    "Partial evidence"
                } else {
                    "Public evidence"
                }
            )));
        panel = panel.child(self.operator_panel(room, page, chrome, cx));
        for row in &page.diagnostics {
            panel = panel.child(row.clone());
        }
        if page.items.is_empty() && !matches!(page.query.operation, "health" | "telemetry") {
            panel = panel.child("No evidence returned.");
        }
        if !page.items.is_empty() {
            panel = panel.child("For records with an Open button, type open 1, list 1, why 1, related 1, impact 1, review 1 or save 1. Use the displayed result number.");
        }
        if let Some((key, value)) = &room.filter {
            panel = panel.child(
                button("library-clear", format!("{key} · {value}   ×"), chrome).on_click(
                    cx.listener(|this, _, _, cx| {
                        if let Some(r) = this.room.as_mut() {
                            r.filter = None;
                        }
                        cx.notify();
                    }),
                ),
            );
        }
        if !room.review_selection.is_empty() {
            let mut actions = div().flex().flex_wrap().gap_1().child(format!(
                "{} citations selected",
                room.review_selection.len()
            ));
            for (action, label) in [
                (handoff::ReviewAction::Summarize, "Summarize"),
                (handoff::ReviewAction::VerifyClaims, "Verify claims"),
                (handoff::ReviewAction::FindGaps, "Find gaps"),
                (handoff::ReviewAction::DraftQuestions, "Draft questions"),
            ] {
                actions = actions.child(
                    button(format!("review-action-{label}"), label, chrome).on_click(cx.listener(
                        move |this, _, _, cx| {
                            if let Some(room) = this.room.as_mut()
                                && let Some(page) = room.page.as_ref()
                            {
                                room.destination = None;
                                room.delivery_status = None;
                                room.review_action = None;
                                match handoff::prepare_preview(
                                    action,
                                    &page.query,
                                    &page.revision,
                                    &page.items,
                                    &room.review_selection,
                                ) {
                                    Ok(packet) => {
                                        room.review_action = Some(action);
                                        room.review_preview = Some(packet.text);
                                    }
                                    Err(error) => room.review_preview = Some(error.into()),
                                }
                            }
                            cx.notify();
                        },
                    )),
                );
            }
            actions = actions.child(
                button("review-clear", "Clear", chrome).on_click(cx.listener(|this, _, _, cx| {
                    if let Some(room) = this.room.as_mut() {
                        room.review_selection.clear();
                        room.review_preview = None;
                        room.review_action = None;
                        room.destination = None;
                        room.delivery_status = None;
                    }
                    cx.notify();
                })),
            );
            panel = panel.child(actions);
        }
        if let Some(preview) = &room.review_preview {
            panel = panel
                .child(
                    div()
                        .id("review-preview")
                        .max_h(px(180.))
                        .overflow_y_scroll()
                        .rounded_md()
                        .border_1()
                        .border_color(chrome.border)
                        .p_2()
                        .child(preview.clone()),
                )
                .child(
                    button("review-copy-preview", "Copy review preview", chrome).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if let Some(preview) =
                                this.room.as_ref().and_then(|r| r.review_preview.as_ref())
                            {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    preview.clone(),
                                ));
                            }
                        }),
                    ),
                );
        }
        if room.review_action.is_some() && room.review_preview.is_some() {
            panel = panel.child(self.delivery_controls(room, chrome, cx));
        }
        for (i, c) in page.items.iter().enumerate() {
            let facets = c.facets();
            if room
                .filter
                .as_ref()
                .is_some_and(|choice| !facets.contains(choice))
            {
                continue;
            }
            let mut card = div()
                .flex()
                .flex_col()
                .gap_2()
                .rounded_md()
                .border_1()
                .border_color(chrome.border)
                .p_3()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{}. {} · {}",
                    i + 1,
                    c.status,
                    c.title
                )))
                .child(c.excerpt.clone())
                .child(
                    div()
                        .text_xs()
                        .text_color(chrome.text_muted)
                        .child(c.source_label()),
                );
            let mut buttons = div().flex().flex_wrap().gap_1();
            for (j, pair) in facets.into_iter().enumerate() {
                buttons = buttons.child(
                    button(
                        SharedString::from(format!("filter-{i}-{j}")),
                        format!("{} · {}", pair.0, pair.1),
                        chrome,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(r) = this.room.as_mut() {
                            r.filter = Some(pair.clone());
                        }
                        cx.notify();
                    })),
                );
            }
            let Some(target) = page.selection(i + 1, "read") else {
                panel =
                    panel
                        .child(card.child(buttons).child(
                            "Source reference only. Verify this passage in the cited file.",
                        ));
                continue;
            };
            card = card.child(target.text.clone());
            let selected = room.review_selection.contains(&c.id);
            let citation_id = c.id.clone();
            buttons = buttons.child(
                button(
                    format!("review-select-{i}"),
                    if selected {
                        "Selected for review"
                    } else {
                        "Select for review"
                    },
                    chrome,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(room) = this.room.as_mut() {
                        if room.review_selection.contains(&citation_id) {
                            room.review_selection.retain(|id| id != &citation_id);
                        } else if room.review_selection.len() < handoff::MAX_CITATIONS {
                            room.review_selection.push(citation_id.clone());
                        }
                        room.review_preview = None;
                        room.review_action = None;
                        room.destination = None;
                        room.delivery_status = None;
                    }
                    cx.notify();
                })),
            );
            for (op, label) in [
                ("read", "Open"),
                ("context", "Reading list"),
                ("explain", "Explain"),
                ("neighborhood", "Related"),
                ("impact", "Impact"),
                ("review", "Review"),
                ("save", "Save"),
            ] {
                let mut query = target.clone();
                if op != "save" {
                    query.operation = op;
                }
                buttons = buttons.child(
                    button(
                        SharedString::from(format!("library-{op}-{i}")),
                        label,
                        chrome,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if op == "save" {
                            if let Some(r) = this.room.as_mut() {
                                r.save(query.clone());
                            }
                            cx.notify();
                        } else {
                            this.load_page(query.clone(), cx);
                        }
                    })),
                );
            }
            let link = format!("aethyme://public/{}/{}", page.revision, c.id);
            buttons = buttons.child(
                button(SharedString::from(format!("link-{i}")), "Copy link", chrome).on_click(
                    cx.listener(move |_, _, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(link.clone()))
                    }),
                ),
            );
            card = card.child(buttons);
            if page.query.operation == "read" {
                for (j, id) in c.relations.iter().take(12).enumerate() {
                    let Some(query) = Query::from_public_link(&format!(
                        "aethyme://public/{}/{id}",
                        page.revision
                    )) else {
                        continue;
                    };
                    card = card.child(
                        button(
                            SharedString::from(format!("relation-{i}-{j}")),
                            format!("Related · {id}"),
                            chrome,
                        )
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.load_page(query.clone(), cx)),
                        ),
                    );
                }
            }
            panel = panel.child(card);
        }
        Some(panel.into_any_element())
    }
}
