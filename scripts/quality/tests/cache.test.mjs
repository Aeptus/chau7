import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { acceptedAttestation, buildCacheKey, cacheDisabled, cacheResultPath, pruneOldLogs, readCacheEntry, writeCacheEntry, writeAttestation } from "../cache.mjs";

function makeRepo() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "chau7-quality-cache-"));
  execFileSync("git", ["init"], { cwd: root, stdio: "ignore" });
  execFileSync("git", ["config", "user.email", "quality@example.test"], { cwd: root });
  execFileSync("git", ["config", "user.name", "Quality Tests"], { cwd: root });
  fs.mkdirSync(path.join(root, "scripts/quality"), { recursive: true });
  for (const file of ["runner.mjs", "registry.mjs", "cache.mjs", "helpers.mjs"]) {
    fs.writeFileSync(path.join(root, "scripts/quality", file), `${file}\n`);
  }
  fs.writeFileSync(path.join(root, "config.json"), "{}\n");
  fs.writeFileSync(path.join(root, "input.txt"), "one\n");
  execFileSync("git", ["add", "."], { cwd: root });
  execFileSync("git", ["commit", "-m", "base"], { cwd: root, stdio: "ignore" });
  return root;
}

function context(root) {
  return {
    root,
    mode: "prepush",
    full: false,
    changedFiles: ["input.txt"],
  };
}

const gate = {
  id: "cache-test",
  scope: "changed",
  cacheable: true,
  inputs: ["config.json"],
};

test("cache key changes when registry code changes", () => {
  const root = makeRepo();
  const before = buildCacheKey(gate, context(root));
  fs.writeFileSync(path.join(root, "scripts/quality/registry.mjs"), "changed\n");
  const after = buildCacheKey(gate, context(root));
  assert.notEqual(before, after);
});

test("cache key changes when config input changes", () => {
  const root = makeRepo();
  const before = buildCacheKey(gate, context(root));
  fs.writeFileSync(path.join(root, "config.json"), "{\"changed\":true}\n");
  const after = buildCacheKey(gate, context(root));
  assert.notEqual(before, after);
});

test("cache key changes when untracked files appear in declared input directories", () => {
  const root = makeRepo();
  const dirGate = { ...gate, inputs: ["inputs"] };
  fs.mkdirSync(path.join(root, "inputs"));
  fs.writeFileSync(path.join(root, "inputs/tracked.txt"), "tracked\n");
  execFileSync("git", ["add", "inputs/tracked.txt"], { cwd: root });
  execFileSync("git", ["commit", "-m", "inputs"], { cwd: root, stdio: "ignore" });

  const before = buildCacheKey(dirGate, context(root));
  fs.writeFileSync(path.join(root, "inputs/untracked.txt"), "untracked\n");
  const after = buildCacheKey(dirGate, context(root));
  assert.notEqual(before, after);
});

test("cache disabled honors canonical and backward-compatible env vars", () => {
  const oldQuality = process.env.AEPTUS_QUALITY_DISABLE_CACHE;
  const oldPrepush = process.env.AEPTUS_PREPUSH_DISABLE_CACHE;
  try {
    delete process.env.AEPTUS_QUALITY_DISABLE_CACHE;
    delete process.env.AEPTUS_PREPUSH_DISABLE_CACHE;
    assert.equal(cacheDisabled(), false);
    process.env.AEPTUS_QUALITY_DISABLE_CACHE = "1";
    assert.equal(cacheDisabled(), true);
    delete process.env.AEPTUS_QUALITY_DISABLE_CACHE;
    process.env.AEPTUS_PREPUSH_DISABLE_CACHE = "1";
    assert.equal(cacheDisabled(), true);
  } finally {
    if (oldQuality === undefined) delete process.env.AEPTUS_QUALITY_DISABLE_CACHE;
    else process.env.AEPTUS_QUALITY_DISABLE_CACHE = oldQuality;
    if (oldPrepush === undefined) delete process.env.AEPTUS_PREPUSH_DISABLE_CACHE;
    else process.env.AEPTUS_PREPUSH_DISABLE_CACHE = oldPrepush;
  }
});

test("attestation acceptance and rejection depend on matching fingerprints", () => {
  const root = makeRepo();
  const ctx = {
    root,
    mode: "prepush-full",
    headSha: "head",
    repositoryFingerprint: "repo",
    registryFingerprint: "registry",
    runnerFingerprint: "runner",
    lockfileFingerprint: "locks",
  };
  const gate = { id: "expensive-gate", attestableBy: ["order66-full-rebuild-all"] };

  const file = writeAttestation("order66-full-rebuild-all", ctx, ["expensive-gate"]);
  assert.equal(acceptedAttestation(gate, ctx)?.name, "order66-full-rebuild-all");
  assert.equal(acceptedAttestation(gate, { ...ctx, registryFingerprint: "changed" }), null);
  const proof = JSON.parse(fs.readFileSync(file, "utf8"));
  for (const override of [{ name: "unrelated" }, { gates: "expensive-gate-extra" },
    { writtenAt: "missing" }, { writtenAt: new Date(Date.now() + 3600000).toISOString() }]) {
    fs.writeFileSync(file, JSON.stringify({ ...proof, ...override }));
    assert.equal(acceptedAttestation(gate, ctx), null);
  }
  fs.writeFileSync(file, JSON.stringify(proof));
  const key = "AEPTUS_ORDER66_ATTESTATION_MAX_AGE_MINUTES";
  const old = process.env[key];
  try {
    for (const invalid of ["invalid", "0", "Infinity"]) {
      process.env[key] = invalid;
      assert.equal(acceptedAttestation(gate, ctx), null);
    }
  } finally {
    if (old === undefined) delete process.env[key];
    else process.env[key] = old;
  }
});

