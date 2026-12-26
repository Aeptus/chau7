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
