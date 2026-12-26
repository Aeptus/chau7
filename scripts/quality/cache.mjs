import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import {
  CACHE_SCHEMA_VERSION,
  QUALITY_CACHE_DIR,
  ensureDir,
  filterQualityPaths,
  readTextIfExists,
  repoRoot,
  runGit,
  sha256,
  stableJson,
  toolVersion,
} from "./helpers.mjs";

const RETENTION_MS = 7 * 24 * 60 * 60 * 1000;
const CACHE_DISABLE_ENVS = ["AEPTUS_QUALITY_DISABLE_CACHE", "AEPTUS_PREPUSH_DISABLE_CACHE"];
const RUNNER_INPUTS = [
  "scripts/quality/runner.mjs",
  "scripts/quality/registry.mjs",
  "scripts/quality/cache.mjs",
  "scripts/quality/helpers.mjs",
];
export const LOCKFILE_INPUTS = [
  "pnpm-lock.yaml",
  "services/chau7-issues/package-lock.json",
  "services/chau7-relay/package-lock.json",
  "crates/Cargo.lock",
  "services/chau7-proxy/go.sum",
  "services/chau7-remote/go.sum",
];

export function cacheDisabled() {
  return CACHE_DISABLE_ENVS.some((key) => process.env[key] && process.env[key] !== "0");
}

function cacheRoot(root = repoRoot()) {
  return path.join(root, QUALITY_CACHE_DIR);
}

export function cacheResultPath(key, root = repoRoot()) {
  return path.join(cacheRoot(root), "results", `${key}.json`);
}

export function outputLogPath(gateId, timestamp, root = repoRoot()) {
  return path.join(cacheRoot(root), "outputs", `${gateId}-${timestamp}.log`);
}

function attestationsRoot(root = repoRoot()) {
  return path.join(cacheRoot(root), "attestations");
}

export function initCache(root = repoRoot()) {
  ensureDir(path.join(cacheRoot(root), "results"));
  ensureDir(path.join(cacheRoot(root), "outputs"));
  ensureDir(attestationsRoot(root));
}

function fileFingerprint(root, relPath) {
  const absolute = path.join(root, relPath);
  if (!fs.existsSync(absolute)) {
    return { path: relPath, missing: true };
  }
  const stat = fs.statSync(absolute);
  if (stat.isDirectory()) {
    return { path: relPath, directory: true, entries: directoryFingerprint(root, relPath) };
  }
  return {
    path: relPath,
    executable: Boolean(stat.mode & 0o111),
    sha256: sha256(fs.readFileSync(absolute)),
  };
}

function directoryFingerprint(root, relDir) {
  let files = [];
  try {
    files = runGit(["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", relDir],
      { cwd: root, raw: true }).split("\0");
  } catch {
    files = walkFiles(path.join(root, relDir)).map((file) => path.relative(root, file).replaceAll(path.sep, "/"));
  }

  return filterQualityPaths(files).map((file) => fileFingerprint(root, file));
}

function walkFiles(dir) {
  if (!fs.existsSync(dir)) return [];
  const output = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const absolute = path.join(dir, entry.name);
    if (entry.isDirectory()) output.push(...walkFiles(absolute));
    else if (entry.isFile()) output.push(absolute);
  }
  return output;
}

function gateTools(gate, root) {
  const cwd = path.join(root, gate.toolRoot ?? ".");
  return (gate.cacheTools ?? []).map(([command, ...args]) => toolVersion(command, args, cwd));
}

export function buildCacheKey(gate, context, tools = gateTools(gate, context.root)) {
  const root = context.root;
  const inputs = new Set([...RUNNER_INPUTS, ...gate.inputs]);
  // Only gates operating on a subset (e.g. gofmt) depend on which files changed.
  const targets = gate.cacheTargets ? context.changedFiles.filter(gate.cacheTargets).sort() : [];
  return sha256(stableJson({
    schema: CACHE_SCHEMA_VERSION,
    gate: gate.id,
    mode: context.mode,
    full: context.full,
    host: [process.platform, process.arch, process.version],
    tools,
    targets,
    env: Object.fromEntries((gate.cacheEnv ?? []).map((key) => [key, process.env[key] ?? ""])),
    files: [...inputs].sort().map((input) => fileFingerprint(root, input)),
  }));
}

// Both writers use ISO timestamps. Missing, malformed and future records
// should cause a fresh run, as should an invalid configured lifetime.
function isFresh(writtenAt, maxAgeMs) {
  if (typeof writtenAt !== "string" || !Number.isFinite(maxAgeMs) || maxAgeMs <= 0) return false;
  const stamp = Date.parse(writtenAt);
  if (!Number.isFinite(stamp) || new Date(stamp).toISOString() !== writtenAt) return false;
  const age = Date.now() - stamp;
  return age >= 0 && age < maxAgeMs;
}

