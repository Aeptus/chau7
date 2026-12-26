import test from "node:test";
import assert from "node:assert/strict";
import { gates } from "../registry.mjs";

const gate = id => gates.find(g => g.id === id);
const swift = "apps/chau7-ios/Chau7Core/Tests/Chau7CoreTests/Remote/RemoteFrameTests.swift";
const header = "crates/chau7_terminal/tests/header.rs";
const terminal = "crates/chau7_terminal/src/ffi.rs";
const markdown = "crates/chau7_md/src/main.rs";

test("isolated package tests retain their native checks without building the iOS app", () => {
  for (const [file, required] of [[swift, "swift-core-package"], [header, "rust-terminal-tests"]]) {
    const context = { mode: "prepush", changedFiles: [file, "CHANGELOG.md"] };
    assert.ok(gate(required).applies(context));
    assert.ok(gate("ios-audit").applies(context));
    assert.equal(gate("ios-app-build").applies(context), false);
    assert.ok(gate("ios-app-tests").applies({ ...context, mode: "prepush-full" }));
  }
  for (const file of [
    terminal, "crates/chau7_terminal/include/chau7_terminal.h",
    "crates/chau7_terminal/tests/fixtures/data.bin", "crates/Cargo.lock",
    "apps/chau7-ios/Chau7Core/Sources/Chau7Core/RemoteFrame.swift",
    "apps/chau7-ios/Chau7RemoteAppTests/RemoteTerminalComposerTests.swift",
    "apps/chau7-ios/Chau7Core/Tests/Unknown/file.swift", "apps/chau7-ios/new-target",
  ]) {
    assert.ok(gate("ios-app-build").applies({ mode: "prepush", changedFiles: [swift, header, file] }), file);
  }
});

const dependencies = { chau7_terminal: [], chau7_md: [], relay: ["chau7_terminal"], bridge: ["relay"] };
const metadata = {
  workspace_root: "/repo/crates",
  workspace_members: Object.keys(dependencies),
  packages: Object.keys(dependencies).map(name => ({
    id: name, name, manifest_path: "/repo/crates/" + name + "/Cargo.toml",
  })),
  resolve: { nodes: Object.entries(dependencies).map(([id, dependencies]) => ({ id, dependencies })) },
};

async function cargo(changedFiles, graph = metadata) {
  const calls = [];
  const result = await gate("rust-terminal-tests").run({
    changedFiles,
    exec: async (command, args, options) => {
      assert.equal(command, "cargo");
      if (args[0] !== "fetch") {
        assert.ok(args.includes("--frozen") && args.includes("--all-features"));
        assert.equal(options.env.CARGO_NET_OFFLINE, "true");
      }
      calls.push(args);
      return { status: "passed", output: JSON.stringify(graph) };
    },
  });
  assert.equal(result.status, "passed");
  assert.equal(calls.at(-1)[0], "test");
  return calls.at(-1).slice(2, -1);
}

test("frozen Cargo selection includes transitive workspace dependents", async () => {
  assert.deepEqual(await cargo([terminal]), ["--package", "bridge", "--package", "chau7_terminal", "--package", "relay"]);
  assert.deepEqual(await cargo([markdown]), ["--package", "chau7_md"]);
  assert.deepEqual(await cargo([header, "CHANGELOG.md"]), await cargo([terminal]));
});

test("incomplete graphs and broad changes keep the whole workspace", async () => {
  for (const files of [[], [terminal, markdown], ["crates/unknown/src/file.rs"], ["crates/Cargo.lock"],
    [markdown, "crates/rust-toolchain.toml"], ["crates/chau7_terminal/Cargo.toml"]]) {
    assert.deepEqual(await cargo(files), ["--workspace"]);
  }
  for (const resolve of [null, { nodes: metadata.resolve.nodes.slice(1) }]) {
    assert.deepEqual(await cargo([markdown], { ...metadata, resolve }), ["--workspace"]);
  }
});

test("failed and malformed metadata both execute the full test command and preserve failures", async () => {
  for (const graph of [{ status: "failed", summary: "unavailable" }, { status: "passed", output: "invalid" }]) {
    const result = await gate("rust-terminal-tests").run({
      changedFiles: [markdown],
      exec: async (command, args) => {
        if (args[0] === "fetch") return { status: "passed" };
        if (args[0] === "metadata") return graph;
        assert.deepEqual(args, ["test", "--frozen", "--workspace", "--all-features"]);
        return { status: "failed", summary: "test failed" };
      },
    });
    assert.equal(result.summary, "test failed");
  }
});
