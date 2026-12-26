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
