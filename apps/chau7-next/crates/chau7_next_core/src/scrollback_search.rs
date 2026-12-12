//! Find in scrollback with the find panel's options
//! (`TerminalSessionModel.updateSearch`): plain text or regex, case
//! sensitive or not, whole words only or not, at most 400 matches and 12
//! preview lines.

use std::ops::Range;

/// `maxMatches` in `refreshSearch`.
pub const MAX_MATCHES: usize = 400;
/// `maxPreviewLines` in `refreshSearch`.
pub const MAX_PREVIEW_LINES: usize = 12;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Preview {
    pub text: String,
    /// UTF-8 byte ranges for styled text, distinct from grid columns.
    pub highlights: Vec<Range<usize>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchSummary {
    /// (grid line, column range in characters).
    pub matches: Vec<(i32, Range<usize>)>,
    /// Text of the first matching lines, in order, each once.
    pub preview: Vec<Preview>,
    /// "Invalid regex" when the pattern does not compile.
    pub error: Option<String>,
}

/// The find panel's toggles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    pub regex: bool,
    pub whole_word: bool,
}

/// Search `lines` (grid line number, text).
pub fn search(
    lines: &[(i32, String)],
    query: &str,
    case_sensitive: bool,
    regex: bool,
) -> SearchSummary {
    search_with(
        lines,
        query,
        SearchOptions {
            case_sensitive,
            regex,
            whole_word: false,
        },
    )
}

/// Search `lines` with all options. Whole word wraps the pattern (escaped
/// unless regex is on) in `\b` boundaries.
pub fn search_with(lines: &[(i32, String)], query: &str, options: SearchOptions) -> SearchSummary {
    search_lines(
        lines.iter().map(|(line, text)| (*line, text)),
        query,
        options,
    )
}

/// Fetch terminal rows only after compilation, stopping at the match cap.
pub fn search_lines<T: AsRef<str>>(
    lines: impl IntoIterator<Item = (i32, T)>,
    query: &str,
    options: SearchOptions,
) -> SearchSummary {
    let mut summary = SearchSummary::default();
    if query.is_empty() {
        return summary;
    }
    let body = if options.regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    let pattern = if options.whole_word {
        format!(r"\b(?:{body})\b")
    } else {
        body
    };
    let Ok(re) = regex::RegexBuilder::new(&pattern)
        .case_insensitive(!options.case_sensitive)
        .build()
    else {
        summary.error = Some("Invalid regex".into());
        return summary;
    };
    for (line, row) in lines {
        let text = row.as_ref();
        let mut highlights = Vec::new();
        let mut byte = 0;
        let mut column = 0;
        for m in re.find_iter(text).filter(|m| !m.is_empty()) {
            let start = column + text[byte..m.start()].chars().count();
            column = start + m.as_str().chars().count();
            byte = m.end();
            summary.matches.push((line, start..column));
            if summary.preview.len() < MAX_PREVIEW_LINES {
                highlights.push(m.range());
            }
            if summary.matches.len() == MAX_MATCHES {
                break;
            }
        }
        if !highlights.is_empty() {
            summary.preview.push(Preview {
                text: text.to_owned(),
                highlights,
            });
        }
        if summary.matches.len() == MAX_MATCHES {
            break;
        }
    }
    summary
}

/// Scroll only when the match is outside the viewport. A session refresh
/// emits output, which would otherwise schedule another search indefinitely.
pub fn scroll_delta(line: i32, rows: i32, offset: i32) -> Option<i32> {
    if rows <= 0 || (0..rows).contains(&(line + offset)) {
        return None;
    }
    let delta = (rows / 2 - line).max(0) - offset;
    (delta != 0).then_some(delta)
}

/// Delay before refreshing matches after new output, by buffer size in
/// lines (`scheduleSearchRefresh`: 50, 100 or 150 ms).
pub fn refresh_debounce_ms(buffer_lines: usize) -> u64 {
    if buffer_lines < 1000 {
        50
    } else if buffer_lines < 5000 {
        100
    } else {
        150
    }
}