test("cache accepts only current successful results and prunes old owned files", () => {
  const root = makeRepo();
  const ctx = context(root);
  const key = buildCacheKey(gate, ctx);
  const file = cacheResultPath(key, root);
  writeCacheEntry(gate, ctx, { status: "passed" }, key);
  assert.equal(readCacheEntry(gate, ctx).hit, true);
  const entry = JSON.parse(fs.readFileSync(file, "utf8"));
  for (const override of [{ schema: "old" }, { key: "wrong" }, { mode: "staged" },
    { gate: "other" }, { writtenAt: "invalid" }, { writtenAt: new Date(0).toISOString() }]) {
    fs.writeFileSync(file, JSON.stringify({ ...entry, ...override }));
    assert.equal(readCacheEntry(gate, ctx).hit, false);
  }
  const other = path.join(path.dirname(file), "preserve.json");
  fs.writeFileSync(other, "{}");
  for (const target of [file, other]) fs.utimesSync(target, 1, 1);
  pruneOldLogs(root);
  assert.equal(fs.existsSync(file), false);
  assert.equal(fs.existsSync(other), true);
});

test("cache tracks executable bits and paths with line breaks", (t) => {
  const root = makeRepo();
  t.after(() => fs.rmSync(root, {recursive: true, force: true}));
  const target = { ...gate, inputs: ["scripts"] };
  const pathWithNewline = path.join(root, "scripts", "two\nlines");
  fs.writeFileSync(pathWithNewline, "version one");
  const key = () => buildCacheKey(target, context(root));
  const before = key();
  fs.writeFileSync(pathWithNewline, "version two");
  const changed = key();
  assert.notEqual(changed, before);
  fs.chmodSync(pathWithNewline, 0o755);
  assert.notEqual(key(), changed);
});

test("Go routing and cache keys agree on shared config, target and independent lockfiles", async t => {
  const { gates } = await import("../registry.mjs");
  const root = makeRepo();
  t.after(() => fs.rmSync(root, {recursive: true, force: true}));
  const proxy = gates.find(candidate => candidate.id === "go-proxy-static-tests");
  const go = "services/chau7-proxy/proxy.go";
  const lock = "services/chau7-relay/package-lock.json";
  const write = (file, value) => {
    fs.mkdirSync(path.dirname(path.join(root, file)), {recursive: true});
    fs.writeFileSync(path.join(root, file), value);
  };
  write(go, "original");
  const key = () => buildCacheKey(proxy, { ...context(root), changedFiles: [go, "README.md", lock] });
  const first = key();
  write(lock, "relay");
  write("README.md", "mixed change");
  assert.equal(key(), first);
  write(".golangci.yml", "config");
  const config = key();
  assert.notEqual(config, first);
  for (const id of ["go-proxy-static-tests", "go-remote-static-tests"]) {
    assert.ok(gates.find(candidate => candidate.id === id).applies({changedFiles: [".golangci.yml"]}));
  }
  write(go, "edited source");
  assert.notEqual(key(), config);
  const old = process.env.GOOS;
  t.after(() => { if (old === undefined) delete process.env.GOOS; else process.env.GOOS = old; });
  process.env.GOOS = "darwin";
  const darwin = key();
  process.env.GOOS = "linux";
  assert.notEqual(key(), darwin);
});

test("native gates track workspace pins and disable reuse if tool discovery fails", async t => {
  const { gates } = await import("../registry.mjs");
  const root = makeRepo();
  t.after(() => fs.rmSync(root, {recursive: true, force: true}));
  for (const id of ["ios-app-build", "ios-app-tests", "ios-audit"]) {
    const native = gates.find(candidate => candidate.id === id);
    for (const changed of ["crates/Cargo.toml", "crates/Cargo.lock", "crates/rust-toolchain.toml", "crates/chau7_md/Cargo.toml"]) {
      assert.ok(native.applies({ changedFiles: [changed] }), id + " " + changed);
      assert.ok(native.inputs.includes(changed));
    }
  }
  const unknown = {...gate, cacheTools: [["no-such-chau7-tool", "--version"]]};
  const ctx = context(root);
  writeCacheEntry(unknown, ctx, {status:"passed"}, buildCacheKey(unknown, ctx));
  assert.equal(readCacheEntry(unknown, ctx).hit, false);
  assert.equal(readCacheEntry(unknown, ctx).disabled, true);
});

test("a package-only Rust test pass cannot cover another package on the same checkout", async t => {
  const { gates } = await import("../registry.mjs");
  const root = makeRepo();
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const tests = gates.find(candidate => candidate.id === "rust-terminal-tests");
  const key = (...changedFiles) => buildCacheKey(tests, { ...context(root), changedFiles }, []);
  const terminal = "crates/chau7_terminal/src/ffi.rs";
  const markdown = "crates/chau7_md/src/main.rs";
  assert.notEqual(key(terminal), key(markdown));
  assert.notEqual(key(terminal), key(terminal, markdown));
  assert.equal(key(terminal), key("CHANGELOG.md", terminal));
});
