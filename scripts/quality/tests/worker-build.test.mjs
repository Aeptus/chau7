import assert from "node:assert/strict";
import test from "node:test";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { checkBundle } from "../worker-build.mjs";

test("budget counts split chunks but excludes source maps", t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "bundle-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  assert.throws(() => checkBundle(dir, "chau7-issues"), /Missing worker/);
  fs.writeFileSync(path.join(dir, "worker.js"), Buffer.alloc(32768));
  fs.writeFileSync(path.join(dir, "worker.js.map"), "map");
  assert.equal(checkBundle(dir, "chau7-issues"), 32768);
  fs.writeFileSync(path.join(dir, "chunk.js"), "x");
  assert.throws(() => checkBundle(dir, "chau7-issues"), /exceeds/);
});

test("private build keys and raw Worker errors stay out of artifacts and logs", async t => {
  const { audit } = await import("../../audit-non-app.mjs");
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "worker-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  fs.writeFileSync(path.join(dir, "worker.js"), "VITE_APNS_PRIVATE_KEY");
  assert.throws(() => checkBundle(dir, "chau7-relay"), /Private configuration/);
  const review = text => audit({ "services/chau7-relay/src/example.js": text });
  assert.equal(review("console.error('operation', error); process.env.SECRET").length, 2);
  assert.deepEqual(review("console.warn('operation', response.status);"), []);
});

test("the larger relay budget cannot be applied to an unknown target", t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "bundle-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  fs.writeFileSync(path.join(dir, "worker.js"), Buffer.alloc(88 * 1024));
  assert.equal(checkBundle(dir, "chau7-relay"), 88 * 1024);
  assert.throws(() => checkBundle(dir, "chau7-issues"), /exceeds/);
  assert.throws(() => checkBundle(dir, "unknown"), /Missing bundle budget/);
});

test("the bundle CLI uses the package's Wrangler and propagates failure", async t => {
  const { spawnSync } = await import("node:child_process");
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "worker-cli-"));
  t.after(() => fs.rmSync(root, {recursive: true, force: true}));
  const cwd = path.join(root, "chau7-relay");
  const dir = path.join(cwd, "node_modules/wrangler/bin");
  fs.mkdirSync(dir, {recursive: true});
  const local = path.join(dir, "wrangler.js");
  fs.writeFileSync(path.join(root, "wrangler"), "#!/bin/sh\nexit 0\n", {mode:0o755});
  const run = () => spawnSync(process.execPath, [path.resolve("scripts/quality/worker-build.mjs")], {
    cwd, encoding:"utf8", env:{...process.env, PATH:root + path.delimiter + process.env.PATH},
  });
  fs.writeFileSync(local, `require("node:fs").writeFileSync(process.argv.at(-1) + "/worker.js", "123")`);
  const result = run();
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /chau7-relay bundle uses 3 of/);
  fs.writeFileSync(local, "process.exit(17)");
  assert.notEqual(run().status, 0);
  fs.unlinkSync(local);
  assert.notEqual(run().status, 0);
});
