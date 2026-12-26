//! Navigation is bound to the displayed page. Never treat a source path or
//! prose from a search result as a command, record ID or URL.
use super::*;

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

impl Query {
    /// A number selects a visible item, never a record in a newer revision.
    pub fn for_input(
        input: &str,
        page: Option<&Page>,
        filter: Option<&(String, String)>,
    ) -> Result<Self, Failure> {
        if input.starts_with("aethyme://") {
            return Self::from_public_link(input).ok_or(Failure::Invalid);
        }
        let (command, term) = input.split_once(' ').unwrap_or(("", input));
        let term = term.trim();
        let operation = match command {
            "open" | "save" | "read" => "read",
            "list" => "context",
            "why" => "explain",
            "related" => "neighborhood",
            "impact" => "impact",
            "review" => "review",
            _ => "search",
        };
        if operation != "search" && command != "read" && term.bytes().all(|b| b.is_ascii_digit()) {
            let number: usize = term.parse().map_err(|_| Failure::Invalid)?;
            let page = page.ok_or(Failure::Invalid)?;
            let query = page.selection(number, operation).ok_or(Failure::Invalid)?;
            if filter.is_some_and(|f| !page.items[number - 1].facets().contains(f)) {
                return Err(Failure::Invalid);
            }
            return Ok(query);
        }
        let (operation, text) = if operation == "search" || matches!(command, "open" | "save") {
            ("search", input)
        } else {
            (operation, term)
        };
        Ok(Self {
            operation,
            text: text.into(),
            revision: None,
            cursor: 0,
        })
    }

    pub fn from_public_link(link: &str) -> Option<Self> {
        let (revision, id) = link.strip_prefix("aethyme://public/")?.split_once('/')?;
        (identifier(revision) && identifier(id)).then(|| Self {
            operation: "read",
            text: id.into(),
            revision: Some(revision.into()),
            cursor: 0,
        })
    }
}

impl Page {
    /// Displayed numbers stay stable when a filter hides earlier results.
    pub fn selection(&self, number: usize, operation: &'static str) -> Option<Query> {
        let record = self.items.get(number.checked_sub(1)?)?;
        if !matches!(
            operation,
            "read" | "impact" | "context" | "review" | "explain" | "neighborhood"
        ) || !identifier(&record.id)
            || !identifier(&self.revision)
        {
            return None;
        }
        Some(Query {
            operation,
            text: record.id.clone(),
            revision: Some(self.revision.clone()),
            cursor: 0,
        })
    }
}

impl Citation {
    pub fn source_label(&self) -> String {
        let span = match (self.start_line, self.end_line) {
            (Some(start), Some(end)) if end > start => format!(":{start}-{end}"),
            (Some(start), _) => format!(":{start}"),
            _ => String::new(),
        };
        format!(
            "{} · {} · {}{} · {} · {}",
            self.kind,
            self.origin.as_deref().unwrap_or("unknown origin"),
            self.path,
            span,
            self.source_revision.as_ref().unwrap_or(&self.revision),
            self.language.as_deref().unwrap_or("unknown language")
        )
    }

    pub fn facets(&self) -> Vec<(String, String)> {
        let mut fields = Vec::new();
        if let Some(domain) = &self.domain {
            // A response is byte-bounded, but copying every slash prefix can
            // multiply that bound quadratically. Keep up to eight ancestors.
            for (i, _) in domain.match_indices('/').filter(|(i, _)| *i > 0).take(8) {
                fields.push(("Domain".into(), domain[..i].into()));
            }
            if !domain.is_empty() {
                fields.push(("Domain".into(), domain.clone()));
            }
        }
        for (name, value) in [("Audience", &self.audience), ("Edition", &self.edition)] {
            if let Some(v) = value {
                fields.push((name.into(), v.clone()));
            }
        }
        fields
    }
}
