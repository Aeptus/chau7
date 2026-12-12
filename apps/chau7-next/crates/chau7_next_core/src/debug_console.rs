//! Pure logic of the Debug Console (`Debug/DebugConsoleView.swift`): number
//! and duration formats, event colors, tab labels and analytics.
//!
//! The window and its tabs are in `chau7_next/src/debug/`. Modules that own a
//! data source (telemetry, proxy analytics) fill the shapes
//! defined here through the registration API of that module.

use crate::telemetry::consumption::{ProviderConsumptionStats, TabTokenConsumption};

/// Meaning of a color; the UI maps it to the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Good,
    Warn,
    Bad,
    Info,
    Accent,
    Muted,
}

// ----- number formats ---------------------------------------------------------

/// `1.5M`, `2.3K`, `999` (`formatTokenCount`).
pub fn format_token_count(count: i64) -> String {
    if count >= 1_000_000 {
        format!("{:.1}M", count as f64 / 1_000_000.0)
    } else if count >= 1000 {
        format!("{:.1}K", count as f64 / 1000.0)
    } else {
        count.to_string()
    }
}

/// `1.5M`, `23K` (repos list: no decimals under a million).
pub fn format_repo_tokens(count: i64) -> String {
    if count >= 1_000_000 {
        format!("{:.1}M", count as f64 / 1_000_000.0)
    } else if count >= 1000 {
        format!("{:.0}K", count as f64 / 1000.0)
    } else {
        count.to_string()
    }
}

/// `$1.23`, `$0.012`, `$0.0012`, `--` for none (`formatCost`).
pub fn format_cost(cost: f64) -> String {
    if cost >= 1.0 {
        format!("${cost:.2}")
    } else if cost >= 0.01 {
        format!("${cost:.3}")
    } else if cost > 0.0 {
        format!("${cost:.4}")
    } else {
        "--".to_string()
    }
}

/// `1.5 MB` style size, "-" for zero (`formatBytes`).
pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "-".to_string();
    }
    file_size(bytes)
}

/// A file size like `ByteCountFormatter` (file style): `512 bytes`,
/// `1.5 KB`, `2 MB`.
pub fn file_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    let text = if value >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    format!("{} {}", text.trim_end_matches(".0"), UNITS[unit])
}

/// Size of a PTY log in the Health tab: `12KB`, `1.5MB` (`loadHealthData`).
pub fn format_log_size(size: u64) -> String {
    if size > 1024 * 1024 {
        format!("{:.1}MB", size as f64 / 1_048_576.0)
    } else {
        format!("{}KB", size / 1024)
    }
}

/// A PTY log over 10 MB is shown in red.
pub fn log_size_warns(size: u64) -> bool {
    size > 10 * 1024 * 1024
}

/// `3m ago` style, abbreviated (`RelativeDateTimeFormatter`, abbreviated).
pub fn relative_time(seconds_ago: i64) -> String {
    let s = seconds_ago.max(0);
    if s < 60 {
        "now".to_string()
    } else if s < 3600 {
        format!("{} min. ago", s / 60)
    } else if s < 86_400 {
        format!("{} hr. ago", s / 3600)
    } else if s < 86_400 * 30 {
        format!("{} days ago", s / 86_400)
    } else {
        format!("{} mo. ago", s / (86_400 * 30))
    }
}

// ----- events ---------------------------------------------------------------------

