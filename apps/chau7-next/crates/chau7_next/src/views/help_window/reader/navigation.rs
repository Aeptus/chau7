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
            "cancel" => {
                room.reset();
                cx.notify();
                return;
            }
            "back" => {
                if room.page.is_some() {
                    room.history.pop();
                }
                room.history.pop()
            }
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
                    || text == "back"
                    || text == "health"
                    || text == "telemetry"
                    || text == "saved" =>
            {
                let command = match text.as_str() {
                    "back" => "back",
                    "next" => "next",
                    "health" => "health",
                    "telemetry" => "telemetry",
                    _ => "saved",
                };
                self.library_action(command, cx);
                return;
            }
            "search" if text.is_empty() => None,
            "search" if text.starts_with("aethyme://") => {
                let Some((revision, id)) = text
                    .strip_prefix("aethyme://public/")
                    .and_then(|s| s.split_once('/'))
                    .filter(|(rev, id)| {
                        !rev.is_empty()
                            && !id.is_empty()
                            && rev.len() <= 256
                            && id.len() <= 256
                            && rev
                                .bytes()
                                .chain(id.bytes())
                                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    })
                else {
                    room.reset();
                    room.error = Some(Failure::Invalid);
                    cx.notify();
                    return;
                };
                Some(Query {
                    operation: "read",
                    text: id.into(),
                    revision: Some(revision.into()),
                    cursor: 0,
                })
            }
            "search" => {
                let (op, term) = text.split_once(' ').unwrap_or(("", &text));
                let (operation, request) = match op {
                    "review" => ("review", term),
                    "read" => ("read", term),
                    "impact" => ("impact", term),
                    "list" => ("context", term),
                    _ => ("search", text.as_str()),
                };
                Some(Query {
                    operation,
                    text: request.to_string(),
                    revision: None,
                    cursor: 0,
                })
            }
            _ => Some(Query {
                operation: action,
                text,
                revision: None,
                cursor: 0,
            }),
        };
        if let Some(query) = query {
            self.load_page(query, cx);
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
            (
                "next",
                "Next",
                room.page.as_ref().is_some_and(|p| p.next.is_some()),
            ),
            ("health", "Health", true),
            ("telemetry", "Timing", true),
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
        bar
    }
}
