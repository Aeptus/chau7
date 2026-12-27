"""Reject lossy conversions at the persistence boundary before compiling."""

import re
import sys
from pathlib import Path

crates = Path(__file__).resolve().parents[1] / "crates"
core = crates / "chau7_next_core/src"
app = crates / "chau7_next/src"
rules = [
    (
        core / "library/wire.rs",
        r"items\.len\(\)\s*>\s*6|query\.cursor\s*\+\s*items\.len\(\)",
        "enforce page capacity before decoding citation objects",
    ),
    (
        core / "telemetry/store.rs",
        r'col\(\s*row\s*,\s*"(?:turn|call)_index"\s*\)\s*\.\s*(?:unwrap_or\w*|or_else|or)\b',
        "reject missing telemetry indices",
    ),
    (core / "telemetry/store.rs", r"\.last\(\)\s*\.unwrap\(", "bind the last record once"),
    (core / "telemetry/store.rs", r"\bas\s+[iu](?:8|16|32|64|size)\b", "use checked SQLite conversions"),
    (core / "telemetry/store.rs", r"unwrap_or\(\s*ToolCallStatus::Success", "preserve unknown tool status"),
    (
        core / "session_recorder.rs",
        r"DateTime::from_timestamp\([^;{}]*?\)\s*\.unwrap_or_default\(",
        "reject invalid timestamps",
    ),
]
for path in [app / "settings/editor.rs", app / "settings_window/editor.rs", core / "editor/config.rs"]:
    rules.append((path, r"\bas\s+u32\b", "use checked editor size conversions"))
for path in [app / "settings_window/colors.rs", app / "settings_window/summary.rs", app / "settings/export.rs"]:
    rules.append(
        (
            path,
            r"\.opacity\s*(?:\*|[+\-]?=(?!=)[^;{}]*?\.clamp\()",
            "use AppearanceSettings for opacity bounds and percentages",
        )
    )
# Help reads public projections over the CLI. Keep storage and authority in Aethyme.
for path in [
    core / "library.rs",
    *sorted((core / "library").rglob("*.rs")),
    *sorted((app / "views/help_window").rglob("*.rs")),
    app / "views/help_window.rs",
]:
    if path.name != "tests.rs":
        rules.append(
            (
                path,
                r"--allow-write|rusqlite\b|\.aethyme/(?:graph|logs|cache|broker\.db)",
                "keep raw mutation authority and catalogue storage out of Help",
            )
        )
controls = core / "library/controls.rs"
rules.append(
    (
        controls,
        r"\bthread::spawn\s*\(",
        "handle worker startup failure and reap the operator child",
    )
)
rules.append(
    (
        controls,
        r'Command::new\(\s*"|\.arg\(frame|std::fs::|\.env\(',
        "operator processes require fixed host configuration",
    )
)
if 'cmd.args(["knowledge", "editorial"])' not in controls.read_text():
    sys.exit("editorial controls must use the scoped proposal transport")
# Never discard errors when publishing bookmarks or clearing search history.
reader = app / "views/help_window/reader"
rules.append(
    (
        reader.with_suffix(".rs"),
        r"review_(?:action|preview)\s*:\s*Option<(?:handoff::ReviewAction|String)>",
        "keep rejected and ready review previews distinct",
    )
)
rules.append(
    (
        reader.with_suffix(".rs"),
        r"\bCHAU7_KNOWLEDGE_ROOT\b|\bCommand::new\(",
        "obtain the repository and transport from the configured library",
    )
)
rules.append(
    (
        reader.with_suffix(".rs"),
        r"let\s+mut\s+(\w+)\s*=\s*page\.query\.clone\(\);\s*\1\.revision\s*=",
        "reuse the pinned page query when recording history",
    )
)
rules.append(
    (
        reader / "persistence.rs",
        r"return SavedState::default\(\)",
        "distinguish a missing reading-room file from a failed load",
    )
)
for path in [reader.with_suffix(".rs"), reader / "navigation.rs", reader / "persistence.rs"]:
    rules.append(
        (
            path,
            r"\blet\s+_\s*=\s*(?:chau7_next_core::atomic_file::write|persistence::save)\s*\(",
            "report reading-room storage failures before changing saved state",
        )
    )
