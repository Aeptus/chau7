//! What a system notification says. macOS shows three lines under the app
//! name: a bold title, a subtitle and up to about four lines of body. The
//! facts come from the event and from the tab it belongs to; [`layout`]
//! decides which fact goes on which line.

use crate::ai::event::AiEvent;

/// Longest body kept. macOS truncates long bodies on screen anyway, and the
/// full text stays in the agent's own tab.
const MAX_BODY_CHARS: usize = 280;

/// The facts a notification can show, already cleaned up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationParts {
    /// What happened, from the vocabulary: "Waiting for input", "Finished".
    pub status: String,
    /// The agent or tool: "Codex", "Claude".
    pub tool: String,
    /// The tab's name as the tab bar shows it. `None` when it would only
    /// repeat the tool or the repository (an unnamed "Codex" tab).
    pub tab: Option<String>,
    /// The repository the tab works in.
    pub repo: Option<String>,
    /// The agent's message, whitespace tidied and shortened; never empty
    /// (the vocabulary's default text stands in).
    pub message: String,
}

/// The three lines handed to the system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationText {
    pub title: String,
    pub subtitle: Option<String>,
    pub body: String,
}

/// Place the facts on the notification's lines.
///
/// The bold title answers "which agent, and does it need me?": the tab's
/// name (or the tool, for an unnamed tab) and the status. The subtitle says
/// where: the repository, then the tool when the title did not already name
/// it. The body is the agent's own message.
///
/// "Production: Waiting for input" / "Mockup \u{b7} Codex" / message.
pub fn layout(parts: &NotificationParts) -> NotificationText {
    let who = parts.tab.as_deref().unwrap_or(&parts.tool);
    let tool = parts.tab.is_some().then_some(parts.tool.as_str());
    let context: Vec<&str> = parts.repo.as_deref().into_iter().chain(tool).collect();
    NotificationText {
        title: format!("{who}: {}", parts.status),
        subtitle: (!context.is_empty()).then(|| context.join(" \u{b7} ")),
        body: parts.message.clone(),
    }
}

fn clean(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// The message with blank lines and runs of spaces removed, cut at a word
/// boundary when it is long.
fn tidy_message(message: &str) -> String {
    let lines: Vec<String> = message
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect();
    let text = lines.join("\n");
    if text.chars().count() <= MAX_BODY_CHARS {
        return text;
    }
    let cut: String = text.chars().take(MAX_BODY_CHARS).collect();
    let cut = cut
        .rsplit_once(char::is_whitespace)
        .map_or(cut.as_str(), |(head, _)| head);
    format!("{}\u{2026}", cut.trim_end())
}

impl AiEvent {
    /// The facts for this event, with the tab's name and repository when the
    /// event's tab is known.
    pub fn notification_parts(&self, tab: Option<&str>, repo: Option<&str>) -> NotificationParts {
        let tool = clean(Some(&self.tool)).unwrap_or_else(|| "Chau7".into());
        let repo = clean(repo);
        let tab = clean(tab).filter(|tab| {
            !tab.eq_ignore_ascii_case(&tool)
                && repo
                    .as_deref()
                    .is_none_or(|repo| !tab.eq_ignore_ascii_case(repo))
        });
        let entry = super::vocabulary::entry(&self.event_type);
        let status = entry
            .and_then(|entry| entry.title)
            .map(|(key, fallback)| crate::l10n::l(key, fallback))
            .unwrap_or_else(|| crate::l10n::l("aiEvent.title.update", "Update"));
        let mut message = tidy_message(&self.message);
        if message.is_empty() {
            message = entry
                .and_then(|entry| entry.body)
                .map(|(key, fallback)| crate::l10n::l(key, fallback))
                .unwrap_or_else(|| self.event_type.clone());
        }
        NotificationParts {
            status,
            tool,
            tab,
            repo,
            message,
        }
    }

    /// The notification for this event, laid out by [`layout`].
    pub fn notification_text(&self, tab: Option<&str>, repo: Option<&str>) -> NotificationText {
        layout(&self.notification_parts(tab, repo))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::event::AiEventSource;

    fn event(event_type: &str, tool: &str, message: &str) -> AiEvent {
        AiEvent::new(
            AiEventSource::codex(),
            event_type,
            tool,
            message,
            "2026-12-08T10:00:00Z",
        )
    }

    #[test]
    fn parts_carry_tab_and_repo_but_not_names_that_repeat() {
        let e = event("finished", "Codex", "PR #1250 is on main.");
        let parts = e.notification_parts(Some("Production"), Some("Mockup"));
        assert_eq!(parts.tab.as_deref(), Some("Production"));
        assert_eq!(parts.repo.as_deref(), Some("Mockup"));
        assert_eq!(parts.status, "Finished");
        assert_eq!(parts.message, "PR #1250 is on main.");
        // An unnamed tab is titled after its agent, or after its repository.
        assert_eq!(
            e.notification_parts(Some("codex"), Some("Mockup")).tab,
            None
        );
        assert_eq!(
            e.notification_parts(Some("Mockup"), Some("Mockup")).tab,
            None
        );
        assert_eq!(e.notification_parts(Some("  "), None).tab, None);
    }

    #[test]
    fn layout_puts_the_tab_and_status_first_and_where_below() {
        let e = event("permission", "Codex", "Run cargo test?");
        let text = e.notification_text(Some("Production"), Some("Mockup"));
        assert_eq!(
            text.title,
            format!("Production: {}", e.notification_parts(None, None).status)
        );
        assert_eq!(text.subtitle.as_deref(), Some("Mockup \u{b7} Codex"));
        assert_eq!(text.body, "Run cargo test?");

        // Unnamed tab: the tool leads the title and is not repeated below.
        let text = event("finished", "Codex", "").notification_text(Some("Codex"), Some("Mockup"));
        assert_eq!(text.title, "Codex: Finished");
        assert_eq!(text.subtitle.as_deref(), Some("Mockup"));

        // Named tab outside a repository.
        let text = event("finished", "Claude", "").notification_text(Some("Notes"), None);
        assert_eq!(text.subtitle.as_deref(), Some("Claude"));

        // Nothing known about the tab.
        let text = event("finished", "Codex", "Done!").notification_text(None, None);
        assert_eq!(text.title, "Codex: Finished");
        assert_eq!(text.subtitle, None);
        assert_eq!(text.body, "Done!");
    }

    #[test]
    fn message_is_tidied_shortened_and_never_empty() {
        let e = event("finished", "Codex", "  first   line \n\n\n second\tline  ");
        assert_eq!(
            e.notification_parts(None, None).message,
            "first line\nsecond line"
        );
        let long = "word ".repeat(100);
        let message = event("finished", "Codex", &long)
            .notification_parts(None, None)
            .message;
        assert!(message.chars().count() <= MAX_BODY_CHARS + 1, "{message}");
        assert!(message.ends_with("word\u{2026}"), "{message}");
        assert_eq!(
            event("finished", "Codex", "")
                .notification_parts(None, None)
                .message,
            "Done."
        );
        assert_eq!(
            event("custom_kind", "Codex", "")
                .notification_parts(None, None)
                .message,
            "custom_kind"
        );
    }
}
