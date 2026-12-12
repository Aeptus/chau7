//! Snippets: loading, saving and inserting. The model and the storage rules
//! (`snippet_store` in `chau7_next_core`) are shared with the tests; this
//! file adds the settings, the clock, the clipboard and the git root.
//!
//! Sources, highest priority first: the focused tab's git repo
//! (`<git root>/<repo snippet path>/<id>.json`), Profile
//! (`~/.chau7-next/snippets/default/`) and User (`.../global/`). The Swift
//! app's folders are copied once at first launch (see `DataRoot`) and never
//! written. A repo's own snippet files are read only too: edits made in
//! Chau7 Next go to its per-repo overlay (`DataRoot::repo_overlays_dir`).

pub mod form;
pub mod manager;

use std::path::{Path, PathBuf};

use chau7_next_core::data_root::DataRoot;
use chau7_next_core::snippet_store::{self, Insertion, SnippetEntry, SnippetPaths, TokenContext};
use gpui::{App, ClipboardItem};

use crate::settings::{ProductivitySettings, SnippetInsertMode};

/// Bound the text shaped for compact rows. Search and actions keep the original.
const PREVIEW_BYTES: usize = 512;

pub(super) fn preview(body: &str) -> String {
    if body.len() <= PREVIEW_BYTES {
        return body.to_owned();
    }
    let end = body.floor_char_boundary(PREVIEW_BYTES - '…'.len_utf8());
    format!("{}…", &body[..end])
}

/// Where each source lives, from the settings.
pub fn paths(root: &DataRoot, settings: &ProductivitySettings) -> SnippetPaths {
    SnippetPaths {
        global: root.user_snippets_dir(),
        profile: root.profile_snippets_dir(),
        repo_relative: settings.repo_snippet_path.clone(),
        overlays: root.repo_overlays_dir(),
    }
}

/// Split the single-file store of earlier Chau7 Next builds
/// (`~/.chau7-next/snippets.json`, a private file) into one file per snippet
/// and delete it. Runs at launch.
pub fn migrate_legacy_files(root: &DataRoot) {
    match split_legacy(root) {
        Ok(0) => return,
        Ok(migrated) => log::info!("snippets: split snippets.json into {migrated} files"),
        Err(err) => log::error!(
            "snippets: legacy migration failed, check snippets.json before retrying: {err}"
        ),
    }
    crate::settings_window::invalidate_snippets(root);
}

fn split_legacy(root: &DataRoot) -> std::io::Result<usize> {
    snippet_store::migrate_legacy_file(&root.snippets_file(), &root.user_snippets_dir(), true)
}

/// The repo whose snippets show now: only when snippets and repo snippets
/// are on, and the repo is not in a protected folder (Downloads, Desktop,
/// Documents, ...) while "Allow Protected Folders" is off.
pub fn active_repo(settings: &ProductivitySettings, git_root: Option<&Path>) -> Option<PathBuf> {
    if !settings.snippets_enabled || !settings.repo_snippets_enabled {
        return None;
    }
    let root = git_root?;
    if crate::protected_paths::should_skip(root) {
        return None;
    }
    Some(root.to_path_buf())
}

/// All entries for the current settings and repo; empty when snippets are off.
pub fn load_entries(
    root: &DataRoot,
    settings: &ProductivitySettings,
    git_root: Option<&Path>,
) -> Vec<SnippetEntry> {
    let repo = active_repo(settings, git_root);
    if !settings.snippets_enabled {
        return Vec::new();
    }
    read_entries(&paths(root, settings), repo.as_deref())
}

fn read_entries(paths: &SnippetPaths, repo: Option<&Path>) -> Vec<SnippetEntry> {
    let repo_snippets = repo
        .map(|r| snippet_store::load_repo(paths, r))
        .unwrap_or_default();
    snippet_store::merge_entries(
        paths,
        snippet_store::load_dir(&paths.global),
        snippet_store::load_dir(&paths.profile),
        repo_snippets,
        repo,
    )
}

/// Text and tab stops to insert for a body typed in the tab at `cwd`.
pub fn prepare_insertion(
    body: &str,
    cwd: &str,
    root: &DataRoot,
    settings: &ProductivitySettings,
    cx: &App,
) -> Insertion {
    let clipboard = || {
        cx.read_from_clipboard()
            .and_then(|item: ClipboardItem| item.text())
            .unwrap_or_default()
    };
    let home = root.home().to_string_lossy().to_string();
    let ctx = TokenContext {
        cwd,
        home: &home,
        now: snippet_store::local_now(),
        clipboard: &clipboard,
    };
    let env = |key: &str| std::env::var(key).unwrap_or_default();
    snippet_store::prepare_insertion(
        body,
        &ctx,
        &env,
        settings.snippet_insert_mode == SnippetInsertMode::Paste,
        settings.snippet_placeholders,
    )
}

/// Save a form's draft: a new snippet, or an edit (which may move the file).
pub fn save_draft(
    root: &DataRoot,
    settings: &ProductivitySettings,
    entry: Option<&SnippetEntry>,
    draft: &snippet_store::SnippetDraft,
    active_repo: Option<&Path>,
) -> Result<String, String> {
    let paths = paths(root, settings);
    let now = snippet_store::now_utc();
    let result = match entry {
        Some(entry) => snippet_store::update_snippet(&paths, entry, draft, active_repo, now),
        None => snippet_store::create_snippet(&paths, draft, active_repo, now),
    }
    .map(|saved| saved.id)
    .map_err(|e| e.to_string());
    crate::settings_window::invalidate_snippets(root);
    result
}

