import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { audit, readInputs } from "../../../apps/chau7-ios/Scripts/audit.mjs";

const buildScript = fileURLToPath(new URL("../../../apps/chau7-ios/Scripts/build-rust-terminal-ios.sh", import.meta.url));

test("Xcode declares its archive, both linker paths and current Rust source set", () => {
  const { project, rustInputs, rustSources } = readInputs();
  const inputs = { sources: {}, images: [], resources: {}, project, rustInputs, rustSources };
  assert.deepEqual(audit(inputs), []);
  assert.match(audit({ ...inputs, project: project.replace("libchau7_terminal.a", "build.stamp") }).join(), /incremental Rust/);
  // Xcode expands an unquoted ARCHS list into two -L arguments, even
  // though the script output is a single arm64_x86_64 directory.
  const quoted = String.raw`"\"$(CHAU7_RUST_LIB_DIR)\""`;
  const paths = [...project.matchAll(/LIBRARY_SEARCH_PATHS = \(([^;]*)\);/g)];
  assert.equal(paths.length, 2);
  for (const [, list] of paths) assert.ok(list.includes(quoted), list);
  const outputs = [...project.matchAll(/CHAU7_RUST_LIB_DIR = "([^"]+)";/g)];
  assert.equal(outputs.length, 2);
  for (const [, value] of outputs) {
    for (const entry of ["TARGET_TEMP_DIR", "CONFIGURATION", "PLATFORM_NAME", "SDK_NAME", "IPHONEOS_DEPLOYMENT_TARGET", "ARCHS:identifier"]) {
      assert.ok(value.includes("$(" + entry + ")"));
    }
  }
});

const cases = [
  { name: "Xcode Release", platform: "iphoneos", targets: ["aarch64-apple-ios"], xcode: true },
  { name: "duplicate and reversed slices", platform: "iphonesimulator", archs: "x86_64 arm64 arm64", targets: ["aarch64-apple-ios-sim", "x86_64-apple-ios"] },
  { name: "device", platform: "iphoneos", targets: ["aarch64-apple-ios"] },
  { name: "default universal simulator", platform: "iphonesimulator", targets: ["aarch64-apple-ios-sim", "x86_64-apple-ios"] },
  { name: "native Apple Silicon simulator", platform: "iphonesimulator", archs: "arm64", targets: ["aarch64-apple-ios-sim"] },
  { name: "Intel simulator", platform: "iphonesimulator", archs: "x86_64", targets: ["x86_64-apple-ios"] },
  { name: "explicit universal simulator", platform: "iphonesimulator", archs: "arm64 x86_64", targets: ["aarch64-apple-ios-sim", "x86_64-apple-ios"] },
  { name: "explicit Cargo home with shadowed PATH", platform: "iphonesimulator", archs: "arm64", cargoHome: true, targets: ["aarch64-apple-ios-sim"] },
  { name: "unsupported simulator architecture", platform: "iphonesimulator", archs: "riscv64", targets: [], error: "Unsupported iOS simulator architecture: riscv64" },
];

