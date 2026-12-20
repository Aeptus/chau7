use super::*;

impl HelpView {
    pub(in super::super) fn library_action(
        &mut self,
        action: &'static str,
        cx: &mut Context<Self>,
    ) {
        let text = self.search.read(cx).value().trim().to_owned();
        let Some(room) = self.room.as_mut() else {
            return;
        };
        let query = match action {
            "clear-history" => {
                room.history.clear();
                room.forward.clear();
                persistence::save(&room.state_path, &room.bookmarks, &room.history);
                cx.notify();
                return;
            }
            "clear-saved" => {
                room.bookmarks.clear();
                persistence::save(&room.state_path, &room.bookmarks, &room.history);
                cx.notify();
                return;
            }
            "cancel" => {
                room.reset();
                cx.notify();
                return;
            }
            "back" => {
                if room.page.is_none() {
                    room.history.last().cloned()
                } else if room.history.len() > 1 {
                    if let Some(current) = room.history.pop() {
                        room.forward.push(current);
                    }
                    room.history.last().cloned()
                } else {
                    None
                }
            }
            "forward" => room
                .forward
                .pop()
                .inspect(|query| room.history.push(query.clone())),
            "next" => room.page.as_ref().and_then(|p| {
                Some(Query {
                    revision: Some(p.revision.clone()),
                    cursor: p.next?,
                    ..p.query.clone()
                })
            }),
            "saved" => room.bookmarks.last().cloned(),
            "search"
                if text == "next"
                    || text == "forward"
                    || text == "back"
                    || text == "health"
                    || text == "telemetry"
                    || text == "saved"
                    || text == "close" =>
            {
                let command = match text.as_str() {
                    "close" => "cancel",
                    "back" => "back",
                    "forward" => "forward",
                    "next" => "next",
                    "health" => "health",
                    "telemetry" => "telemetry",
                    _ => "saved",
                };
                self.library_action(command, cx);
                return;
            }
            "search" if text.is_empty() => None,
            "search" => match Query::for_input(&text, room.page.as_ref(), room.filter.as_ref()) {
                Ok(query) if query.operation == "read" && text.starts_with("save ") => {
                    room.save(query);
                    cx.notify();
                    return;
                }
                Ok(query) => Some(query),
                Err(error) => {
                    room.reset();
                    room.error = Some(error);
                    cx.notify();
                    return;
                }
            },
            _ => Some(Query {
                operation: action,
                text,
                revision: None,
                cursor: 0,
            }),
        };
        if let Some(query) = query {
            if action == "back" || action == "forward" {
                self.load_page_with_history(query, false, cx);
            } else {
                self.load_page(query, cx);
            }
        }
    }

    pub(in super::super) fn toolbar(&self, chrome: Chrome, cx: &mut Context<Self>) -> gpui::Div {
        let mut bar = div().flex().flex_wrap().gap_1();
        let Some(room) = &self.room else {
            return bar;
        };
        for (command, label, enabled) in [
            ("search", "Library", true),
            (
                "back",
                "Back",
                room.history.len() > usize::from(room.page.is_some()),
            ),
            ("saved", "Saved", !room.bookmarks.is_empty()),
            ("clear-saved", "Clear saved", !room.bookmarks.is_empty()),
            (
                "clear-history",
                "Clear history",
                !room.history.is_empty() || !room.forward.is_empty(),
            ),
            ("forward", "Forward", !room.forward.is_empty()),
            (
                "next",
                "Next",
                room.page.as_ref().is_some_and(|p| p.next.is_some()),
            ),
            ("health", "Health", true),
            ("telemetry", "Timing & quality", true),
            (
                "cancel",
                "Close",
                room.pending.is_some() || room.page.is_some() || room.error.is_some(),
            ),
        ] {
            if enabled {
                bar = bar.child(
                    button(
                        SharedString::from(format!("library-{command}")),
                        crate::l10n::tr(label),
                        chrome,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.library_action(command, cx))),
                );
            }
        }
        for (index, query) in room.bookmarks.iter().cloned().enumerate() {
            bar = bar.child(
                button(
                    SharedString::from(format!("library-bookmark-{index}")),
                    format!(
                        "Saved {} · {}",
                        index + 1,
                        query.text.chars().take(36).collect::<String>()
                    ),
                    chrome,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.load_page(query.clone(), cx))),
            );
        }
        bar
    }
}
