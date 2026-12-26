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

test("desktop Linux has pinned native inputs and runs offline after Cargo fetch", () => {
  const desktop = source(".github/workflows/chau7-next.yml");
  assert.doesNotMatch(desktop, /apt-get|ubuntu-latest/);
  assert.match(desktop, /cargo fetch --locked/);
  assert.match(desktop, /cargo tree --frozen -p chau7_terminal/);
  const wrapper = source(".github/desktop-check.sh");
  assert.match(wrapper, /--network none/);
  assert.match(wrapper, /CARGO_NET_OFFLINE=true/);
  for (const cmd of ["test", "clippy"]) {
    assert.ok(desktop.includes("bash ../../.github/desktop-check.sh cargo " + cmd + " --frozen"));
  }
  assert.ok(desktop.includes("git diff --exit-code HEAD -- :/"));
  assert.ok(desktop.includes("git ls-files --others --exclude-standard -- :/"));
  const image = source(".github/desktop.Dockerfile");
  assert.match(image, /FROM \S+@sha256:[0-9a-f]{64}/);
  assert.match(image, /snapshot\.ubuntu\.com\/ubuntu\/\d{8}T\d{6}Z/);
  const release = source(".github/workflows/release.yml");
  assert.match(release, /toolchain: 1\.99\.0/);
  assert.match(release, /cargo fetch --locked/);
});
