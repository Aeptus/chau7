import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { gates } from "../registry.mjs";

const source = path => fs.readFileSync(new URL("../../../" + path, import.meta.url), "utf8");
const ci = source(".github/workflows/ci.yml");

test("PR checks preload dependencies and run the live audit separately from frozen checks", async () => {
  assert.match(ci, /cargo fetch --locked/);
  assert.match(ci, /bash services\/chau7-proxy\/check-reproducible.sh/);
  const local = source("scripts/ci-local");
  for (const command of ["clippy", "test"]) {
    assert.ok(local.includes("cargo " + command + " --frozen"));
  }
  assert.match(local, /cargo deny --all-features check/);
  for (const id of ["rust-terminal-static", "rust-terminal-tests"]) {
    const calls = [];
    const result = await gates.find(g => g.id === id).run({
      exec: async (cmd, args, options) => {
        calls.push({ cmd, args, options });
        return { status: "passed" };
      },
    });
    assert.equal(result.status, "passed");
    const build = calls.find(({args}) => ["test", "clippy"].includes(args[0]));
    assert.ok(build.args.includes("--frozen"));
    assert.equal(build.options.env.CARGO_NET_OFFLINE, "true");
  }
});
