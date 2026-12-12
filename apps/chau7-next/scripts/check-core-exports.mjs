// Fast conservative check for unreferenced top-level exports in the internal
// core crate. Clippy handles private items. Shared names and macro-generated
// uses require review, so this is not a replacement for reachability analysis.
import { readFile, readdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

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
const declarations = [];
for (const [i, path] of files.entries()) {
  if (!path.startsWith(core)) continue;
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
  console.error(`crates/${path}:${line} unused core export ${name}`);
  process.exitCode = 1;
}
