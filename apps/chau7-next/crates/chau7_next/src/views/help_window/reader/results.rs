use super::*;
use chau7_next_core::library::Citation;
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
                Failure::Invalid => "Enter a shorter search or check the record ID.",
                Failure::Timeout => "Aethyme timed out. Try again or choose a bundled topic.",
                _ => {
                    "Library unavailable. Choose a bundled topic or check the Aethyme installation."
                }
            };
            return Some(panel.child(message).into_any_element());
        }
        let page = room.page.as_ref()?;
        panel = panel
            .child(div().font_weight(FontWeight::BOLD).child(format!(
                "Library · {}   {}",
                page.query.operation, page.query.text
            )))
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
        for row in &page.diagnostics {
            panel = panel.child(row.clone());
        }
        if page.items.is_empty() && page.diagnostics.is_empty() {
            panel = panel.child("No evidence returned.");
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
        for (i, c) in page.items.iter().enumerate() {
            let facets = facets(c);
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
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{} · {}", c.status, c.title)),
                )
                .child(c.excerpt.clone())
                .child(div().text_xs().text_color(chrome.text_muted).child(format!(
                    "{} · {} · {}{} · {}",
                    c.kind,
                    c.id,
                    c.path,
                    c.start_line.map(|l| format!("#{l}")).unwrap_or_default(),
                    c.source_revision.as_ref().unwrap_or(&c.revision)
                )));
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
            for (op, label) in [
                ("read", "Open"),
                ("context", "Reading list"),
                ("impact", "Impact"),
                ("review", "Review"),
                ("save", "Save"),
            ] {
                let query = Query {
                    operation: if op == "save" { "read" } else { op },
                    text: c.id.clone(),
                    revision: Some(page.revision.clone()),
                    cursor: 0,
                };
                buttons = buttons.child(
                    button(
                        SharedString::from(format!("library-{op}-{i}")),
                        label,
                        chrome,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if op == "save" {
                            if let Some(r) = this.room.as_mut() {
                                r.bookmarks.retain(|q| q != &query);
                                if r.bookmarks.len() >= 24 {
                                    r.bookmarks.remove(0);
                                }
                                r.bookmarks.push(query.clone());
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
                    let query = Query {
                        operation: "read",
                        text: id.clone(),
                        revision: Some(page.revision.clone()),
                        cursor: 0,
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

fn facets(item: &Citation) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    if let Some(domain) = &item.domain {
        for (i, _) in domain
            .match_indices('/')
            .chain(std::iter::once((domain.len(), "")))
        {
            if i > 0 {
                fields.push(("Domain".into(), domain[..i].into()));
            }
        }
    }
    for (name, value) in [("Audience", &item.audience), ("Edition", &item.edition)] {
        if let Some(v) = value {
            fields.push((name.into(), v.clone()));
        }
    }
    fields
}
