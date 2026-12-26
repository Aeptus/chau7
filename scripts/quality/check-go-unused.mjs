import fs from "node:fs";

// A lexical preflight, not a call graph. Count references across each executable
// module, including tests and conditional builds. Shared names can mask orphans.
const ignoredText = /\/\/[^\n]*|\/\*[\s\S]*?\*\/|`[^`]*`|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'/g;
const implicit = new Set(["_", "init", "main", "ServeHTTP", "String", "Error", "MarshalJSON", "UnmarshalJSON"]);

export function unusedDeclarations(files) {
  const counts = new Map();
  const candidates = [];
  for (const [file, source] of files) {
    const code = source.replace(ignoredText, (value) => value.replace(/[^\n]/g, " "));
    for (const [name] of code.matchAll(/\b[A-Za-z_]\w*\b/g)) {
      counts.set(name, (counts.get(name) ?? 0) + 1);
    }
    if (file.endsWith("_test.go") || /^\/\/ Code generated .* DO NOT EDIT\.$/m.test(source)) continue;

    // Check top-level gofmt declarations, including typed constant groups.
    let group = false;
    for (const [index, line] of code.split("\n").entries()) {
      if (/^const\s+\(/.test(line)) group = true;
      if (/^\)/.test(line)) group = false;
      const match = group
        ? /^\s+([A-Za-z_]\w*)\s+(?:[\w.]+\s+)?=/.exec(line)
        : /^(?:func\s+(?:\([^)]*\)\s+)?|type\s+|const\s+)([A-Za-z_]\w*)/.exec(line);
      if (match && !implicit.has(match[1])) candidates.push({ file, line: index + 1, name: match[1] });
    }
  }
  return candidates.filter(({ name }) => counts.get(name) === 1);
}

if (import.meta.main) {
  for (const root of ["services/chau7-proxy", "services/chau7-remote"]) {
    const files = fs.globSync(`${root}/**/*.go`, { exclude: ["**/vendor/**"] }).sort();
    if (!files.length) throw new Error(`No Go sources found in ${root}`);
    const sources = files.map((file) => [file, fs.readFileSync(file, "utf8")]);
    for (const { file, line, name } of unusedDeclarations(sources)) {
      console.error(`${file}:${line}: no Go references to ${name}`);
      process.exitCode = 1;
    }
  }
}
