//! Port of `Monitoring/CodexSessionResolver.swift`: Codex session lookup in
//! `~/.codex/sessions/<yyyy>/<mm>/<dd>/*.jsonl` (read only). The first line
//! of a rollout file is a `session_meta` record with the session id and
//! working directory.
//!
//! - [`CodexSessionResolver::metadata`]: a session id to its directory,
//!   looking in the day folders around a reference date first, then every known
//!   day folder; results are cached.
//! - [`session_candidates`]: sessions of a directory in the 3 most recent
//!   day folders, closest directory match only, newest first.
//! - [`best_matching_session_id`]: picks among known candidates.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Utc};

use crate::ai::resume::{SessionCandidate, best_session_match, is_valid_session_id};
use crate::path_rank::bidirectional_prefix_rank;
use crate::session_restore::{
    modified_secs, numeric_children, parse_codex_session_meta, read_first_line,
};

/// `Candidate`.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub session_id: String,
    pub cwd: String,
    pub touched_at: f64,
}

/// `~/.codex/sessions` under `home`.
pub fn sessions_dir(home: &Path) -> PathBuf {
    home.join(".codex").join("sessions")
}

/// `<sessions>/<yyyy>/<mm>/<dd>` of a Unix time, in UTC.
fn day_directory(sessions: &Path, time: f64) -> Option<PathBuf> {
    let date: DateTime<Utc> = DateTime::from_timestamp(time as i64, 0)?;
    Some(
        sessions
            .join(format!("{:04}", date.year()))
            .join(format!("{:02}", date.month()))
            .join(format!("{:02}", date.day())),
    )
}

/// The newest day folders, at most `limit` (`recentDayDirectories`).
fn recent_day_directories(sessions: &Path, limit: usize) -> Vec<PathBuf> {
    let mut days = Vec::new();
    for year in numeric_children(sessions) {
        for month in numeric_children(&year) {
            for day in numeric_children(&month) {
                days.push(day);
                if days.len() >= limit {
                    return days;
                }
            }
        }
    }
    days
}

/// Day folders around `reference` (same day, day before, day after), then
/// every known folder (`prioritizedDayDirectories`). Exact persisted IDs must
/// remain discoverable even when older than the directory discovery window.
fn prioritized_day_directories(sessions: &Path, reference: Option<f64>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut ordered = Vec::new();
    let mut push = |dir: PathBuf| {
        if seen.insert(dir.clone()) {
            ordered.push(dir);
        }
    };
    if let Some(reference) = reference {
        for offset in [0.0, -1.0, 1.0] {
            if let Some(dir) = day_directory(sessions, reference + offset * 86_400.0) {
                push(dir);
            }
        }
    }
    for dir in recent_day_directories(sessions, usize::MAX) {
        push(dir);
    }
    ordered
}

/// `.jsonl` file names of a folder, newest name first.
fn rollout_files(dir: &Path) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.ends_with(".jsonl"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files.reverse();
    files
}

/// Where a missing rollout should have been, for telling the user what is gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissingRollout {
    /// A folder on the way to the session's day folder no longer exists, as
    /// when a whole month was moved or deleted. `day` is where the file was.
    Folder { missing: PathBuf, day: PathBuf },
    /// The day folder exists but holds no rollout for the session.
    File { day: PathBuf },
    /// The id carries no creation time, so only the sessions folder is known.
    Unknown { sessions: PathBuf },
}

/// Creation time of a UUIDv7 id in Unix milliseconds: its first 48 bits.
fn uuid_v7_unix_ms(session_id: &str) -> Option<i64> {
    let id = uuid::Uuid::parse_str(session_id.trim()).ok()?;
    (id.get_version_num() == 7).then(|| {
        id.as_bytes()[..6]
            .iter()
            .fold(0i64, |ms, byte| (ms << 8) | i64::from(*byte))
    })
}

/// Explain an absent rollout of `session_id`. Codex files a rollout under the
/// local date it was created, which a UUIDv7 id records, so the expected day
/// folder is known without the file. Read only; call off the UI thread.
pub fn missing_rollout(home: &Path, session_id: &str) -> MissingRollout {
    let sessions = sessions_dir(home);
    let date = uuid_v7_unix_ms(session_id)
        .and_then(DateTime::from_timestamp_millis)
        .map(|created| created.with_timezone(&chrono::Local).date_naive());
    match date {
        Some(date) => missing_rollout_on(&sessions, date),
        None => MissingRollout::Unknown { sessions },
    }
}

