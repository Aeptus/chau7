//! Retention rules and results, independent of how records are stored.
use chrono::{DateTime, Utc};
use serde::Serialize;

pub const DEFAULT_DAYS: i64 = 30;
pub const MAX_DAYS: i64 = 3650;
pub fn normalize_days(days: i64) -> i64 {
    days.clamp(0, MAX_DAYS)
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct RetentionPreview {
    pub cutoff: Option<String>,
    pub runs: usize,
    pub turns: usize,
    pub tool_calls: usize,
    pub run_evidence: usize,
    pub usage_evidence: usize,
    pub latency_samples: usize,
    pub remote_events: usize,
}
impl RetentionPreview {
    pub fn rows(&self) -> usize {
        self.runs
            + self.turns
            + self.tool_calls
            + self.run_evidence
            + self.usage_evidence
            + self.latency_samples
            + self.remote_events
    }
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct PruneReport {
    pub runs: usize,
    pub evidence: usize,
    pub latency_samples: usize,
    pub remote_events: usize,
    /// A full rewrite ran only after this pass actually removed rows.
    pub compacted: bool,
    /// Deletions stay committed even if subsequent disk reclamation fails.
    pub compaction_error: Option<String>,
}
impl PruneReport {
    pub fn rows(&self) -> usize {
        self.runs + self.evidence + self.latency_samples + self.remote_events
    }
}
pub(super) fn cutoff(days: i64, now: DateTime<Utc>) -> Option<String> {
    let days = normalize_days(days);
    (days > 0).then(|| (now.date_naive() - chrono::Duration::days(days)).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_policy_and_leap_day_boundary() {
        let now = "2024-03-01T23:59:59Z".parse::<DateTime<Utc>>().unwrap();
        assert_eq!(cutoff(-1, now), None);
        assert_eq!(cutoff(0, now), None);
        assert_eq!(cutoff(1, now).as_deref(), Some("2024-02-29"));
        assert_eq!(cutoff(MAX_DAYS + 1, now), cutoff(MAX_DAYS, now));
    }
}
