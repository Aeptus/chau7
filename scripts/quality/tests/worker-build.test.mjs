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
