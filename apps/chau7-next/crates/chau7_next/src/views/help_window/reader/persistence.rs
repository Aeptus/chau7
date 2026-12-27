use super::*;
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

pub(super) fn load(path: &Path) -> SavedState {
    if path.is_symlink()
        || !std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= 256 * 1024)
    {
        return SavedState::default();
    }
    let Ok(bytes) = std::fs::read(path) else {
        return SavedState::default();
    };
    if bytes.len() > 256 * 1024 {
        return SavedState::default();
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return SavedState::default();
    };
    if value.get("version").and_then(serde_json::Value::as_u64) != Some(1) {
        return SavedState::default();
    }
    SavedState {
        bookmarks: queries(value.get("bookmarks")),
        history: queries(value.get("history")),
    }
}

pub(super) fn save(path: &Path, bookmarks: &[Query], history: &[Query]) -> std::io::Result<()> {
    let value = serde_json::json!({
        "version": 1,
        "bookmarks": bookmarks.iter().map(encode).collect::<Vec<_>>(),
        "history": history.iter().map(encode).collect::<Vec<_>>(),
    });
    let bytes = serde_json::to_vec(&value)?;
    if bytes.len() > 256 * 1024 || path.is_symlink() {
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
        let state = load(&file);
        assert_eq!(state.bookmarks.len(), 1);
        assert_eq!(state.bookmarks[0], query);
        assert_eq!(state.history, vec![query]);
        save(&file, &state.bookmarks, &[]).unwrap();
        let cleared = load(&file);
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
            assert_eq!(load(&file).bookmarks, state.bookmarks);
        }
        std::fs::write(
            &file,
            br#"{"version":1,"bookmarks":[{"operation":"shell","text":"bad"},{"operation":"read","text":"ok","revision":"r","cursor":0}]}"#,
        )
        .unwrap();
        let state = load(&file);
        assert_eq!(state.bookmarks.len(), 1);
        assert_eq!(state.bookmarks[0].text, "ok");
        let _ = std::fs::remove_dir_all(dir);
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
