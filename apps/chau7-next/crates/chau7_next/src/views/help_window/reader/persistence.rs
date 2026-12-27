use super::*;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const LIMIT: usize = 24;

#[derive(Default)]
pub(super) struct SavedState {
    pub bookmarks: Vec<Query>,
    pub history: Vec<Query>,
}

pub(super) fn path(config: &Path, root: &Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut key = std::hash::DefaultHasher::new();
    root.hash(&mut key);
    config.join(format!("reading-room-{:016x}.json", key.finish()))
}

const MAX_BYTES: u64 = 256 * 1024;

/// Never grant a write destination after an unsuccessful read. An older
/// client must not replace a newer file just because the user opened Help.
pub(super) fn open(path: PathBuf) -> (Option<PathBuf>, SavedState) {
    match load(&path) {
        Ok(saved) => (Some(path), saved),
        Err(_) => (None, SavedState::default()),
    }
}

pub(super) fn load(path: &Path) -> io::Result<SavedState> {
    let metadata = match std::fs::symlink_metadata(path) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(SavedState::default()),
        result => result?,
    };
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(invalid());
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    if value.get("version").and_then(serde_json::Value::as_u64) != Some(1)
        || ["bookmarks", "history"]
            .iter()
            .any(|key| value.get(*key).is_some_and(|v| !v.is_array()))
    {
        return Err(invalid());
    }
    Ok(SavedState {
        bookmarks: queries(value.get("bookmarks")),
        history: queries(value.get("history")),
    })
}

pub(super) fn save(path: &Path, bookmarks: &[Query], history: &[Query]) -> std::io::Result<()> {
    let value = serde_json::json!({
        "version": 1,
        "bookmarks": bookmarks.iter().map(encode).collect::<Vec<_>>(),
        "history": history.iter().map(encode).collect::<Vec<_>>(),
    });
    let bytes = serde_json::to_vec(&value)?;
    if bytes.len() as u64 > MAX_BYTES || path.is_symlink() {
        return Err(std::io::Error::other("unsafe reading-room state file"));
    }
    chau7_next_core::atomic_file::write(path, &bytes)
}

fn encode(query: &Query) -> serde_json::Value {
    serde_json::json!({
        "operation": query.operation,
        "text": query.text,
        "revision": query.revision,
        "cursor": query.cursor,
    })
}

fn queries(value: Option<&serde_json::Value>) -> Vec<Query> {
    value
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let operation = row.get("operation")?.as_str()?;
            let operation = match operation {
                "search" => "search",
                "read" => "read",
                "impact" => "impact",
                "context" => "context",
                "review" => "review",
                "explain" => "explain",
                "neighborhood" => "neighborhood",
                "telemetry" => "telemetry",
                "health" => "health",
                _ => return None,
            };
            let text = row.get("text")?.as_str()?;
            if text.len() > 2048 {
                return None;
            }
            let pin = row.get("revision")?.as_str()?;
            if pin.is_empty() || pin.len() > 256 || pin.chars().any(char::is_control) {
                return None;
            }
            let revision = Some(pin.to_owned());
            let cursor = match row.get("cursor") {
                Some(value) => usize::try_from(value.as_u64()?).ok()?,
                None => 0,
            };
            (cursor < 32).then(|| Query {
                operation,
                text: text.to_owned(),
                revision,
                cursor,
            })
        })
        .rev()
        .take(LIMIT)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_bounded_query_state() {
        let scratch = std::env::var_os("AETHYME_SESSION_SCRATCH_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = scratch.join(format!("reader-test-{}", uuid::Uuid::new_v4()));
        let file = path(&dir, Path::new("/first"));
        assert_ne!(file, path(&dir, Path::new("/second")));
        let query = Query {
            operation: "read",
            text: "record-1".into(),
            revision: Some("revision-1".into()),
            cursor: 0,
        };
        save(
            &file,
            std::slice::from_ref(&query),
            std::slice::from_ref(&query),
        )
        .unwrap();
        let state = load(&file).unwrap();
        assert_eq!(state.bookmarks.len(), 1);
        assert_eq!(state.bookmarks[0], query);
        assert_eq!(state.history, vec![query]);
        save(&file, &state.bookmarks, &[]).unwrap();
        let cleared = load(&file).unwrap();
        assert_eq!(cleared.bookmarks, state.bookmarks);
        assert!(cleared.history.is_empty());
        assert!(
            save(&dir, &[], &[]).is_err(),
            "a directory cannot be replaced"
        );
        #[cfg(unix)]
        {
            let link = dir.join("link");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            assert!(save(&link, &[], &[]).is_err());
            assert_eq!(load(&file).unwrap().bookmarks, state.bookmarks);
        }
        std::fs::write(
            &file,
            br#"{"version":1,"bookmarks":[{"operation":"shell","text":"bad"},{"operation":"read","text":"ok","revision":"r","cursor":0}]}"#,
        )
        .unwrap();
        let state = load(&file).unwrap();
        assert_eq!(state.bookmarks.len(), 1);
        assert_eq!(state.bookmarks[0].text, "ok");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_a_missing_or_supported_file_enables_saving() {
        let dir = std::env::temp_dir().join(format!("reading-state-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("state.json");
        assert!(open(file.clone()).0.is_some());
        assert!(open(dir.clone()).0.is_none());
        for malformed in [r#"{"version":2}"#, "{", r#"{"version":1,"history":false}"#] {
            std::fs::write(&file, malformed).unwrap();
            assert!(open(file.clone()).0.is_none());
            assert_eq!(std::fs::read_to_string(&file).unwrap(), malformed);
        }
        std::fs::write(&file, " ".repeat(256 * 1024 + 1)).unwrap();
        assert!(open(file.clone()).0.is_none());
        std::fs::write(&file, r#"{"version":1,"history":[]}"#).unwrap();
        assert!(open(file).0.is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_malformed_saved_cursors_without_rewinding() {
        let entry = serde_json::json!({"operation":"search","text":"term","revision":"r"});
        assert_eq!(queries(Some(&serde_json::json!([entry])))[0].cursor, 0);
        for value in serde_json::json!([-1, 0.1, "1", null, 32, 4294967296u64])
            .as_array()
            .unwrap()
        {
            let mut row = entry.clone();
            row["cursor"] = value.clone();
            assert!(
                queries(Some(&serde_json::json!([row]))).is_empty(),
                "{value}"
            );
        }
    }
}
