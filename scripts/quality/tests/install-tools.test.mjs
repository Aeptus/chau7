import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { archives, checkVersion, installTool, pinned, verifiedArchive } from "../install-tools.mjs";

test("the quality tool manifest uses exact mise pins and SHA-256 for each native tool", () => {
  const versions = new Set(archives.map(a => a.name));
  assert.deepEqual(versions, new Set(["cargo-deny", "golangci-lint", "gitleaks", "ruff", "shellcheck", "swiftformat", "swiftlint"]));
  for (const { key, url, sha256 } of archives) {
    assert.ok(url.includes("/download/" + (url.includes("/download/v") ? "v" : "") + pinned(key) + "/"));
    assert.match(sha256, /^[0-9a-f]{64}$/);
    assert.ok(url.startsWith("https://github.com/"));
  }
  assert.throws(() => pinned("unconfigured"), /pin/);
  const lock = fs.readFileSync(new URL("../audit-tools.lock", import.meta.url), "utf8");
  const requirements = lock.split("\n").filter(line => line && !line.startsWith("#"));
  assert.ok(requirements.some(line => line.startsWith("pip-audit==" + pinned("pipx:pip-audit") + " ")));
  for (const line of requirements) assert.match(line, /^[\w.-]+==[\d.]+ --hash=sha256:[0-9a-f]{64}$/);
});

test("warm archive hits validate the bytes again, corrupt downloads never enter the cache", async t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "chau7-tools-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const bytes = Buffer.from("pinned");
  const asset = { name: "tool", sha256: createHash("sha256").update(bytes).digest("hex") };
  const altered = async () => Buffer.from("altered");
  await assert.rejects(verifiedArchive(dir, asset, altered), /digest/);
  assert.deepEqual(fs.readdirSync(dir), []);
  assert.deepEqual(await verifiedArchive(dir, asset, async () => bytes), bytes);
  assert.deepEqual(await verifiedArchive(dir, asset, () => assert.fail("cache miss")), bytes);
  const cache = path.join(dir, asset.sha256);
  fs.writeFileSync(cache, "corrupt");
  await assert.rejects(verifiedArchive(dir, asset, altered), /digest/);
  fs.unlinkSync(cache);
  fs.symlinkSync(import.meta.filename, cache);
  await assert.rejects(verifiedArchive(dir, asset, altered), /regular/);
});

test("tool checks reject wrong versions and incompatible Go compilers", () => {
  const name = "golangci-lint";
  const version = pinned("aqua:golangci/golangci-lint");
  const line = "golangci-lint has version " + version + " built with ";
  const current = "go" + pinned("go").split(".").slice(0, 2).join(".") + ".0";
  checkVersion(name, version, line + current + " from release");
  assert.throws(() => checkVersion(name, version, line + "go1.18.11"), /compiler/);
  assert.throws(() => checkVersion(name, version, line + "unknown"), /compiler/);
  checkVersion("shellcheck", "0.11.0", "ShellCheck\nversion: 0.11.0\n");
  for (const v of ["", "0.11.01", "0.11.0-rc", "10.11.0"]) {
    assert.throws(() => checkVersion("shellcheck", "0.11.0", v), /version/);
  }
});

test("the installer extracts just the pinned executable and checks the actual CLI", async t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "chau7-tool-archive-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const bin = path.join(root, "bin");
  const cache = path.join(root, "cache");
  fs.mkdirSync(bin);
  fs.mkdirSync(cache);
  fs.writeFileSync(path.join(root, "demo"), '#!/bin/sh\ntest "$1" = --version || exit 1\necho demo 1.2.3\n');
  fs.writeFileSync(path.join(root, "unrelated"), "extra");
  const bytes = execFileSync("/usr/bin/tar", ["-czf", "-", "demo", "unrelated"], { cwd: root });
  const sha256 = createHash("sha256").update(bytes).digest("hex");
  fs.writeFileSync(path.join(cache, sha256), bytes);
  const tool = { name: "demo", member: "demo", version: "1.2.3", url: "demo.tar.gz", sha256 };
  await installTool(cache, bin, tool);
  assert.deepEqual(fs.readdirSync(bin), ["demo"]);
  fs.unlinkSync(path.join(bin, "demo"));
  await assert.rejects(installTool(cache, bin, { ...tool, version: "1.2.4" }), /expected version/);
});

test("CI pins actions, verifies restored archives, and reserves shared writes for main", () => {
  const ci = fs.readFileSync(new URL("../../../.github/workflows/ci.yml", import.meta.url), "utf8");
  assert.doesNotMatch(ci, /brew install|go install|cargo install/);
  const uses = [...ci.matchAll(/uses: (\S+)/g)];
  assert.ok(uses.length > 5);
  for (const [, ref] of uses) assert.match(ref, /@[a-f0-9]{40}$/);
  const restore = ci.indexOf("actions/cache/restore@");
  const verify = ci.indexOf("run: node scripts/quality/install-tools.mjs\n");
  const save = ci.indexOf("actions/cache/save@");
  assert.ok(restore > 0 && verify > restore && save > verify);
  assert.match(ci.slice(verify, save), /github.event_name == 'push' && github.ref == 'refs\/heads\/main'/);
  assert.match(ci, /hashFiles\('mise.toml', 'scripts\/quality\/install-tools.mjs', 'scripts\/quality\/audit-tools.lock'\)/);
  const keys = [...ci.matchAll(/^ +key: (chau7-tools-.*)$/gm)].map(match => match[1]);
  assert.equal(keys.length, 2);
  assert.equal(keys[0], keys[1]);
  assert.match(ci, /CHAU7_FULL_SUITE:.*steps.plan.outputs.full/);
});