/// Command search is always literal and case insensitive.
pub fn command_previews(lines: Vec<String>, query: &str) -> Vec<Preview> {
    let pattern = regex::RegexBuilder::new(&regex::escape(query))
        .case_insensitive(true)
        .build()
        .ok();
    lines
        .into_iter()
        .map(|text| {
            let highlights = pattern
                .iter()
                .flat_map(|re| re.find_iter(&text))
                .filter(|m| !m.is_empty())
                .take(MAX_MATCHES)
                .map(|m| m.range())
                .collect();
            Preview { text, highlights }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines() -> Vec<(i32, String)> {
        vec![
            (-2, "Error: foo error".to_string()),
            (0, "ok".to_string()),
            (1, "é error".to_string()),
        ]
    }

    #[test]
    fn plain_case_insensitive_and_sensitive() {
        let s = search(&lines(), "error", false, false);
        assert_eq!(s.matches, vec![(-2, 0..5), (-2, 11..16), (1, 2..7)]);
        assert_eq!(
            s.preview
                .iter()
                .map(|p| p.text.as_str())
                .collect::<Vec<_>>(),
            vec!["Error: foo error", "é error"]
        );
        let s = search(&lines(), "Error", true, false);
        assert_eq!(s.matches, vec![(-2, 0..5)]);
    }

    #[test]
    fn regex_and_invalid_regex() {
        let s = search(&lines(), "f.o", false, true);
        assert_eq!(s.matches, vec![(-2, 7..10)]);
        // Without regex, "." is literal.
        assert!(search(&lines(), "f.o", false, false).matches.is_empty());
        let s = search(&lines(), "(", false, true);
        assert_eq!(s.error.as_deref(), Some("Invalid regex"));
        assert!(s.matches.is_empty());
    }

    #[test]
    fn caps_matches_and_preview() {
        let many: Vec<(i32, String)> = (0..500).map(|i| (i, "x".to_string())).collect();
        let s = search(&many, "x", false, false);
        assert_eq!(s.matches.len(), MAX_MATCHES);
        assert_eq!(s.preview.len(), MAX_PREVIEW_LINES);
    }

    #[test]
    fn preview_ranges_are_bytes_and_respect_options() {
        let options = SearchOptions {
            regex: true,
            whole_word: true,
            ..Default::default()
        };
        let s = search_lines([(1, "é foo food 🦀 FOO")], "f.o", options);
        assert_eq!(s.matches, vec![(1, 2..5), (1, 13..16)]);
        assert_eq!(s.preview[0].highlights, vec![3..6, 17..20]);
        assert_eq!(
            command_previews(vec!["é F.O foo".into()], "f.o")[0].highlights,
            vec![3..6]
        );
    }

    #[test]
    fn avoids_unneeded_row_reads() {
        let unread =
            || std::iter::from_fn(|| -> Option<(i32, String)> { panic!("unexpected row read") });
        let options = SearchOptions {
            regex: true,
            ..Default::default()
        };
        assert!(search_lines(unread(), "(", options).error.is_some());
        assert!(search_lines(unread(), "", options).matches.is_empty());
        let rows = std::iter::once((0, "x".repeat(MAX_MATCHES))).chain(unread());
        let s = search_lines(rows, "x", options);
        assert_eq!(s.preview[0].highlights.len(), MAX_MATCHES);
    }

    #[test]
    fn visible_matches_need_no_refresh_after_scrolling() {
        assert_eq!(scroll_delta(-10, 5, 10), None);
        assert_eq!(scroll_delta(-6, 5, 10), None);
        assert_eq!(scroll_delta(-11, 5, 10), Some(3));
        assert_eq!(scroll_delta(-5, 5, 10), Some(-3));
        assert_eq!(scroll_delta(4, 5, 10), Some(-10));
        assert_eq!(scroll_delta(4, 5, 0), None);
        assert_eq!(scroll_delta(-1, 0, 0), None);
    }

    #[test]
    fn whole_word_and_debounce() {
        let lines = vec![
            (-2, "Error: foo error".to_string()),
            (-1, "errors everywhere".to_string()),
        ];
        let word = SearchOptions {
            whole_word: true,
            ..Default::default()
        };
        assert_eq!(
            search_with(&lines, "error", word).matches,
            vec![(-2, 0..5), (-2, 11..16)]
        );
        let re = SearchOptions {
            regex: true,
            ..Default::default()
        };
        assert_eq!(
            search_with(&lines, "err\\w+", re).matches,
            vec![(-2, 0..5), (-2, 11..16), (-1, 0..6)]
        );
        // Plain text with whole word escapes regex characters.
        let text = vec![(0, "a.b axb".to_string())];
        assert_eq!(search_with(&text, "a.b", word).matches, vec![(0, 0..3)]);
        assert_eq!(refresh_debounce_ms(10), 50);
        assert_eq!(refresh_debounce_ms(2000), 100);
        assert_eq!(refresh_debounce_ms(9000), 150);
    }
}
