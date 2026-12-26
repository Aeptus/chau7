import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const root = mkdtempSync(join(tmpdir(), "chau7-exports-"));
try {
  const script = join(root, "scripts/check-rust-reachability.mjs");
  mkdirSync(join(root, "scripts"));
  copyFileSync(new URL("./check-rust-reachability.mjs", import.meta.url), script);
  const core = join(root, "crates/chau7_next_core/src");
  mkdirSync(core, { recursive: true });
  const app = join(root, "crates/chau7_next/src");
  mkdirSync(join(app, "panel"), { recursive: true });
  writeFileSync(join(app, "main.rs"), "// mod panel;\n");
  const run = () => spawnSync(process.execPath, [script], { encoding: "utf8" });
  writeFileSync(join(core, "lib.rs"), "// stray_export\npub fn stray_export() {}\n");
  writeFileSync(join(core, "query.rs"), 'const SQL: &str = "SeLeCt runs.*, count(*) FROM runs";');
  const sqlStart = performance.now();
  const wildcard = run();
  assert.equal(wildcard.status, 1, wildcard.stderr);
  assert.match(wildcard.stderr, /query\.rs:1 name SQL result columns/);
  process.stdout.write("Rejected wildcard projection in " + (performance.now() - sqlStart).toFixed(1) + " ms\n");
  writeFileSync(join(core, "query.rs"), 'const SQL: &str = "SELECT count(*) FROM runs";');
  const started = performance.now();
  const bad = run();
  const ms = performance.now() - started;
  assert.equal(bad.status, 1, bad.stderr);
  assert.match(bad.stderr, /lib\.rs:2 unused core export stray_export/);
  process.stdout.write(`Rejected unused export in ${ms.toFixed(1)} ms\n`);
  writeFileSync(join(app, "main.rs"), "fn main() { chau7_next_core::stray_export(); }");

  writeFileSync(join(app, "panel/mod.rs"), "pub(crate) mod row;\n");
  writeFileSync(join(app, "panel/row.rs"), "");
  writeFileSync(join(app, "panel/row.rs"), 'fn label() { time.format("%Y-%m-%d %H:%M"); }');
  const labelStart = performance.now();
  const label = run();
  assert.equal(label.status, 1, label.stderr);
  assert.match(label.stderr, /row\.rs use crate::l10n/);
  process.stdout.write("Rejected inline date label in " + (performance.now() - labelStart).toFixed(1) + " ms\n");
  writeFileSync(join(app, "panel/row.rs"), "");
  const start = performance.now();
  const orphan = run();
  const elapsed = performance.now() - start;
  assert.equal(orphan.status, 1, orphan.stderr);
  assert.match(orphan.stderr, /panel\/mod\.rs:1 unreachable GPUI module/);
  assert.match(orphan.stderr, /panel\/row\.rs:1 unreachable GPUI module/);
  process.stdout.write("Rejected disconnected modules in " + elapsed.toFixed(1) + " ms\n");

  writeFileSync(join(app, "main.rs"),
    '#[cfg(target_os = "macos")]\n#[path = "panel/mod.rs"]\nmod controls;\n' +
    'fn main() { chau7_next_core::stray_export(); }\n');
  const states = join(core, "state.rs");
  writeFileSync(states, "struct Write { is_pending: bool, has_failed: bool, is_completed: bool }");
  const before = performance.now();
  const invalid = run();
  assert.equal(invalid.status, 1, invalid.stderr);
  assert.match(invalid.stderr, /state\.rs:1 model lifecycle flags with an enum in Write/);
  process.stdout.write("Rejected lifecycle flags in " + (performance.now() - before).toFixed(1) + " ms\n");
  writeFileSync(states, "struct View { is_ready: bool, is_visible: bool, has_focus: bool }");
  mkdirSync(join(app, "panes"));
  writeFileSync(join(app, "panes/preview.rs"), "struct PreviewPane { loading: bool }\nfn jump() { task.detach(); }");
  const previewStart = performance.now();
  const preview = run();
  assert.equal(preview.status, 1, preview.stderr);
  assert.match(preview.stderr, /apply preview selection/);
  assert.match(preview.stderr, /model lifecycle flags with an enum in PreviewPane/);
  process.stdout.write("Rejected stale preview pattern in " + (performance.now() - previewStart).toFixed(1) + " ms\n");
  rmSync(join(app, "panes/preview.rs"));
  for (const legacy of ["VecDeque<ApiCallEvent>", "chau7_terminal::chau7_terminal_free_grid_delta", "struct PerfTracker", "SSH_PASSWORD_SERVICE"]) {
    writeFileSync(join(app, "legacy.rs"), legacy);
    const started = performance.now();
    const result = run();
    assert.equal(result.status, 1, result.stderr);
    assert.match(result.stderr, /retired desktop helper/);
    process.stdout.write("Rejected " + legacy + " in " + (performance.now() - started).toFixed(1) + " ms\n");
  }
  rmSync(join(app, "legacy.rs"));
  mkdirSync(join(app, "logging"));
  const helper = join(app, "logging/mod.rs");
  writeFileSync(join(app, "main.rs"),
    "mod logging;\nmod panel;\nfn main() { chau7_next_core::stray_export(); }");
  writeFileSync(helper, "// unused_method()\nimpl Logger {\n    pub fn unused_method(&self) {}\n}");
  const helperStart = performance.now();
  const unused = run();
  assert.equal(unused.status, 1, unused.stderr);
  assert.match(unused.stderr, /logging\/mod\.rs:3 unused desktop helper unused_method/);
  const helperMs = performance.now() - helperStart;
  assert.ok(helperMs < 2000, `Desktop helper check took ${helperMs} ms`);
  process.stdout.write(`Rejected unused desktop method in ${helperMs.toFixed(1)} ms\n`);
  writeFileSync(join(app, "panel/row.rs"), '#[cfg(target_os = "macos")]\nfn render() { logger.unused_method(); }');
  mkdirSync(join(app, "repository"));
  mkdirSync(join(app, "history"));
  writeFileSync(join(app, "main.rs"),
    "mod logging;\nmod panel;\nmod repository;\nmod history;\nfn main() { chau7_next_core::stray_export(); }");
  writeFileSync(join(app, "history/mod.rs"), "mod recorder;");
  const repository = join(app, "repository/mod.rs");
  const recorder = join(app, "history/recorder.rs");
  writeFileSync(repository, "#[allow(dead_code)]\npub fn metadata() {}");
  writeFileSync(recorder, "impl Recorder {\n    #[allow(unused_variables, dead_code)]\n    fn marker(&self) {}\n}");
  const suppressionStart = performance.now();
  const suppressed = run();
  assert.equal(suppressed.status, 1, suppressed.stderr);
  assert.match(suppressed.stderr, /repository\/mod\.rs:1 unconditional dead_code suppression/);
  assert.match(suppressed.stderr, /history\/recorder\.rs:2 unconditional dead_code suppression/);
  const suppressionMs = performance.now() - suppressionStart;
  assert.ok(suppressionMs < 2000, `Suppression check took ${suppressionMs} ms`);
  process.stdout.write(`Rejected desktop suppressions in ${suppressionMs.toFixed(1)} ms\n`);
  writeFileSync(repository, "// #[allow(dead_code)]\npub fn branch() {}");
  writeFileSync(recorder, "#[cfg_attr(not(unix), allow(dead_code))]\nfn platform_hook() {}");
  const good = run();
  assert.equal(good.status, 0, good.stderr);
} finally {
  rmSync(root, { recursive: true, force: true });
}