export function readCacheEntry(gate, context) {
  if (!gate.cacheable || cacheDisabled()) {
    return { hit: false, disabled: cacheDisabled() };
  }
  const tools = gateTools(gate, context.root);
  if (tools.includes("missing")) return { hit: false, disabled: true };
  const key = buildCacheKey(gate, context, tools);
  const file = cacheResultPath(key, context.root);
  if (!fs.existsSync(file)) {
    return { hit: false, key };
  }
  try {
    const entry = JSON.parse(fs.readFileSync(file, "utf8"));
    if (entry?.status !== "passed" || entry.schema !== CACHE_SCHEMA_VERSION ||
        entry.gate !== gate.id || entry.mode !== context.mode || entry.key !== key ||
        !isFresh(entry.writtenAt, RETENTION_MS)) return { hit: false, key };
    return { hit: true, key, entry };
  } catch {
    return { hit: false, key };
  }
}

export function writeCacheEntry(gate, context, result, key) {
  if (!gate.cacheable || cacheDisabled() || result.status !== "passed") return;
  initCache(context.root);
  const entry = {
    key,
    schema: CACHE_SCHEMA_VERSION,
    gate: gate.id,
    mode: context.mode,
    status: "passed",
    summary: result.summary ?? "",
    writtenAt: new Date().toISOString(),
  };
  fs.writeFileSync(cacheResultPath(key, context.root), `${JSON.stringify(entry, null, 2)}\n`);
}

export function cacheStatus(root = repoRoot()) {
  const base = cacheRoot(root);
  const results = path.join(base, "results");
  const outputs = path.join(base, "outputs");
  const attestations = path.join(base, "attestations");
  const count = (dir) => (fs.existsSync(dir) ? fs.readdirSync(dir).length : 0);
  return {
    root: base,
    disabled: cacheDisabled(),
    results: count(results),
    outputs: count(outputs),
    attestations: count(attestations),
  };
}

export function clearCache(root = repoRoot()) {
  fs.rmSync(cacheRoot(root), { recursive: true, force: true });
}

export function pruneOldLogs(root = repoRoot(), now = Date.now()) {
  const logsDir = path.join(root, "logs");
  const outputDir = path.join(cacheRoot(root), "outputs");
  const resultsDir = path.join(cacheRoot(root), "results");
  const cutoff = now - RETENTION_MS;
  for (const dir of [logsDir, outputDir, resultsDir]) {
    if (!fs.existsSync(dir)) continue;
    for (const entry of fs.readdirSync(dir)) {
      if (dir === resultsDir && !/^[a-f0-9]{64}\.json$/.test(entry)) continue;
      const absolute = path.join(dir, entry);
      const stat = fs.lstatSync(absolute, { throwIfNoEntry: false });
      if (stat?.isFile() && stat.mtimeMs <= cutoff) fs.rmSync(absolute, { force: true });
    }
  }
}

export function acceptedAttestation(gate, context) {
  if (!gate.attestableBy?.length) return null;
  const maxAgeMinutes = Number(process.env.AEPTUS_ORDER66_ATTESTATION_MAX_AGE_MINUTES ?? "30");
  const maxAgeMs = maxAgeMinutes * 60 * 1000;
  for (const name of gate.attestableBy) {
    const file = path.join(attestationsRoot(context.root), `${name}.json`);
    if (!fs.existsSync(file)) continue;
    try {
      const attestation = JSON.parse(readTextIfExists(file));
      if (attestation?.name !== name || !isFresh(attestation.writtenAt, maxAgeMs)) continue;
      if (attestation.head !== context.headSha) continue;
      if (attestation.repository !== context.repositoryFingerprint) continue;
      if (attestation.registry !== context.registryFingerprint) continue;
      if (attestation.runner !== context.runnerFingerprint) continue;
      if (attestation.lockfiles !== context.lockfileFingerprint) continue;
      if (!Array.isArray(attestation.gates) || !attestation.gates.includes(gate.id)) continue;
      return { name, file, reason: `accepted ${name} attestation` };
    } catch {
      // Ignore malformed attestations.
    }
  }
  return null;
}

export function writeAttestation(name, context, gateIds) {
  initCache(context.root);
  const payload = {
    name,
    head: context.headSha,
    repository: context.repositoryFingerprint,
    registry: context.registryFingerprint,
    runner: context.runnerFingerprint,
    lockfiles: context.lockfileFingerprint,
    gates: [...gateIds].sort(),
    writtenAt: new Date().toISOString(),
  };
  const file = path.join(attestationsRoot(context.root), `${name}.json`);
  fs.writeFileSync(file, `${JSON.stringify(payload, null, 2)}\n`);
  return file;
}