pub fn delete_entry(root: &DataRoot, settings: &ProductivitySettings, entry: &SnippetEntry) {
    snippet_store::delete_snippet(&paths(root, settings), entry);
    crate::settings_window::invalidate_snippets(root);
}

pub fn toggle_pin(root: &DataRoot, settings: &ProductivitySettings, entry: &SnippetEntry) {
    if let Err(err) =
        snippet_store::toggle_pin(&paths(root, settings), entry, snippet_store::now_utc())
    {
        log::warn!("snippets: pin failed: {err}");
    }
    crate::settings_window::invalidate_snippets(root);
}

/// Clean owned files only. A partial failure must also refresh the picker.
pub fn migrate_to_clean_json(
    root: &DataRoot,
    settings: &ProductivitySettings,
    repos: &[PathBuf],
) -> std::io::Result<usize> {
    let paths = paths(root, settings);
    let result = split_legacy(root).and_then(|_| {
        let overlays = repos.iter().map(|repo| paths.repo_write_dir(repo));
        [paths.global.clone(), paths.profile.clone()]
            .into_iter()
            .chain(overlays)
            .try_fold(0, |count, dir| {
                Ok(count + snippet_store::rewrite_clean(&dir)?)
            })
    });
    crate::settings_window::invalidate_snippets(root);
    result
}

/// Ask the OS for access to the protected folders (a directory listing makes
/// macOS show its permission prompt). Returns the folders that could be read.
#[allow(dead_code)]
pub fn request_protected_folder_access(home: &Path) -> Vec<PathBuf> {
    ["Downloads", "Desktop", "Documents"]
        .into_iter()
        .map(|name| home.join(name))
        .filter(|dir| std::fs::read_dir(dir).is_ok())
        .collect()
}

/// System Settings page for Files and Folders permissions.
#[allow(dead_code)]
pub const FILES_AND_FOLDERS_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("chau7-snip-app-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn compact_preview_bounds_utf8_without_cutting_the_source() {
        let exact = "a".repeat(PREVIEW_BYTES);
        assert_eq!(preview(&exact), exact);
        let long = format!("{}🍎{}", "x".repeat(PREVIEW_BYTES - 4), "y".repeat(100_000));
        let short = preview(&long);
        assert!(short.len() <= PREVIEW_BYTES);
        assert!(short.ends_with('…'));
        assert!(long.starts_with(short.trim_end_matches('…')));
        assert!(long.ends_with('y'));
    }

    #[test]
    fn off_means_no_entries_and_no_repo() {
        let root = DataRoot::with_home(temp("off"), true);
        let mut s = ProductivitySettings {
            snippets_enabled: false,
            ..Default::default()
        };
        assert!(load_entries(&root, &s, None).is_empty());
        assert!(active_repo(&s, Some(Path::new("/r"))).is_none());
        s.snippets_enabled = true;
        s.repo_snippets_enabled = false;
        assert!(active_repo(&s, Some(Path::new("/r"))).is_none());
        let _ = std::fs::remove_dir_all(root.home());
    }

    #[test]
    fn legacy_user_file_is_split_and_removed() {
        let root = DataRoot::with_home(temp("legacy"), true);
        root.ensure_dirs().unwrap();
        std::fs::write(
            root.snippets_file(),
            r#"{"version":1,"snippets":[{"id":"a","title":"A","body":"ls"}]}"#,
        )
        .unwrap();
        migrate_legacy_files(&root);
        assert!(!root.snippets_file().exists());
        let entries = load_entries(&root, &ProductivitySettings::default(), None);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].snippet.id, "a");
        let _ = std::fs::remove_dir_all(root.home());
    }

    #[test]
    fn manual_migration_reports_invalid_legacy_data() {
        let root = DataRoot::with_home(temp("legacy-invalid"), true);
        root.ensure_dirs().unwrap();
        std::fs::write(root.snippets_file(), "[").unwrap();
        let error =
            migrate_to_clean_json(&root, &ProductivitySettings::default(), &[]).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(root.snippets_file().exists());
        std::fs::remove_dir_all(root.home()).unwrap();
    }

    #[test]
    fn repo_layout_with_custom_path() {
        let root = DataRoot::with_home(temp("repo"), true);
        let repo = root.home().join("repo");
        let s = ProductivitySettings {
            repo_snippet_path: "tools/snips".into(),
            ..Default::default()
        };
        let p = paths(&root, &s);
        snippet_store::save_snippet(
            &p.repo_dir(&repo),
            &snippet_store::Snippet::new("r", "Repo one", "x"),
        )
        .unwrap();
        let entries = load_entries(&root, &s, Some(&repo));
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source, snippet_store::SnippetSource::Repo);
        assert!(entries[0].source_path.ends_with("tools/snips/r.json"));
        // Clean JSON leaves the repo's own file alone.
        let file = p.repo_dir(&repo).join("r.json");
        std::fs::write(
            &file,
            r#"{"id":"r","title":"Repo one","body":"x","tags":[]}"#,
        )
        .unwrap();
        let before = std::fs::read(&file).unwrap();
        migrate_to_clean_json(&root, &s, std::slice::from_ref(&repo)).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), before);
        let _ = std::fs::remove_dir_all(root.home());
    }
}