rules.append(
    (
        reader / "delivery.rs",
        r"room\.destination\s*=\s*None\s*;",
        "only consume the confirmed destination on async return",
    )
)
rules.extend(
    [
        (
            reader / "persistence.rs",
            r"match\s+operation\s*\{|cursor\s*<\s*32\b",
            "use the core pinned-query policy when restoring saved entries",
        ),
        (
            reader.with_suffix(".rs"),
            r"(?:bookmarks|history)\.len\(\)\s*>=\s*\d",
            "use the same retention limit when saving and restoring queries",
        ),
    ]
)
# A review draft must use guarded, single-recipient input without submitting.
for path in sorted(reader.rglob("*.rs")):
    rules.append(
        (
            path,
            r"\b(?:paste_text|command_center_insert|insert_snippet_text|text_steps|key_steps|send_enter|deliver_steps)\s*\(",
            "reading-room drafts require guarded input without submission",
        )
    )
# A warm reader must negotiate the read-only MCP protocol. Reintroducing
# the single-command transport would start two processes for every page.
rules.append(
    (
        core / "library/process.rs",
        r'"knowledge"\s*,\s*"request"',
        "reuse the Help MCP process across knowledge reads",
    )
)
for path, pattern, message in rules:
    relative = path.relative_to(crates)
    text = re.sub(r"(?m)^[ \t]*//.*$", "", path.read_text())
    for match in re.finditer(pattern, text):
        line = text.count("\n", 0, match.start()) + 1
        sys.exit(f"{relative}:{line} {message}")

store = core / "snippet_store.rs"
snippet_source = store.read_text()
migration = snippet_source.split("pub fn migrate_legacy_file(", 1)[1].split("\n}", 1)[0]
if re.search(r"\bload_legacy_file\s*\(|\blet\s+_\s*=|\.(?:ok|is_ok|unwrap_or_default)\s*\(", migration):
    sys.exit(f"{store}: propagate snippet migration failures before deleting the source")

rewrite = snippet_source.split("pub fn rewrite_clean(", 1)[1].split("\n}", 1)[0]
if re.search(r"\blet\s+_\s*=|\.(?:ok|is_ok|unwrap_or_default)\s*\(|\b(?:load_dir|save_snippet)\(", rewrite):
    sys.exit(f"{store}: report rewrite errors and preserve the original file path")
picker = app / "workspace/pickers.rs"
if not re.search(r"\bmatch\s+snippets::migrate_to_clean_json\(", picker.read_text()):
    sys.exit(f"{picker}: handle manual snippet migration errors")

for operation in ("create_snippet", "duplicate_snippet"):
    body = snippet_source.split(f"pub fn {operation}(", 1)[1].split("\n}", 1)[0]
    if re.search(r"\.exists\s*\(|\bsave_snippet\s*\(", body) or "create_file(" not in body:
        sys.exit(f"{store}: {operation} must atomically claim its destination")

manager = app / "snippets/manager.rs"
dialogs = manager.read_text()
if "pending_copy:" in dialogs:
    sys.exit(f"{manager}: capture the copied entry in the picker callback")
for action in ("pick_repo", "load_import_file", "save_export_file"):
    body = dialogs.split(f"fn {action}(", 1)[1].split("\n    }", 1)[0]
    guard = body.find("dialog.begin()")
    if guard < 0 or guard > body.find("cx.prompt_for_") or "dialog.finish(&ticket)" not in body:
        sys.exit(f"{manager}: guard {action} before opening the dialog and verify its ticket")

tailer = core / "file_tailer.rs"
source = tailer.read_text().split("#[cfg(test)]", 1)[0]
if re.search(r"\.read_to_end\s*\(", re.sub(r"\.take\(\w+\)\s*\.read_to_end", "", source)):
    sys.exit(f"{tailer}: bound reads to the observed file size")
delivery = source.partition("let deliver =")[2].partition("};")[0]
if "flag.load(" not in delivery.partition("on_item(")[0] or source.count("on_item(") != 1:
    sys.exit(f"{tailer}: check cancellation between deliveries")

editor = app / "panes/editor.rs"
copy = editor.read_text().split("fn copy_file_name(", 1)[1].split("\n    }", 1)[0]
if re.search(r"\.detach\s*\(", copy) or "self.copy_feedback = Some(cx.spawn(" not in copy:
    sys.exit(f"{editor}: keep a single pane-owned copy timer")

