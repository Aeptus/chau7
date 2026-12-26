import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { execFileSync, spawnSync } from "node:child_process";
import { runQuality, checkDirtyWorktree } from "../runner.mjs";

function makeRepo() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "chau7-quality-runner-"));
  execFileSync("git", ["init"], { cwd: root, stdio: "ignore" });
  execFileSync("git", ["config", "user.email", "quality@example.test"], { cwd: root });
  execFileSync("git", ["config", "user.name", "Quality Tests"], { cwd: root });
  fs.writeFileSync(path.join(root, "README.md"), "base\n");
  execFileSync("git", ["add", "README.md"], { cwd: root });
  execFileSync("git", ["commit", "-m", "base"], { cwd: root, stdio: "ignore" });
  return root;
}

async function withDirtyWorktreeOverride(value, operation) {
  const previous = process.env.AEPTUS_SKIP_DIRTY_WORKTREE_CONFIRM;
  try {
    if (value === undefined) delete process.env.AEPTUS_SKIP_DIRTY_WORKTREE_CONFIRM;
    else process.env.AEPTUS_SKIP_DIRTY_WORKTREE_CONFIRM = value;
    return await operation();
  } finally {
    if (previous === undefined) delete process.env.AEPTUS_SKIP_DIRTY_WORKTREE_CONFIRM;
    else process.env.AEPTUS_SKIP_DIRTY_WORKTREE_CONFIRM = previous;
  }
}

test("include filter runs only the requested gate", async () => {
  const summary = await runQuality(["--mode=staged", "--include=quality-registry-schema"], "");
  assert.equal(summary.ok, true);
  assert.deepEqual(summary.selected, ["quality-registry-schema"]);
});

test("local push hook selects only lightweight integrity checks even for high-impact changes", async () => {
  const hook = fs.readFileSync(".husky/pre-push", "utf8");
  const include = hook.match(/--include=([^\s]+)/)?.[1];
  assert.equal(include, "prepush-dirty-worktree,release-tag-trigger");
  const summary = await withDirtyWorktreeOverride("1", () => runQuality(
    ["--mode=prepush", "--full", `--include=${include}`], "",
  ));
  assert.equal(summary.ok, true);
  assert.deepEqual(summary.selected, ["prepush-dirty-worktree"]);
  const workflow = fs.readFileSync(".github/workflows/ci.yml", "utf8");
  assert.match(workflow, /^        run: pnpm quality:prepush$/m);
});

test("skip filter removes a gate", async () => {
  const summary = await runQuality(
    ["--mode=staged", "--include=quality-registry-schema", "--skip=quality-registry-schema"],
    "",
  );
  assert.equal(summary.ok, true);
  assert.deepEqual(summary.selected, []);
});

test("tag and wave filters select deterministic registry gates", async () => {
  const summary = await runQuality(["--mode=staged", "--tags=registry", "--wave=preflight"], "");
  assert.equal(summary.ok, true);
  assert.deepEqual(summary.selected, ["quality-registry-schema"]);
});

test("JSON CLI output is valid", () => {
  const result = spawnSync(
    process.execPath,
    ["scripts/quality/runner.mjs", "--mode=staged", "--include=quality-registry-schema", "--json"],
    { cwd: process.cwd(), encoding: "utf8" },
  );
  assert.equal(result.status, 0, result.stderr);
  const parsed = JSON.parse(result.stdout);
  assert.equal(parsed.ok, true);
});

test("runner result metadata exposes rerun commands", async () => {
  const summary = await runQuality(
    ["--mode=staged", "--include=quality-registry-schema"],
    "",
  );
  assert.equal(summary.ok, true);
  assert.equal(summary.results[0].rerun, "pnpm quality:local --include=quality-registry-schema");
});

test("dirty worktree fails closed in non-interactive pre-push behavior", async () => {
  const root = makeRepo();
  fs.writeFileSync(path.join(root, "README.md"), "dirty\n");
  const result = await withDirtyWorktreeOverride(undefined, () =>
    checkDirtyWorktree(root, { interactive: false }),
  );
  assert.equal(result.status, "failed");
  assert.match(result.summary, /dirty worktree/);
});

test("dirty worktree can be explicitly acknowledged by env", async () => {
  const root = makeRepo();
  fs.writeFileSync(path.join(root, "README.md"), "dirty\n");
  const result = await withDirtyWorktreeOverride("1", () =>
    checkDirtyWorktree(root, { interactive: false }),
  );
  assert.equal(result.status, "passed");
});

test("dirty worktree check ignores path git wrappers", async () => {
  if (!fs.existsSync("/usr/bin/git")) return;
  const root = makeRepo();
  const bin = fs.mkdtempSync(path.join(os.tmpdir(), "chau7-quality-fake-git-"));
  const fakeGit = path.join(bin, "git");
  fs.writeFileSync(
    fakeGit,
    "#!/bin/sh\nif [ \"$1\" = \"status\" ]; then echo 'ok wrapped'; exit 0; fi\nexec /usr/bin/git \"$@\"\n",
  );
  fs.chmodSync(fakeGit, 0o755);

  const oldPath = process.env.PATH;
  try {
    process.env.PATH = `${bin}${path.delimiter}${oldPath}`;
    const result = await checkDirtyWorktree(root, { interactive: false });
    assert.equal(result.status, "passed");
  } finally {
    process.env.PATH = oldPath;
  }
});

test("a pass cannot be reused when the checked input changed during execution", async t => {
  const { gates } = await import("../registry.mjs");
  const root = makeRepo();
  const previous = process.cwd();
  const id = "test-drift";
  const reads = [];
  const file = path.join(root, "README.md");
  const previousFlags = ["AEPTUS_QUALITY_DISABLE_CACHE", "AEPTUS_PREPUSH_DISABLE_CACHE"].map(key => [key, process.env[key]]);
  t.after(() => {
    process.chdir(previous);
    gates.splice(gates.findIndex(gate => gate.id === id), 1);
    for (const [key, value] of previousFlags) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
    fs.rmSync(root, { recursive: true, force: true });
  });
  for (const [key] of previousFlags) delete process.env[key];
  process.chdir(root);
  gates.push({
    id, modes: ["local"], scope: "repo", wave: "tests", tags: [], inputs: ["README.md"], cacheable: true,
    run() {
      const value = fs.readFileSync(file, "utf8").trim();
      reads.push(value);
      if (value !== "base") return { status: "failed", summary: "invalid input" };
      fs.writeFileSync(file, "invalid");
      return { status: "passed", summary: "checked original" };
    },
  });
  const run = () => runQuality(["--mode=local", "--include=" + id], "");
  const first = await run();
  const second = await run();
  assert.deepEqual(reads, ["base", "invalid"]);
  assert.equal(first.ok, false);
  assert.match(first.results[0].summary, /inputs changed/);
  assert.equal(second.ok, false);
  assert.equal(second.results[0].cached, false);
});
