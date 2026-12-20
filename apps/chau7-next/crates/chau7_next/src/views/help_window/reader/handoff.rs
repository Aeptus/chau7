//! Explicit, bounded handoff from a reading-room page to one intended tab.
//! This module builds review text only; it never sends or executes it.

use chau7_next_core::library::{Citation, Query};

pub(super) const MAX_CITATIONS: usize = 8;
pub(super) const MAX_EXCERPT_BYTES: usize = 1200;
const MAX_HANDOFF_BYTES: usize = 12_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Target {
    pub tab_id: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Handoff {
    pub tab_id: String,
    pub revision: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReviewAction {
    Summarize,
    VerifyClaims,
    FindGaps,
    DraftQuestions,
}

impl ReviewAction {
    fn instruction(self) -> &'static str {
        match self {
            Self::Summarize => {
                "Summarize the selected source material. Separate direct evidence from interpretation."
            }
            Self::VerifyClaims => {
                "Check the claims against the cited source material. Mark each supported, contradicted, or unresolved."
            }
            Self::FindGaps => {
                "Identify important gaps, assumptions, and evidence that would change the conclusion."
            }
            Self::DraftQuestions => {
                "Draft concise questions for a human reviewer to resolve from this material."
            }
        }
    }
}

/// Build a preview tied to the exact tab and page revision the user selected.
/// Call again at confirmation time with live values; stale state is rejected.
pub(super) fn prepare(
    action: ReviewAction,
    target: &Target,
    live_target: &Target,
    query: &Query,
    page_revision: &str,
    citations: &[Citation],
    selected_ids: &[String],
) -> Result<Handoff, &'static str> {
    if target != live_target {
        return Err("The intended tab changed. Select it again.");
    }
    let mut handoff = prepare_preview(action, query, page_revision, citations, selected_ids)?;
    handoff.tab_id = target.tab_id.clone();
    Ok(handoff)
}

pub(super) fn prepare_preview(
    action: ReviewAction,
    query: &Query,
    page_revision: &str,
    citations: &[Citation],
    selected_ids: &[String],
) -> Result<Handoff, &'static str> {
    if query.revision.as_deref() != Some(page_revision) {
        return Err("The reading page revision changed. Refresh the selection.");
    }
    if selected_ids.is_empty() || selected_ids.len() > MAX_CITATIONS {
        return Err("Select between one and eight citations.");
    }
    let mut text = format!(
        "Review request (manual; do not execute commands)\n{}\n\nSource query: {}\nPage revision: {}\n\n",
        action.instruction(),
        query.text,
        page_revision
    );
    for id in selected_ids {
        let c = citations
            .iter()
            .find(|c| &c.id == id)
            .ok_or("A selected citation is no longer available.")?;
        if c.revision != page_revision {
            return Err("A citation belongs to a different revision.");
        }
        let excerpt: String = c.excerpt.chars().take(MAX_EXCERPT_BYTES).collect();
        let part = format!(
            "[{}] {} — {}:{}-{}\n{}\n\n",
            c.id,
            c.title,
            c.path,
            c.start_line.unwrap_or(1),
            c.end_line.unwrap_or(c.start_line.unwrap_or(1)),
            excerpt
        );
        if text.len() + part.len() > MAX_HANDOFF_BYTES {
            return Err("Selected material exceeds the handoff size limit.");
        }
        text.push_str(&part);
    }
    Ok(Handoff {
        tab_id: String::new(),
        revision: page_revision.to_owned(),
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn citation(id: &str, rev: &str, excerpt: &str) -> Citation {
        Citation {
            id: id.into(),
            title: "Source".into(),
            path: "src/lib.rs".into(),
            start_line: Some(3),
            end_line: Some(4),
            status: "ok".into(),
            kind: "source".into(),
            revision: rev.into(),
            source_revision: None,
            language: None,
            origin: None,
            excerpt: excerpt.into(),
            edition: None,
            domain: None,
            audience: None,
            relations: vec![],
        }
    }
    fn query() -> Query {
        Query {
            operation: "read",
            text: "topic".into(),
            revision: Some("r1".into()),
            cursor: 0,
        }
    }
    fn target() -> Target {
        Target {
            tab_id: "tab-1".into(),
            revision: "tab-r1".into(),
        }
    }

    #[test]
    fn handoff_requires_same_live_target_and_page_revision() {
        let ids = vec!["c1".into()];
        assert!(
            prepare(
                ReviewAction::VerifyClaims,
                &target(),
                &Target {
                    tab_id: "tab-2".into(),
                    ..target()
                },
                &query(),
                "r1",
                &[citation("c1", "r1", "evidence")],
                &ids
            )
            .is_err()
        );
        assert!(
            prepare(
                ReviewAction::VerifyClaims,
                &target(),
                &target(),
                &query(),
                "r2",
                &[citation("c1", "r2", "evidence")],
                &ids
            )
            .is_err()
        );
    }
    #[test]
    fn handoff_is_citation_bounded_and_contains_no_execution() {
        let ids = vec!["c1".into()];
        let h = prepare(
            ReviewAction::FindGaps,
            &target(),
            &target(),
            &query(),
            "r1",
            &[citation("c1", "r1", &"x".repeat(2000))],
            &ids,
        )
        .unwrap();
        assert_eq!(h.tab_id, "tab-1");
        assert!(h.text.len() < 4000);
        assert!(h.text.contains("manual; do not execute commands"));
    }
}