fn missing_rollout_on(sessions: &Path, date: chrono::NaiveDate) -> MissingRollout {
    let year = sessions.join(format!("{:04}", date.year()));
    let month = year.join(format!("{:02}", date.month()));
    let day = month.join(format!("{:02}", date.day()));
    // `exists` follows symlinks: an offloaded month whose target is gone
    // counts as missing, as it does for Codex.
    let missing = [&year, &month, &day]
        .into_iter()
        .find(|dir| !dir.exists())
        .cloned();
    match missing {
        Some(missing) => MissingRollout::Folder { missing, day },
        None => MissingRollout::File { day },
    }
}

/// Session id to directory lookups, cached (`metadataCache`).
#[derive(Debug, Default, Clone)]
pub struct CodexSessionResolver {
    cache: HashMap<(PathBuf, String), Candidate>,
    archived: HashMap<PathBuf, std::collections::HashSet<String>>,
}

/// `~/.codex/archived_sessions` under `home`: where Codex moves the rollout
/// of a session it archives (`codex archive`), often compressed.
pub fn archived_sessions_dir(home: &Path) -> PathBuf {
    home.join(".codex").join("archived_sessions")
}

/// The session id in an archived rollout's file name,
/// `rollout-<time>-<id>.jsonl` with an optional compression suffix.
fn archived_rollout_session_id(name: &str) -> Option<&str> {
    let stem = [".jsonl", ".jsonl.zst", ".jsonl.gz"]
        .iter()
        .find_map(|suffix| name.strip_suffix(suffix))?;
    let id = stem.get(stem.len().checked_sub(36)?..)?;
    (name.starts_with("rollout-") && uuid::Uuid::parse_str(id).is_ok()).then_some(id)
}

impl CodexSessionResolver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether Codex holds this session in its archive. Only file names are
    /// read, once per home: the archive is one flat folder of many files.
    pub fn is_archived(&mut self, home: &Path, session_id: &str) -> bool {
        let Ok(id) = uuid::Uuid::parse_str(session_id.trim()) else {
            return false;
        };
        let folder = archived_sessions_dir(home);
        if !self.archived.contains_key(&folder) {
            let ids = std::fs::read_dir(&folder)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|entry| {
                    let name = entry.file_name();
                    archived_rollout_session_id(name.to_str()?).map(str::to_lowercase)
                })
                .collect();
            self.archived.insert(folder.clone(), ids);
        }
        self.archived[&folder].contains(&id.to_string())
    }

    /// `metadata(forSessionID:referenceDate:)`.
    pub fn metadata(
        &mut self,
        home: &Path,
        session_id: &str,
        reference: Option<f64>,
    ) -> Option<Candidate> {
        let id = session_id.trim();
        if !is_valid_session_id(id) {
            return None;
        }
        let sessions = sessions_dir(home);
        let cache_key = (sessions.clone(), id.to_owned());
        if let Some(cached) = self.cache.get(&cache_key) {
            return Some(cached.clone());
        }
        for day in prioritized_day_directories(&sessions, reference) {
            for file in rollout_files(&day).into_iter().filter(|f| f.contains(id)) {
                let path = day.join(&file);
                let Some((cwd, found)) =
                    read_first_line(&path).and_then(|l| parse_codex_session_meta(&l))
                else {
                    continue;
                };
                if found != id {
                    continue;
                }
                let candidate = Candidate {
                    session_id: found,
                    cwd,
                    touched_at: modified_secs(&path),
                };
                if self.cache.len() >= 256 {
                    self.cache.clear();
                }
                self.cache.insert(cache_key, candidate.clone());
                return Some(candidate);
            }
        }
        None
    }
}

/// Codex sessions of `directory` (`sessionCandidates(forDirectory:)`):
/// (session id, last activity), newest first.
pub fn session_candidates(home: &Path, directory: &str, now: f64) -> Vec<(String, f64)> {
    session_candidates_with_limit(home, directory, Some(now), 3)
}

/// Current Swift restore passes its saved activity reference and a 14-day
/// discovery limit; exact-ID metadata lookup intentionally searches all days.
pub fn session_candidates_with_limit(
    home: &Path,
    directory: &str,
    reference: Option<f64>,
    max_days: usize,
) -> Vec<(String, f64)> {
    let sessions = sessions_dir(home);
    let mut seen = HashSet::new();
    let mut results: Vec<(String, f64, u8)> = Vec::new();
    for day in prioritized_day_directories(&sessions, reference)
        .into_iter()
        .take(max_days)
    {
        for file in rollout_files(&day) {
            let path = day.join(&file);
            let Some((cwd, id)) = read_first_line(&path).and_then(|l| parse_codex_session_meta(&l))
            else {
                continue;
            };
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some(rank) = bidirectional_prefix_rank(directory, &cwd) else {
                continue;
            };
            results.push((id, modified_secs(&path), rank));
        }
    }
    let Some(best) = results.iter().map(|r| r.2).min() else {
        return Vec::new();
    };
    let mut best: Vec<(String, f64)> = results
        .into_iter()
        .filter(|r| r.2 == best)
        .map(|r| (r.0, r.1))
        .collect();
    best.sort_by(|a, b| b.1.total_cmp(&a.1));
    best
}

