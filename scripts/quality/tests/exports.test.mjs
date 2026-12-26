import assert from "node:assert/strict";
import test from "node:test";
import { unusedExports } from "../check-exports.mjs";

test("private exports require imports from the defining module", () => {
  const sources = new Map([
    ["services/chau7-relay/src/a.js", "export const A = 1;\nexport function unused() {}"],
    ["services/chau7-issues/src/worker.js", "import {A as alias} from '../../chau7-relay/src/a.js'"],
    ["services/chau7-relay/test/a.js", "import { unused } from '../src/b.js'"],
  ]);
  assert.deepEqual(unusedExports(sources), ["services/chau7-relay/src/a.js:2 unused export unused"]);
  sources.set("services/chau7-relay/test/a.js", "import { unused } from '../src/a.js'");
  assert.deepEqual(unusedExports(sources), []);
});

test("test imports and disconnected cycles do not mount Worker modules", () => {
  const src = "services/chau7-issues/src/";
  const sources = new Map([
    [src + "worker.js", "import './setup.js'; export * from './rpc';\n// import './nested/a.js';"],
    [src + "rpc/index.ts", "export class Binding {}"],
    [src + "setup.js", "import('./nested/lazy');"],
    [src + "nested/lazy.ts", "export function load() {}"],
    [src + "nested/a.js", "import './b.js'"],
    [src + "nested/b.js", "import './a.js'"],
    ["services/chau7-issues/test/a.js", "import '../src/nested/a.js'"],
  ]);
  assert.deepEqual(unusedExports(sources), [
    src + "nested/a.js:1 unreachable Worker module",
    src + "nested/b.js:1 unreachable Worker module",
  ]);
  sources.set(src + "nested/lazy.ts", "import './a.js'");
  sources.set(src + "nested/a.js", "import './b.js';\nexport const orphan = 1;");
  assert.deepEqual(unusedExports(sources), [src + "nested/a.js:2 unused export orphan"]);
});
