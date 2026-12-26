import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { spawnSync } from "node:child_process";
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

test("Linux restores exact image and compiler caches and publishes only from tested main", () => {
  const desktop = source(".github/workflows/chau7-next.yml");
  assert.doesNotMatch(desktop, /setup-buildx-action|build-push-action/);
  const steps = desktop.split(/^      - /m);
  for (const id of ["image", "compiler"]) {
    const restore = steps.find(step => step.includes("id: " + id + "\n"));
    assert.ok(restore, "missing " + id + " cache");
    assert.match(restore, /actions\/cache\/restore@[a-f0-9]{40}/);
    assert.doesNotMatch(restore, /restore-keys:/);
    assert.ok(restore.includes("runner.arch") && restore.includes(".github/desktop.Dockerfile"));
    if (id === "compiler") {
      assert.ok(restore.includes("Cargo.lock") && restore.includes("rust-toolchain.toml"));
    }
    const save = steps.find(step => step.includes("steps." + id + ".outputs.cache-primary-key"));
    assert.match(save, /actions\/cache\/save@[a-f0-9]{40}/);
    assert.ok(save.includes("github.event_name == 'push' && github.ref == 'refs/heads/main'"));
    assert.ok(save.includes("steps." + id + ".outputs.cache-hit != 'true'"));
    assert.ok(desktop.indexOf(save) > desktop.indexOf("Verify a clean build checkout"));
  }
});

test("exact Linux image hits skip the build and broken archives fall back to the pinned image", () => {
  const desktop = source(".github/workflows/chau7-next.yml");
  const step = desktop.split(/^      - /m).find(block => block.includes("docker load"));
  const script = step.split("run: |")[1];
  // Only the mock writes to descriptor 3. Shell startup diagnostics stay on stderr.
  const docker = 'docker() { echo "$1" >&3; [[ "$1" != "$FAIL" ]]; }';
  for (const [hit, fail, calls] of [
    ["true", "", "load image"],
    ["false", "", "build"],
    ["true", "load", "load build"],
    ["true", "image", "load image build"],
    ["false", "build", "build"],
  ]) {
    const run = spawnSync("/bin/bash", ["--noprofile", "--norc", "-c", docker + "\n" + script], {
      env: { PATH: "/usr/bin:/bin", HOME: process.env.HOME, IMAGE_HIT: hit, RUNNER_TEMP: "temp", FAIL: fail },
      stdio: ["ignore", "pipe", "pipe", "pipe"],
      cwd: new URL("../../../apps/chau7-next/", import.meta.url),
      encoding: "utf8",
    });
    assert.equal(run.status, fail === "build" ? 1 : 0, run.stderr);
    assert.equal(run.output[3].trim().split("\n").join(" "), calls, run.stderr);
  }
});

test("offline Cargo uses the bounded, checksum-pinned sccache inside the container", () => {
  const wrapper = source(".github/desktop-check.sh");
  const image = source(".github/desktop.Dockerfile");
  assert.match(image, /sccache-v\d+\.\d+\.\d+/);
  assert.equal(image.match(/digest=[a-f0-9]{64} /g)?.length, 2);
  assert.match(image, /\$digest  \/tmp\/sccache\.tar\.gz" \| sha256sum -c -[\s\S]*tar /);
  assert.match(wrapper, /--env RUSTC_WRAPPER=\/usr\/local\/bin\/sccache/);
  assert.match(wrapper, /dst=\/sccache"/);
  assert.match(wrapper, /--env SCCACHE_DIR=\/sccache --env SCCACHE_CACHE_SIZE=\d+[MG]/);
  assert.match(wrapper, /sccache --show-stats/);
});

test("warm workspace edits use Cargo directly and cacheable CI builds use sccache", () => {
  const mock = [
    "git() { echo /repo; }", "rustc() { echo /rust; }",
    "mkdir() { :; }", "exec() { printf '%s\\n' \"$@\"; }",
  ].join("\n");
  for (const useCache of ["", "true"]) {
    const run = spawnSync("/bin/bash", ["-c", mock + "\n" + source(".github/desktop-check.sh"), "test", "cargo", "check"], {
      env: { PATH: "/usr/bin:/bin", HOME: "/home", RUNNER_OS: "Linux", CHAU7_SCCACHE: useCache },
      encoding: "utf8",
    });
    assert.equal(run.status, 0, run.stderr);
    assert.ok(run.stdout.endsWith("cargo\ncheck\n"));
    if (useCache) {
      assert.match(run.stdout, /RUSTC_WRAPPER=\/usr\/local\/bin\/sccache/);
      assert.match(run.stdout, /CARGO_INCREMENTAL=0/);
    } else {
      assert.doesNotMatch(run.stdout, /RUSTC_WRAPPER=|CARGO_INCREMENTAL=0|--show-stats/);
      assert.match(run.stdout, /CARGO_INCREMENTAL\n/);
    }
  }
  const desktop = source(".github/workflows/chau7-next.yml");
  const enable = desktop.split(/^      - /m).find(step => step.includes("CHAU7_SCCACHE=true"));
  assert.ok(enable.includes("steps.compiler.outputs.cache-hit == 'true' || (github.event_name == 'push' && github.ref == 'refs/heads/main')"));
});