telemetry = core / "telemetry/store.rs"
latency = telemetry.read_text().split("fn backfill_latency_batch(", 1)[1].split("\n    }", 1)[0]
if not re.search(r"FROM\s+turns\s+WHERE\s+run_id\s+IN\s*\(", latency, re.IGNORECASE) or re.search(
    r"FROM\s+turns\s+WHERE\s+run_id\s*=|\bget_turns\s*\(", latency, re.IGNORECASE
):
    sys.exit(f"{telemetry}: batch turn reads per latency page")

if "load_entries(" in dialogs or not re.search(
    r"background_spawn\(\s*async move\s*\{\s*super::read_entries\(", dialogs
):
    sys.exit(f"{manager}: scan snippet directories on the background executor")

panel = core / "command_center.rs"
command = panel.read_text().split("pub struct QuickCommand {", 1)[1].split("}", 1)[0]
if re.search(r"\bbody\s*:", command):
    sys.exit(f"{panel}: keep snippet bodies out of the panel model")
preview = app / "snippets/mod.rs"
budget = re.search(r"const PREVIEW_BYTES: usize = (\d+);", preview.read_text())
if not budget or int(budget[1]) > 512:
    sys.exit(f"{preview}: compact snippet previews must stay within 512 bytes")
for path in [manager, app / "workspace/pickers/snippets_ui.rs"]:
    if not re.search(r"preview\(&entry\.snippet\.body\)", path.read_text()):
        sys.exit(f"{path}: bound snippet body previews")

merge = snippet_source.split("pub fn merge_entries(", 1)[1].split("\n}", 1)[0]
if re.search(r"\.sort(?:_unstable)?_by(?:_key)?\s*\([^;]*?\.to_lowercase\(", merge):
    sys.exit(f"{store}: normalize snippet sort keys once per entry")
actions = panel.read_text().split("pub fn prioritized_action_sessions(", 1)[1].split("\n}", 1)[0]
if re.search(r"sessions\s*\.\s*(?:to_vec|sort\w*)\s*\(", actions) or "MAX_LIVE_SESSIONS" not in actions:
    sys.exit(f"{panel}: bound session ranking before cloning")

sidebar = dialogs.split("fn render_sidebar(", 1)[1].split("\n    }", 1)[0]
if "gpui::uniform_list(" not in sidebar or re.search(r"\.entries\s*\.iter\(|SidebarRows::build", sidebar):
    sys.exit(f"{manager}: render only visible snippet rows using precomputed indices")
row = dialogs.split("fn sidebar_row(", 1)[1].split("\n    }", 1)[0]
if "entry.entry_id()" not in row:
    sys.exit(f"{manager}: identify snippet rows by entry, not position alone")

repository = core / "repository.rs"
repos = repository.read_text()
lookup = repos.split("fn remember_path(", 1)[1].split("\n    }", 1)[0]
if "self.paths.len() >= PATH_LIMIT" not in lookup or "self.paths.remove(" not in lookup:
    sys.exit(f"{repository}: bound repository path hints before inserting")
if repos.count("self.paths.insert(") != 1 or "hit.expires > now" not in repos.split("fn resolve_at(", 1)[1]:
    sys.exit(f"{repository}: route repository hints through expiration and eviction")

telemetry = app / "telemetry.rs"
repair = telemetry.read_text().split("rebuild_transcript_derived_runs(REPAIR_LIMIT)", 1)[1].split("})),", 1)[0]
if not all(f"{view}.invalidate_all()" in repair for view in ("hover", "analytics")):
    sys.exit(f"{telemetry}: invalidate both views after repairing metrics")
tickets = app / "telemetry/cache.rs"
if "self.next_generation.fetch_add(" not in tickets.read_text():
    sys.exit(f"{tickets}: allocate refresh generations across cache clears")

updater = Path(__file__).with_name("update-macos-production.command")
update_source = updater.read_text()
if (
    update_source.count("approved_days=args.codex_session_day") != 2
    or update_source.count("approved_days=approved_days") != 2
    or "os.walk(sessions, followlinks=False)" not in update_source
):
    sys.exit(f"{updater}: verify explicit Codex days in both dry run and apply without following arbitrary links")

if (
    update_source.count("required_panes=args.require_codex_pane") != 2
    or "required_panes=required_panes" not in update_source
):
    sys.exit(f"{updater}: enforce required Codex panes in both dry run and apply")