/// `bestMatchingSessionID(forDirectory:referenceDate:candidates:)`.
pub fn best_matching_session_id(
    directory: &str,
    reference: Option<f64>,
    candidates: &[Candidate],
) -> Option<String> {
    let mut best_by_id: HashMap<&str, &Candidate> = HashMap::new();
    for candidate in candidates {
        let keep = best_by_id
            .get(candidate.session_id.as_str())
            .is_none_or(|existing| candidate.touched_at > existing.touched_at);
        if keep {
            best_by_id.insert(&candidate.session_id, candidate);
        }
    }
    let matches: Vec<(&Candidate, u8)> = best_by_id
        .values()
        .filter_map(|c| bidirectional_prefix_rank(directory, &c.cwd).map(|r| (*c, r)))
        .collect();
    let best = matches.iter().map(|m| m.1).min()?;
    let mut ranked: Vec<SessionCandidate> = matches
        .into_iter()
        .filter(|m| m.1 == best)
        .map(|m| SessionCandidate {
            session_id: m.0.session_id.clone(),
            touched_at: m.0.touched_at,
        })
        .collect();
    ranked.sort_by(|a, b| a.session_id.cmp(&b.session_id));
    best_session_match(&ranked, reference)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, cwd: &str, at: f64) -> Candidate {
        Candidate {
            session_id: id.into(),
            cwd: cwd.into(),
            touched_at: at,
        }
    }

    #[test]
    fn prefers_exact_directory_before_activity_hint() {
        let candidates = [
            candidate("session-a", "/tmp/project", 1000.0 - 120.0),
            candidate("session-b", "/tmp/project/src", 1000.0 - 3.0),
            candidate("session-c", "/tmp/other", 1000.0 - 1.0),
        ];
        assert_eq!(
            best_matching_session_id("/tmp/project", Some(1000.0), &candidates).as_deref(),
            Some("session-a")
        );
    }

    #[test]
    fn ambiguous_without_reference_is_none() {
        let candidates = [
            candidate("session-a", "/tmp/project", 100.0),
            candidate("session-b", "/tmp/project", 200.0),
        ];
        assert_eq!(
            best_matching_session_id("/tmp/project", None, &candidates),
            None
        );
    }

    #[test]
    fn prefers_exact_over_related() {
        let candidates = [
            candidate("session-root", "/tmp/project", 970.0),
            candidate("session-child", "/tmp/project/app", 999.0),
        ];
        assert_eq!(
            best_matching_session_id("/tmp/project", Some(1000.0), &candidates).as_deref(),
            Some("session-root")
        );
    }

    #[test]
    fn metadata_and_candidates_from_disk() {
        let home = std::env::temp_dir().join(format!(
            "chau7-next-codex-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        // 2026-03-04 12:00 UTC
        let at = 1_772_625_600.0;
        let day = sessions_dir(&home).join("2026").join("03").join("04");
        std::fs::create_dir_all(&day).unwrap();
        let id = "0199aaaa-bbbb-cccc-dddd-eeeeffff0000";
        std::fs::write(
            day.join(format!("rollout-2026-03-04T12-00-00-{id}.jsonl")),
            format!(
                "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\",\"cwd\":\"/work/app\"}}}}\n{{}}\n"
            ),
        )
        .unwrap();
        let mut resolver = CodexSessionResolver::new();
        let found = resolver.metadata(&home, id, Some(at)).unwrap();
        assert_eq!(found.cwd, "/work/app");
        // Cached: still found after the file is gone.
        std::fs::remove_dir_all(sessions_dir(&home)).unwrap();
        assert!(resolver.metadata(&home, id, Some(at)).is_some());
        assert!(resolver.metadata(&home, "bad id", None).is_none());

        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(
            day.join(format!("rollout-{id}.jsonl")),
            format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\",\"cwd\":\"/work/app\"}}}}\n"),
        )
        .unwrap();
        let list = session_candidates(&home, "/work/app", at);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].0, id);
        assert!(session_candidates(&home, "/elsewhere", at).is_empty());
        let _ = std::fs::remove_dir_all(&home);
    }
    #[test]
    fn metadata_cache_is_home_scoped_bounded_and_old_exact_ids_ignore_recency() {
        let roots: Vec<_> = (0..2)
            .map(|_| {
                std::env::temp_dir()
                    .join(format!("chau7-next-codex-cache-{}", uuid::Uuid::new_v4()))
            })
            .collect();
        let mut resolver = CodexSessionResolver::new();
        for (index, home) in roots.iter().enumerate() {
            for recent in 1..=18 {
                std::fs::create_dir_all(sessions_dir(home).join(format!("2026/03/{recent:02}")))
                    .unwrap();
            }
            let day = sessions_dir(home).join("2020/01/01");
            std::fs::create_dir_all(&day).unwrap();
            std::fs::write(day.join("rollout-s1.jsonl"),serde_json::json!({"type":"session_meta","payload":{"id":"s1","cwd":format!("/repo-{index}")}}).to_string()).unwrap();
            assert_eq!(
                resolver
                    .metadata(home, "s1", Some(1772625600.0))
                    .unwrap()
                    .cwd,
                format!("/repo-{index}")
            );
        }
        let day = sessions_dir(&roots[0]).join("2020/01/01");
        for index in 0..270 {
            let id = format!("session-{index}");
            std::fs::write(
                day.join(format!("rollout-{id}.jsonl")),
                serde_json::json!({"type":"session_meta","payload":{"id":id,"cwd":"/repo"}})
                    .to_string(),
            )
            .unwrap();
            assert!(resolver.metadata(&roots[0], &id, None).is_some());
            assert!(resolver.cache.len() <= 256);
        }
        for home in roots {
            std::fs::remove_dir_all(home).unwrap();
        }
    }
    #[test]
    fn restore_discovery_can_search_fourteen_reference_days() {
        let home =
            std::env::temp_dir().join(format!("chau7-next-codex-days-{}", uuid::Uuid::new_v4()));
        for day in 1..=14 {
            let folder = sessions_dir(&home).join(format!("2026/03/{day:02}"));
            std::fs::create_dir_all(&folder).unwrap();
            if day == 1 {
                std::fs::write(folder.join("rollout-old-session.jsonl"),serde_json::json!({"type":"session_meta","payload":{"id":"old-session","cwd":"/repo"}}).to_string()).unwrap();
            }
        }
        assert!(session_candidates_with_limit(&home, "/repo", None, 3).is_empty());
        assert_eq!(
            session_candidates_with_limit(&home, "/repo", None, 14)[0].0,
            "old-session"
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn uuid_v7_ids_give_their_creation_time() {
        // `codex resume` failed for this id; its rollout was named
        // rollout-2026-10-08T06-57-39 in Europe/Paris (04:57:39 UTC).
        let ms = uuid_v7_unix_ms("01a119df-cad7-7741-9356-75e02145061c").unwrap();
        assert_eq!(
            DateTime::from_timestamp_millis(ms).unwrap().to_rfc3339(),
            "2026-10-08T04:57:39.287+00:00"
        );
        assert_eq!(uuid_v7_unix_ms(&uuid::Uuid::new_v4().to_string()), None);
        assert_eq!(uuid_v7_unix_ms("not an id"), None);
    }

    #[test]
    fn missing_rollout_names_the_outermost_missing_folder() {
        let home =
            std::env::temp_dir().join(format!("chau7-next-codex-gone-{}", uuid::Uuid::new_v4()));
        let sessions = sessions_dir(&home);
        let date = chrono::NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        let day = sessions.join("2026/11/22");
        std::fs::create_dir_all(sessions.join("2026/12")).unwrap();
        assert_eq!(
            missing_rollout_on(&sessions, date),
            MissingRollout::Folder {
                missing: sessions.join("2026/11"),
                day: day.clone()
            }
        );
        // A month offloaded behind a symlink whose target is gone is missing too.
        #[cfg(unix)]
        {
            let target = home.join("offload-11");
            std::fs::create_dir_all(&target).unwrap();
            std::os::unix::fs::symlink(&target, sessions.join("2026/11")).unwrap();
            std::fs::remove_dir_all(&target).unwrap();
            assert_eq!(
                missing_rollout_on(&sessions, date),
                MissingRollout::Folder {
                    missing: sessions.join("2026/11"),
                    day: day.clone()
                }
            );
            std::fs::remove_file(sessions.join("2026/11")).unwrap();
        }
        std::fs::create_dir_all(&day).unwrap();
        assert_eq!(
            missing_rollout_on(&sessions, date),
            MissingRollout::File { day }
        );
        assert_eq!(
            missing_rollout(&home, &uuid::Uuid::new_v4().to_string()),
            MissingRollout::Unknown { sessions }
        );
        std::fs::remove_dir_all(home).unwrap();
    }
}
