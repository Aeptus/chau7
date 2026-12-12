import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";

const source = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../..");
function fixture(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "chau7-docs-test-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", args, { cwd: root, stdio: "pipe" });
  git("init", "-q");
  const write = (file, text) => { fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true }); fs.writeFileSync(path.join(root, file), text); };
  write("CHANGELOG.md", "Existing notes\n");
  git("add", "CHANGELOG.md");
  git("-c", "user.name=Quality Tests", "-c", "user.email=quality@example.invalid", "-c", "core.hooksPath=/dev/null", "commit", "-qm", "fixture");
  const run = () => spawnSync(process.execPath, [path.join(source, "scripts/git/check-docs-staged.mjs"), root], { encoding: "utf8", env: { ...process.env, CHAU7_SKIP_DOC_CHECK: "" } });
  return { root, git, write, run };
}
test("tooling changes need no artificial feature or changelog edits", (t) => {
  const f = fixture(t); f.write("scripts/tool.mjs", "export const value = 1;\n"); f.git("add", "scripts/tool.mjs"); assert.equal(f.run().status, 0);
});
test("bugfix needs accurate changelog but unchanged feature inventory is valid", (t) => {
  const f = fixture(t); f.write("apps/chau7-next/crates/chau7_next/src/fix.rs", "// fixed\n"); f.git("add", "apps/chau7-next/crates/chau7_next/src/fix.rs"); assert.equal(f.run().status, 1);
  f.write("CHANGELOG.md", "Fixed terminal hang.\n"); f.git("add", "CHANGELOG.md"); assert.equal(f.run().status, 0);
});
test("reviewable exemption must explain and cover each changed implementation", (t) => {
  const f = fixture(t); const file = "services/example/main.go"; f.write(file, "package main\n"); f.git("add", file);
  f.write(".chau7/docs-exemption.json", JSON.stringify({ reason: "Internal cleanup preserves all product behavior", paths: [] })); f.git("add", ".chau7/docs-exemption.json"); assert.equal(f.run().status, 1);
  f.write(".chau7/docs-exemption.json", JSON.stringify({ reason: "Internal cleanup preserves all product behavior", paths: [file] })); f.git("add", ".chau7/docs-exemption.json"); assert.equal(f.run().status, 0);
});
test("document hygiene inspects staged contents", (t) => {
  const f = fixture(t); f.write("README.md", `[bad](${["", "Users", "person", "file"].join("/")})\n`); f.git("add", "README.md"); f.write("README.md", "repaired but unstaged\n"); assert.equal(f.run().status, 1);
});
test("a changelog turned from a symlink into a file counts as updated", (t) => {
  const f = fixture(t); f.write("docs/CHANGELOG.md", "Moved notes\n");
  fs.rmSync(path.join(f.root, "CHANGELOG.md")); fs.symlinkSync("docs/CHANGELOG.md", path.join(f.root, "CHANGELOG.md"));
  f.git("add", "-A"); f.git("-c", "user.name=Quality Tests", "-c", "user.email=quality@example.invalid", "-c", "core.hooksPath=/dev/null", "commit", "-qm", "symlink");
  fs.rmSync(path.join(f.root, "CHANGELOG.md")); f.write("CHANGELOG.md", "Fixed terminal hang.\n");
  f.write("apps/chau7-next/crates/chau7_next/src/fix.rs", "// fixed\n"); f.git("add", "-A"); assert.equal(f.run().status, 0);
});

test("staged docs reject obsolete relative paths but allow historical permalinks", (t) => {
  const f = fixture(t);
  f.write("docs/index.md", "[plan](repo-audit-2026-06-20-plan.md)\n");
  f.git("add", "docs/index.md");
  assert.match(f.run().stderr, /archived link/);
  f.write("docs/index.md", "[proposal](https://github.com/Aeptus/chau7/blob/208c34f7/spikes/gpui-tabbar/SPEC.md)\n");
  f.git("add", "docs/index.md");
  assert.equal(f.run().status, 0);
});
