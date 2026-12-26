use super::*;
use std::path::{Path, PathBuf};

const LIMIT: usize = 24;

#[derive(Default)]
pub(super) struct SavedState {
    pub bookmarks: Vec<Query>,
    pub history: Vec<Query>,
}

pub(super) fn path(root: &chau7_next_core::data_root::DataRoot) -> PathBuf {
    root.config_dir().join("reading-room.json")
}

pub(super) fn load(path: &Path) -> SavedState {
    let Ok(bytes) = std::fs::read(path) else {
        return SavedState::default();
    };
    if bytes.len() > 64 * 1024 {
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

pub(super) fn save(path: &Path, bookmarks: &[Query], history: &[Query]) {
    let value = serde_json::json!({
        "version": 1,
        "bookmarks": bookmarks.iter().map(encode).collect::<Vec<_>>(),
        "history": history.iter().map(encode).collect::<Vec<_>>(),
    });
    let Ok(bytes) = serde_json::to_vec(&value) else {
        return;
    };
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_ok()
    {
        let temporary = path.with_extension("json.tmp");
        if std::fs::write(&temporary, bytes).is_ok() {
            let _ = std::fs::rename(temporary, path);
        }
    }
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
            let revision = row.get("revision")?.as_str().map(str::to_owned);
            let cursor = row
                .get("cursor")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as usize;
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
        let file = dir.join("reading-room.json");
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
        );
        let state = load(&file);
        assert_eq!(state.bookmarks.len(), 1);
        assert_eq!(state.bookmarks[0], query);
        assert_eq!(state.history, vec![query]);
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
}
