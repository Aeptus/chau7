#!/usr/bin/env node
// CI runs on macos-26 (arm64). The cache holds archives only, never executables.
// On a mise bump compare GitHub's release asset digest with the downloaded file.
import { execFile, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const execute = promisify(execFile);
const tools = fs.readFileSync(new URL("../../mise.toml", import.meta.url), "utf8");

export function pinned(key) {
  const versions = [...tools.matchAll(/^"?([^"\s=]+)"?\s*=\s*"(\d+\.\d+\.\d+)"$/gm)]
    .filter(match => match[1] === key);
  if (versions.length !== 1) throw new Error("Missing or ambiguous mise pin for " + key);
  return versions[0][2];
}

function release(key, name, filename, sha256, member = name) {
  const version = pinned(key);
  const repo = name === "cargo-deny" ? "EmbarkStudios/cargo-deny" : key.slice("aqua:".length);
  const tag = ["golangci-lint", "gitleaks", "shellcheck"].includes(name) ? "v" + version : version;
  const url = "https://github.com/" + repo + "/releases/download/" + tag + "/" + filename.replace("@", version);
  return { key, name, version, url, sha256, member: member.replace("@", version) };
}

export const archives = [
  release("aqua:golangci/golangci-lint", "golangci-lint", "golangci-lint-@-darwin-arm64.tar.gz",
    "5ef5f36a7147e91dc58ef9ef4d11bb7bad5ead0c76eb6c01327a73c641d1dcc3", "golangci-lint-@-darwin-arm64/golangci-lint"),
  release("cargo:cargo-deny", "cargo-deny", "cargo-deny-@-aarch64-apple-darwin.tar.gz",
    "fe67d82a10d8597a3549364cb733a3f9cc1bfff9031b7ae46384a9f2a72090c3", "cargo-deny-@-aarch64-apple-darwin/cargo-deny"),
  release("aqua:nicklockwood/SwiftFormat", "swiftformat", "swiftformat.zip",
    "385ef1a263ba28685157b98c5536b9c9105e124518f28b7ef8a2bee4b167eaeb"),
  release("aqua:realm/SwiftLint", "swiftlint", "portable_swiftlint.zip",
    "c1e429b0599cf1b516f369a2d9ec04eaf0e436f3c12b637df8851fa52ff694d0"),
  release("aqua:gitleaks/gitleaks", "gitleaks", "gitleaks_@_darwin_arm64.tar.gz",
    "b40ab0ae55c505963e365f271a8d3846efbc170aa17f2607f13df610a9aeb6a5"),
  release("aqua:koalaman/shellcheck", "shellcheck", "shellcheck-v@.darwin.aarch64.tar.gz",
    "339b930feb1ea764467013cc1f72d09cd6b869ebf1013296ba9055ab2ffbd26f", "shellcheck-v@/shellcheck"),
  release("aqua:astral-sh/ruff", "ruff", "ruff-aarch64-apple-darwin.tar.gz",
    "59afe64c227e5f9a39d85c4d6be6e2d8e9a85c55f0887baad9c9e2f775a1c119", "ruff-aarch64-apple-darwin/ruff"),
];

async function download(url) {
  const { stdout } = await execute("/usr/bin/curl", [
    "--disable", "--fail", "--location", "--silent", "--show-error", "--retry", "3",
    "--proto", "=https", "--proto-redir", "=https", "--max-time", "120", url,
  ], { encoding: "buffer", maxBuffer: 64 * 1024 * 1024 });
  return stdout;
}

export async function verifiedArchive(cache, { name, url, sha256 }, fetch = download) {
  const file = path.join(cache, sha256);
  const entry = fs.lstatSync(file, { throwIfNoEntry: false });
  if (entry && !entry.isFile()) throw new Error(name + " cache entry must be a regular file");
  const bytes = entry ? fs.readFileSync(file) : await fetch(url);
  if (createHash("sha256").update(bytes).digest("hex") !== sha256) throw new Error(name + " archive digest mismatch");
  if (!entry) fs.writeFileSync(file, bytes, { flag: "wx" });
  return bytes;
}

export function checkVersion(name, version, output) {
  if (!output.split(/\s+/).includes(version)) throw new Error(name + " expected version " + version + ", found " + output);
  // golangci-lint compares Go language versions (major.minor), excluding patch level.
  if (name === "golangci-lint") {
    const compiler = output.match(/\bbuilt with go(\d+\.\d+)(?:\.\d+)?(?:\s|$)/)?.[1];
    if (compiler !== pinned("go").split(".").slice(0, 2).join(".")) {
      throw new Error("golangci-lint compiler incompatible with Go " + pinned("go"));
    }
  }
}

export async function installTool(cache, bin, tool) {
  const input = await verifiedArchive(cache, tool);
  // Extract a single member from a private copy of the exact bytes verified.
  // Never run an executable or reopen an archive from a restored cache.
  const archive = path.join(bin, "..", tool.sha256);
  const file = path.join(bin, tool.name);
  fs.writeFileSync(archive, input, { flag: "wx" });
  const fd = fs.openSync(file, "wx", 0o755);
  try {
    const [cmd, flag] = tool.url.endsWith(".zip") ? ["/usr/bin/unzip", "-p"] : ["/usr/bin/tar", "-xOzf"];
    execFileSync(cmd, [flag, archive, tool.member], { stdio: ["ignore", fd, "pipe"], timeout: 30000 });
  } finally {
    fs.closeSync(fd);
    fs.unlinkSync(archive);
  }
  const arg = ["swiftlint", "gitleaks", "golangci-lint"].includes(tool.name) ? "version" : "--version";
  const { stdout } = await execute(file, [arg]);
  checkVersion(tool.name, tool.version, stdout);
  process.stdout.write(tool.name + " " + tool.version + "\n");
}

async function installAudit(cache, stage, bin) {
  // Refresh audit-tools.lock on the target Python and runner with pip install
  // --ignore-installed --dry-run --only-binary=:all: --report report.json pip-audit==<pin>
  // Pin each install[].metadata name and version plus download_info.archive_info.hashes.sha256.
  const lock = path.join(import.meta.dirname, "audit-tools.lock");
  const wheels = path.join(cache, "wheels");
  const env = path.join(stage, "audit");
  const flags = ["--only-binary=:all:", "--require-hashes", "-r", lock];
  const pip = ["-m", "pip", "--isolated", "--disable-pip-version-check"];
  const { stdout } = await execute("python3", ["--version"]);
  checkVersion("python3", pinned("python"), stdout);
  await execute("python3", ["-m", "venv", "--without-pip", env]);
  if (!fs.existsSync(wheels)) {
    await execute("python3", [...pip, "download", "--dest", wheels, ...flags]);
  }
  await execute("python3", [...pip, "--python", env, "install", "--no-index", "--find-links", wheels, ...flags]);
  const audit = path.join(env, "bin", "pip-audit");
  checkVersion("pip-audit", pinned("pipx:pip-audit"), (await execute(audit, ["--version"])).stdout);
  fs.symlinkSync(audit, path.join(bin, "pip-audit"));
}

async function install() {
  if (process.platform !== "darwin" || process.arch !== "arm64") throw new Error("Expected macOS arm64");
  const { RUNNER_TEMP, GITHUB_PATH, CHAU7_FULL_SUITE } = process.env;
  const cache = path.join(RUNNER_TEMP, "chau7-tool-archives");
  const stage = fs.mkdtempSync(path.join(RUNNER_TEMP, "chau7-tools-"));
  const bin = path.join(stage, "bin");
  fs.mkdirSync(cache, { recursive: true });
  fs.mkdirSync(bin);
  const go = await execute("go", ["env", "GOVERSION"]);
  checkVersion("go", pinned("go"), go.stdout.trim().replace(/^go/, ""));
  const jobs = archives.map(tool => installTool(cache, bin, tool));
  if (CHAU7_FULL_SUITE !== "false") jobs.push(installAudit(cache, stage, bin));
  await Promise.all(jobs);
  fs.appendFileSync(GITHUB_PATH, bin + "\n");
}

if (path.resolve(process.argv[1] ?? "") === fileURLToPath(import.meta.url)) {
  if (process.argv.length === 4 && process.argv[2] === "--version") process.stdout.write(pinned(process.argv[3]) + "\n");
  else if (process.argv.length === 2) await install();
  else throw new Error("Expected no arguments or --version <mise key>");
}
