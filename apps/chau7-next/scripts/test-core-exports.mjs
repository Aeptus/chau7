import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const root = mkdtempSync(join(tmpdir(), "chau7-exports-"));
try {
  const script = join(root, "scripts/check-core-exports.mjs");
  mkdirSync(join(root, "scripts"));
  copyFileSync(new URL("./check-core-exports.mjs", import.meta.url), script);
  const core = join(root, "crates/chau7_next_core/src");
  mkdirSync(core, { recursive: true });
  const run = () => spawnSync(process.execPath, [script], { encoding: "utf8" });
  writeFileSync(join(core, "lib.rs"), "// stray_export\npub fn stray_export() {}\n");
  const started = performance.now();
  const bad = run();
  const ms = performance.now() - started;
  assert.equal(bad.status, 1, bad.stderr);
  assert.match(bad.stderr, /lib\.rs:2 unused core export stray_export/);
  process.stdout.write(`Rejected unused export in ${ms.toFixed(1)} ms\n`);
  writeFileSync(join(root, "crates/main.rs"), "fn main() { chau7_next_core::stray_export(); }");
  const good = run();
  assert.equal(good.status, 0, good.stderr);
} finally {
  rmSync(root, { recursive: true, force: true });
}