/// Color of an event type badge (`aiEventTypeColor`).
pub fn event_tone(event_type: &str) -> Tone {
    let normalized: String = event_type
        .trim()
        .to_lowercase()
        .replace('-', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_");
    match normalized.as_str() {
        "failed" | "error" | "context_limit" | "contextlimit" | "exit_failed" | "exitfailed" => {
            return Tone::Bad;
        }
        "permission" | "permission_request" | "permissionrequest" | "permission_prompt" => {
            return Tone::Warn;
        }
        "waiting_input" | "waitinginput" | "idle_prompt" | "idleprompt" | "input_required"
        | "attention_required" | "attentionrequired" | "notification" | "needs_attention"
        | "elicitation_dialog" | "idle" => return Tone::Warn,
        "finished" | "response_complete" | "responsecomplete" | "task_finished"
        | "taskfinished" => return Tone::Accent,
        _ => {}
    }
    let lower = event_type.to_lowercase();
    if lower.contains("tool") || lower.contains("process_") {
        Tone::Info
    } else {
        Tone::Muted
    }
}

/// Permission prompts are yellow in Swift, the other attention events orange.
pub fn event_is_permission(event_type: &str) -> bool {
    let lower = event_type.to_lowercase();
    lower.contains("permission")
}

// ----- tab labels -----------------------------------------------------------------

/// `Title · Disambiguator - repo` (`composedTabLabel`).
pub fn composed_tab_label(base: &str, repo: Option<&str>, disambiguator: Option<&str>) -> String {
    let title = match disambiguator {
        Some(d) if !d.is_empty() && !d.eq_ignore_ascii_case(base) => format!("{base} \u{b7} {d}"),
        _ => base.to_string(),
    };
    match repo {
        Some(repo) if !repo.is_empty() && !title.eq_ignore_ascii_case(repo) => {
            format!("{title} - {repo}")
        }
        _ => title,
    }
}

// ----- analytics --------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProxyStats {
    pub call_count: i64,
    pub total_tokens: i64,
    pub total_cost: f64,
    pub average_latency_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProxyProviderStat {
    pub provider: String,
    pub call_count: i64,
    pub total_tokens: i64,
    pub total_cost: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProxyDailyPoint {
    pub date: String,
    pub call_count: i64,
    pub total_tokens: i64,
    pub total_cost: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProxyCall {
    pub provider: String,
    pub model: String,
    pub total_tokens: i64,
    pub formatted_cost: String,
    pub formatted_latency: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DailyRunCost {
    pub date: String,
    pub cost: f64,
    pub tokens: i64,
    pub priced_run_count: i64,
    pub total_run_count: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RepoAnalytics {
    pub path: String,
    pub name: String,
    pub total_commands: i64,
    /// 0 to 1.
    pub success_rate: f64,
    pub total_runs: i64,
    pub total_tokens: i64,
    pub total_cost: f64,
    pub providers: Vec<String>,
    pub top_tools: Vec<(String, i64)>,
    /// Seconds since the last command or run, when known.
    pub last_activity_ago: Option<i64>,
}

/// Data of the Analytics tab. Each part is filled by the module that owns it
/// (proxy analytics store, telemetry store, repository statistics).
#[derive(Debug, Clone, Default)]
pub struct AnalyticsData {
    pub proxy_stats: ProxyStats,
    pub proxy_providers: Vec<ProxyProviderStat>,
    pub proxy_daily: Vec<ProxyDailyPoint>,
    pub proxy_recent: Vec<ProxyCall>,
    pub run_providers: Vec<ProviderConsumptionStats>,
    pub run_tabs: Vec<TabTokenConsumption>,
    pub run_daily: Vec<DailyRunCost>,
    pub run_count: i64,
    pub repos: Vec<RepoAnalytics>,
}

/// `$0.0123`, `$0.0123 partial`, `cost unavailable`, `no cost data`
/// (`runCostLabel`).
pub fn run_cost_label(cost: f64, priced: i64, missing: i64) -> String {
    if priced == 0 {
        return if missing > 0 {
            "cost unavailable"
        } else {
            "no cost data"
        }
        .to_string();
    }
    let prefix = format!("${cost:.4}");
    if missing > 0 {
        format!("{prefix} partial")
    } else {
        prefix
    }
}

/// Colors of a repo success rate: green over 90 %, yellow over 70 %.
pub fn success_tone(rate: f64) -> Tone {
    if rate > 0.9 {
        Tone::Good
    } else if rate > 0.7 {
        Tone::Warn
    } else {
        Tone::Bad
    }
}

// ----- changed files panel ------------------------------------------------------------

/// The summary line of `git diff --stat` (`" 1 file changed, 3 insertions(+)"`),
/// without surrounding spaces: the last line that says "changed"
/// (`GitDiffTracker.diffStat`).
pub fn diff_stat_summary(output: &str) -> Option<String> {
    output
        .lines()
        .rev()
        .find(|line| line.contains("changed"))
        .map(|line| line.trim().to_string())
}

/// Files matching the filter box, case-insensitive substring
/// (`localizedCaseInsensitiveContains`); an empty filter keeps all.
pub fn filter_files<'a>(files: &'a [String], query: &str) -> Vec<&'a String> {
    let query = query.to_lowercase();
    files
        .iter()
        .filter(|f| query.is_empty() || f.to_lowercase().contains(&query))
        .collect()
}

/// `"3 files"`, `"1 file"` (footer of the panel).
pub fn files_count_label(count: usize) -> String {
    format!("{count} file{}", if count == 1 { "" } else { "s" })
}

/// Window title: `"Changed Files (3)"`.
pub fn changed_files_title(count: usize) -> String {
    format!("Changed Files ({count})")
}

/// A short symbol for the kind of a file (`iconForFile`, the SF Symbols
/// mapped to text glyphs).
pub fn file_glyph(path: &str) -> &'static str {
    let ext = path
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "swift" => "S",
        "rs" => "R",
        "go" => "G",
        "ts" | "tsx" | "js" | "jsx" => "</>",
        "css" | "scss" => "#",
        "html" => "@",
        "json" | "yaml" | "yml" | "toml" => "{}",
        "md" => "M",
        "png" | "jpg" | "jpeg" | "svg" => "img",
        _ => "-",
    }
}

#[cfg(test)]
mod changed_files_tests {
    #[test]
    fn diff_stat_takes_the_summary_line() {
        let out = " src/a.rs | 4 +++-\n 1 file changed, 3 insertions(+), 1 deletion(-)\n";
        assert_eq!(
            super::diff_stat_summary(out).as_deref(),
            Some("1 file changed, 3 insertions(+), 1 deletion(-)")
        );
        assert_eq!(super::diff_stat_summary(""), None);
    }

    #[test]
    fn changed_files_filter_and_labels() {
        use super::*;
        let files = vec!["src/Main.rs".to_string(), "README.md".to_string()];
        assert_eq!(filter_files(&files, "").len(), 2);
        assert_eq!(filter_files(&files, "main"), vec![&files[0]]);
        assert!(filter_files(&files, "zzz").is_empty());
        assert_eq!(files_count_label(1), "1 file");
        assert_eq!(files_count_label(2), "2 files");
        assert_eq!(changed_files_title(3), "Changed Files (3)");
        assert_eq!(file_glyph("a/b.RS"), "R");
        assert_eq!(file_glyph("Makefile"), "-");
        assert_eq!(file_glyph("x.toml"), "{}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_formats() {
        assert_eq!(format_token_count(999), "999");
        assert_eq!(format_token_count(1500), "1.5K");
        assert_eq!(format_token_count(2_500_000), "2.5M");
        assert_eq!(format_repo_tokens(23_400), "23K");
        assert_eq!(format_cost(0.0), "--");
        assert_eq!(format_cost(0.0012), "$0.0012");
        assert_eq!(format_cost(0.0123), "$0.012");
        assert_eq!(format_cost(2.0), "$2.00");
        assert_eq!(format_log_size(2048), "2KB");
        assert_eq!(format_log_size(3 * 1024 * 1024), "3.0MB");
        assert!(log_size_warns(11 * 1024 * 1024));
        assert!(!log_size_warns(10 * 1024 * 1024));
    }

    #[test]
    fn file_sizes() {
        assert_eq!(format_bytes(0), "-");
        assert_eq!(format_bytes(512), "512 bytes");
        assert_eq!(format_bytes(1500), "1.5 KB");
        assert_eq!(format_bytes(2_000_000), "2 MB");
        assert_eq!(format_bytes(150_000), "150 KB");
    }

    #[test]
    fn relative_times() {
        assert_eq!(relative_time(30), "now");
        assert_eq!(relative_time(180), "3 min. ago");
        assert_eq!(relative_time(7200), "2 hr. ago");
    }

    #[test]
    fn event_colors() {
        assert_eq!(event_tone("failed"), Tone::Bad);
        assert_eq!(event_tone("finished"), Tone::Accent);
        assert_eq!(event_tone("waiting_input"), Tone::Warn);
        assert_eq!(event_tone("tool_use"), Tone::Info);
        assert_eq!(event_tone("process_started"), Tone::Info);
        assert_eq!(event_tone("whatever"), Tone::Muted);
        assert!(event_is_permission("permission_request"));
    }

    #[test]
    fn tab_labels() {
        assert_eq!(
            composed_tab_label("Claude", Some("chau7"), None),
            "Claude - chau7"
        );
        assert_eq!(composed_tab_label("Claude", Some("claude"), None), "Claude");
        assert_eq!(
            composed_tab_label("Claude", None, Some("api")),
            "Claude \u{b7} api"
        );
        assert_eq!(composed_tab_label("Claude", None, Some("CLAUDE")), "Claude");
    }

    #[test]
    fn cost_labels() {
        assert_eq!(run_cost_label(0.0, 0, 0), "no cost data");
        assert_eq!(run_cost_label(0.0, 0, 2), "cost unavailable");
        assert_eq!(run_cost_label(1.5, 3, 0), "$1.5000");
        assert_eq!(run_cost_label(1.5, 3, 1), "$1.5000 partial");
        assert_eq!(success_tone(0.95), Tone::Good);
        assert_eq!(success_tone(0.8), Tone::Warn);
        assert_eq!(success_tone(0.5), Tone::Bad);
    }
}