for (const fixture of cases) {
  test(`Xcode Rust build resolves workspace toolchain and requested slices: ${fixture.name}`, () => {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), "chau7-rust-ios-"));
    const ios = path.join(root, "apps/chau7-ios");
    const rust = path.join(root, "crates");
    const scripts = path.join(ios, "Scripts");
    const fixtureHome = path.join(root, "fake-home");
    const cargoHome = fixture.cargoHome ? path.join(root, "custom cargo home") : path.join(fixtureHome, ".cargo");
    const bin = path.join(cargoHome, "bin");
    const shadowBin = path.join(root, "shadow-bin");
    const log = path.join(root, "commands.log");
    const targetLog = path.join(root, "targets.log");
    const lipoLog = path.join(root, "lipo.log");
    const slices = fixture.targets.length === 2 ? "arm64_x86_64" : fixture.archs ?? "arm64";
    const directory = fixture.xcode ? path.join(root, "Derived Data", "Release") :
      path.join(ios, "BuildArtifacts/rust/lib", fixture.platform, "Debug", "20.0", slices);
    const library = path.join(directory, "libchau7_terminal.a");
    for (const dir of [scripts, rust, bin, shadowBin]) fs.mkdirSync(dir, { recursive: true });
    const script = path.join(scripts, "build-rust-terminal-ios.sh");
    fs.copyFileSync(buildScript, script);
    fs.writeFileSync(path.join(rust, "rust-toolchain.toml"), '[toolchain]\nchannel = "1.96.0"\n');
    const writeTool = (name, source) => fs.writeFileSync(path.join(bin, name), source, { mode: 0o755 });
    // Print a delayed final entry to retain coverage for rustup's pipefail/SIGPIPE
    // regression. Only the requested targets are installed in this fixture.
    writeTool("rustup", `#!/bin/bash\nprintf 'rustup:%s\\n' "$PWD" >> "$TEST_COMMAND_LOG"\nprintf '%s\\n' "$TEST_INSTALLED_TARGETS"\nsleep 0.02\nprintf '%s\\n' fixture-unrelated-target\n`);
    writeTool("cargo", `#!/bin/bash\nprintf 'cargo:%s\\n' "$PWD" >> "$TEST_COMMAND_LOG"\n[[ " $* " == *" --locked "* && " $* " == *" --no-default-features "* && "$CARGO_NET_OFFLINE" == true ]] || exit 31\nmode=debug\nif [[ " $* " == *" --release "* ]]; then mode=release; fi\nwhile [[ "$1" != --target ]]; do shift; done\nprintf '%s\\n' "$2" >> "$TEST_TARGET_LOG"\nmkdir -p "$CARGO_TARGET_DIR/$2/$mode"\necho archive > "$CARGO_TARGET_DIR/$2/$mode/libchau7_terminal.a"\n`);
    writeTool("lipo", `#!/bin/bash\nif [[ "$2" == -verify_arch ]]; then [[ "$3" == arm64 ]] && exit 0 || exit 3; fi\nprintf '%s\\n' "$@" > "$TEST_LIPO_LOG"\nwhile [[ "$1" != -output ]]; do shift; done\necho archive > "$2"\nif [[ "$TEST_FAIL_LIPO" == 1 ]]; then exit 38; fi\n`);
    for (const name of ["cargo", "rustup"]) {
      fs.writeFileSync(path.join(shadowBin, name), "#!/bin/bash\necho unexpected PATH wrapper >&2\nexit 97\n", { mode: 0o755 });
    }
    const readLines = (file) => fs.existsSync(file) ? fs.readFileSync(file, "utf8").trim().split("\n") : [];
    try {
      const env = {
        ...process.env,
        HOME: fixtureHome,
        PATH: `${shadowBin}:/usr/bin:/bin:/usr/sbin:/sbin`,
        PLATFORM_NAME: fixture.platform,
        CONFIGURATION: fixture.xcode ? "Release" : "Debug",
        IPHONEOS_DEPLOYMENT_TARGET: "20.0",
        CARGO_NET_OFFLINE: "true",
        TEST_COMMAND_LOG: log,
        TEST_TARGET_LOG: targetLog,
        TEST_LIPO_LOG: lipoLog,
        TEST_INSTALLED_TARGETS: fixture.targets.join("\n"),
      };
      // An inherited Xcode ARCHS must not turn the standalone default case into
      // an accidental native-only build.
      delete env.CHAU7_IOS_ARCHIVES;
      delete env.SCRIPT_OUTPUT_FILE_0;
      if (fixture.xcode) env.SCRIPT_OUTPUT_FILE_0 = library;
      delete env.CARGO_HOME;
      if (fixture.cargoHome) env.CARGO_HOME = cargoHome;
      delete env.ARCHS;
      if (fixture.archs !== undefined) env.ARCHS = fixture.archs;
      const result = spawnSync("/bin/bash", [script], { cwd: root, encoding: "utf8", env, timeout: 10_000 });
      if (fixture.error) {
        assert.equal(result.status, 1, result.stderr);
        assert.ok(result.stderr.includes(fixture.error), result.stderr);
        assert.deepEqual(readLines(log), [], "unsupported architectures must fail before rustup or cargo");
        assert.equal(fs.existsSync(library), false);
      } else {
        assert.equal(result.status, 0, result.stderr);
        assert.ok(fs.existsSync(library));
        assert.equal(fs.readFileSync(library, "utf8"), "archive\n");
        const commands = readLines(log);
        assert.equal(commands.length, fixture.targets.length + 1);
        for (const command of commands) assert.equal(command.split(":").slice(1).join(":"), rust);
      }
      assert.deepEqual(readLines(targetLog), fixture.targets, "build only the requested Rust targets");
      if (fixture.platform === "iphonesimulator" && !fixture.error) {
        const args = readLines(lipoLog);
        const temporary = args.at(-1);
        assert.equal(path.dirname(temporary), directory);
        assert.notEqual(temporary, library);
        assert.equal(fs.existsSync(temporary), false);
        assert.deepEqual(args, [
          "-create",
          ...fixture.targets.map((target) => path.join(directory, "target", target, "debug/libchau7_terminal.a")),
          "-output", temporary,
        ], "lipo must receive exactly the selected slices, including a single native slice");
        if (fixture.archs === "arm64" && !fixture.cargoHome) {
          const cache = path.join(root, "Archive cache");
          const cachedEnv = { ...env, CHAU7_IOS_ARCHIVES: cache, SDK_NAME: "iphonesimulator26.5" };
          const cached = path.join(cache, "iphonesimulator26.5", "20.0", "aarch64-apple-ios-sim.a");
          fs.mkdirSync(path.dirname(cached), { recursive: true });
          fs.writeFileSync(cached, "thin archive");
          const run = changes => spawnSync("/bin/bash", [script], { env: { ...cachedEnv, ...changes }, timeout: 10000 });
          assert.equal(run({}).status, 0);
          assert.deepEqual(readLines(targetLog), fixture.targets, "exact hit must avoid cargo build");
          assert.equal(readLines(lipoLog)[1], cached);
          for (const change of [{ SDK_NAME: "iphonesimulator26.6" }, { IPHONEOS_DEPLOYMENT_TARGET: "19.0" },
            { CONFIGURATION: "Release" }, { RUSTFLAGS: "-C opt-level=1" }]) {
            assert.equal(run(change).status, 0);
          }
          fs.truncateSync(cached);
          assert.equal(run({}).status, 0);
          assert.equal(readLines(targetLog).length, 6, "different and empty archives must rebuild");
          fs.utimesSync(library, 100, 100);
          const unchanged = spawnSync("/bin/bash", [script], { env, timeout: 10_000 });
          assert.equal(unchanged.status, 0);
          assert.equal(fs.statSync(library).mtimeMs, 100_000, "unchanged archive avoids relinking");
          fs.unlinkSync(library);
          const restored = spawnSync("/bin/bash", [script], { env, timeout: 10_000 });
          assert.equal(restored.status, 0);
          assert.equal(fs.readFileSync(library, "utf8"), "archive\n");
          fs.writeFileSync(library, "previous");
          const failed = spawnSync("/bin/bash", [script], { env: { ...env, TEST_FAIL_LIPO: "1" }, timeout: 10_000 });
          assert.equal(failed.status, 38);
          assert.equal(fs.readFileSync(library, "utf8"), "previous");
          assert.equal(fs.existsSync(readLines(lipoLog).at(-1)), false);
        }
      } else {
        assert.deepEqual(readLines(lipoLog), [], "device and rejected builds must not run lipo");
      }
    } finally {
      fs.rmSync(root, { recursive: true, force: true });
    }
  });
}


test("the full simulator build links the same two slices as generic builds", async () => {
  const { gates } = await import("../registry.mjs");
  const gate = gates.find(candidate => candidate.id === "ios-app-tests");
  const result = await gate.run({ exec: async (cmd, args) => {
    assert.ok(args.includes("ONLY_ACTIVE_ARCH=NO"));
    return { status: "passed" };
  } });
  assert.equal(result.status, "passed");
});
