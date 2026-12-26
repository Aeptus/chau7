import fs from "node:fs";

// A lexical preflight, not a call graph. Count references across each executable
// module, including tests and conditional builds. Shared names can mask orphans.
const ignoredText = /\/\/[^\n]*|\/\*[\s\S]*?\*\/|`[^`]*`|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'/g;
const implicitMethods = new Set(["ServeHTTP", "String", "Error", "MarshalJSON", "UnmarshalJSON", "Close"]);

export function unusedDeclarations(files) {
  const counts = new Map();
  const candidates = [];
  for (const [file, source] of files) {
    const code = source.replace(ignoredText, (value) => value.replace(/[^\n]/g, " "));
    const referencesOnly = file.endsWith("_test.go") || /^\/\/ Code generated .* DO NOT EDIT\.$/m.test(source);

    // Check top-level gofmt declarations, including typed constant groups.
    let group = false;
    let depth = 0;
    let functionName;
    for (const [index, line] of code.split("\n").entries()) {
      // Ignore references inside a free function's own body. Restrict this
      // shortcut to signatures with an opening brace on the declaration line.
      functionName ??= /^func\s+([A-Za-z_]\w*)\b.*\{/.exec(line)?.[1];
      for (const [token] of line.matchAll(/\b[A-Za-z_]\w*\b|[{}]/g)) {
        if (token === "{") depth++;
        else if (token === "}") depth--;
        else if (!depth || token !== functionName) counts.set(token, (counts.get(token) ?? 0) + 1);
        if (!depth && token === "}") functionName = undefined;
      }
      if (referencesOnly) continue;

      if (/^const\s+\(/.test(line)) group = true;
      if (/^\)/.test(line)) group = false;
      const match = group
        ? /^\s+([A-Za-z_]\w*)\s+(?:[\w.]+\s+)?=/.exec(line)
        : /^(?:func\s+(?:\([^)]*\)\s+)?|type\s+|const\s+)([A-Za-z_]\w*)/.exec(line);
      if (!match || match[1] === "_") continue;
      const name = match[1];
      if (/^func\s+\(/.test(line) && implicitMethods.has(name)) continue;
      if (/^func\s+(main|init)\b/.test(line)) continue;
      candidates.push({ file, line: index + 1, name });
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
