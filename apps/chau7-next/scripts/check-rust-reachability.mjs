// Fast conservative check for unreferenced top-level exports in the internal
// core crate. Clippy handles private items. Shared names and macro-generated
// uses require review, so this is not a replacement for reachability analysis.
import { readFile, readdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { join, posix } from "node:path";

const root = fileURLToPath(new URL("../crates/", import.meta.url));
const core = "chau7_next_core/src/";
const files = (await readdir(root, { recursive: true }))
  .filter(path => path.endsWith(".rs"))
  .map(path => path.replaceAll("\\", "/"))
  .sort();
const sources = await Promise.all(files.map(async path => {
  const source = await readFile(join(root, path), "utf8");
  return source.replace(/^[ \t]*\/\/.*$/gm, "");
}));

// Preserve the explicitly documented transcript interface (MON-004).
const reserved = new Set([
  "monitoring/claude_code.rs:latest_messages",
  "notifications/tab_resolver.rs:register_cwd_resolver", // monitor registration hook
]);
// Retain the developer controls documented by LOG-008 and LOG-010.
const loggingControls = new Set([
  "set_enabled_categories", "enabled_categories", "set_structured_output",
]);
const declarations = [];
const checkedAdapters = new Set([
  "repository/mod", "history/recorder", "ai/events_out", "pane",
  "notifications/mod", "monitoring_status", "remote/mod", "data_explorer", "mcp/sources",
].map(name => `chau7_next/src/${name}.rs`));

for (const [i, path] of files.entries()) {
  if (!path.startsWith(core) && !path.startsWith("chau7_next/src/")) continue;
  if (path.startsWith("chau7_next/src/") &&
      (/\b(?:PerfTracker|SSH_PASSWORD_SERVICE|MAX_RECENT_CALLS|refresh_current_task)\b/.test(sources[i]) ||
       /VecDeque\s*<\s*ApiCallEvent\s*>/.test(sources[i]) ||
       /chau7_terminal::chau7_terminal_\w+/.test(sources[i]))) {
    console.error(path + " retired desktop helper or direct terminal C binding");
    process.exitCode = 1;
  }
  if (path.endsWith("/panes/preview.rs") && /\.(?:timer|detach)\s*\(/.test(sources[i])) {
    console.error(path + " apply preview selection with the loaded document");
    process.exitCode = 1;
  }
  if (path.startsWith("chau7_next/src/") && path !== "chau7_next/src/l10n.rs"
      && /\.format\s*\(\s*"%Y-%m-%d %H:%M"|formatters::date_time\s*\(/.test(sources[i])) {
    console.error(path + " use crate::l10n for local date and time labels");
    process.exitCode = 1;
  }
  // Reuse the source pass for named lifecycle fields. Independent flags
  // (visibility, focus, feature settings) are deliberately outside the rule.
  for (const match of sources[i].matchAll(/\bstruct\s+(\w+)[^;({]*\{([^{}]*)\}/g)) {
    const flags = match[2].match(/\b(?:(?:is|has)_)?(?:pending|persisted|loading|loaded|running|started|processing|processed|failed|cancelled|completed|finished|stopped|closed|closing|ready|error|success)\s*:\s*(?:bool|AtomicBool)\b/g) ?? [];
    if ((match[1] === "PreviewPane" && flags.length) || flags.length >= 3 || (match[1] === "BufferEntry" && flags.length >= 2)) {
      const line = sources[i].slice(0, match.index).split("\n").length;
      console.error('crates/' + path + ':' + line + ' model lifecycle flags with an enum in ' + match[1]);
      process.exitCode = 1;
    }
  }
  // Common names such as metadata defeat global reference counts. Keep
  // compiler dead-code diagnostics enabled in internal adapters.
  if (checkedAdapters.has(path)) {
    const suppression = /^[ \t]*#!?\s*\[\s*allow\s*\([^)]*\bdead_code\b[^)]*\)\s*\]/gm;
    for (const match of sources[i].matchAll(suppression)) {
      const line = sources[i].slice(0, match.index).split("\n").length;
      console.error(`crates/${path}:${line} unconditional dead_code suppression`);
      process.exitCode = 1;
    }
  }
  // These internal binary modules expose helpers to sibling modules only.
  // Count callers across all targets and tests, including cfg-gated uses.
  if (/^chau7_next\/src\/(?:workspace\/debug|logging\/mod|platform\/process)\.rs$/.test(path)) {
    const helpers = /^[ \t]*pub(?:\(crate\))? (?:async )?fn (\w+)\b/gm;
    for (const match of sources[i].matchAll(helpers)) {
      if (path.endsWith("/logging/mod.rs") && loggingControls.has(match[1])) continue;
      declarations.push({ path, name: match[1], index: match.index, i });
    }
  }
  if (!path.startsWith(core)) continue;
  for (const match of sources[i].matchAll(/\bselect\s+(?:distinct\s+)?(?:\w+\s*\.\s*)?\*\s*(?=,|from\b)/gi)) {
    const line = sources[i].slice(0, match.index).split("\n").length;
    console.error('crates/' + path + ':' + line + ' name SQL result columns explicitly');
    process.exitCode = 1;
  }
  const pattern = /^pub (?:(?:(?:async|const) )?fn|const|struct|enum|trait|type) (\w+)\b/gm;
  for (const match of sources[i].matchAll(pattern)) {
    const name = match[1];
    if (!reserved.has(path.slice(core.length) + ":" + name)) {
      declarations.push({ path, name, index: match.index, i });
    }
  }
}
if (!declarations.length) throw new Error("Missing core sources");
const counts = new Map(declarations.map(({ name }) => [name, 0]));
for (const source of sources) {
  for (const name of source.match(/[A-Za-z_]\w*/g) ?? []) {
    const count = counts.get(name);
    if (count !== undefined) counts.set(name, count + 1);
  }
}
for (const { path, name, index, i } of declarations) {
  if (counts.get(name) !== 1) continue;
  const line = sources[i].slice(0, index).split("\n").length;
  const kind = path.startsWith(core) ? "core export" : "desktop helper";
  console.error(`crates/${path}:${line} unused ${kind} ${name}`);
  process.exitCode = 1;
}

// Follow file modules from the core library and binaries across cfg branches.
// This covers both crates' top-level mod declarations and literal #[path]
// overrides. Inline modules with external children or generated includes
// need explicit support if introduced.
const app = "chau7_next/src/";
const modules = new Map();
const roots = new Set();
for (const [i, file] of files.entries()) {
  if (!file.startsWith(app) && !file.startsWith(core)) continue;
  modules.set(file, sources[i]);
  // Cargo discovers bin/name.rs and bin/name/main.rs, but other files
  // nested under bin/name must be reached through module declarations.
  const relative = file.slice(file.startsWith(app) ? app.length : core.length);
  if (/^(?:lib|main|bin\/[^/]+(?:\/main)?)\.rs$/.test(relative)) roots.add(file);
}
if (!roots.has(app + "main.rs")) throw new Error("Missing GPUI entry point");
if (!roots.has(core + "lib.rs")) throw new Error("Missing core entry point");
const reached = new Set(roots);
for (const file of reached) {
  const dir = posix.dirname(file);
  const base = roots.has(file) || posix.basename(file) === "mod.rs" ? dir : file.slice(0, -3);
  const pattern = /^(?:#\[path\s*=\s*"([^"]+)"\]\s*)?(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+);/gm;
  for (const [, override, name] of modules.get(file).matchAll(pattern)) {
    const children = override
      ? [posix.join(dir, override)]
      : [posix.join(base, name + ".rs"), posix.join(base, name, "mod.rs")];
    for (const child of children) {
      if (modules.has(child)) reached.add(child);
    }
  }
}
for (const file of modules.keys()) {
  if (reached.has(file)) continue;
  const kind = file.startsWith(core) ? "core" : "GPUI";
  console.error('crates/' + file + ':1 unreachable ' + kind + ' module');
  process.exitCode = 1;
}
