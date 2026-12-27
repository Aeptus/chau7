import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));

export function readInputs() {
  const sources = {};
  const images = [];
  const resources = {};
  const settings = [];
  for (const target of ["Chau7RemoteApp", "Chau7RemoteWidget", "Chau7RemoteAppTests"]) {
    const dir = path.join(root, target);
    let bytes = 0;
    for (const file of fs.readdirSync(dir, { recursive: true })) {
      const absolute = path.join(dir, file);
      if (file === "Info.plist") settings.push(fs.readFileSync(absolute, "utf8"));
      if (file.endsWith(".swift")) sources[target + "/" + file] = fs.readFileSync(absolute, "utf8");
      if (file.endsWith(".imageset")) images.push(path.basename(file, ".imageset"));
      if (file.includes(".xcassets/") && fs.statSync(absolute).isFile()) bytes += fs.statSync(absolute).size;
    }
    resources[target] = bytes;
  }
  const project = fs.readFileSync(path.join(root, "Chau7RemoteApp/Chau7RemoteApp.xcodeproj/project.pbxproj"), "utf8");
  const core = {};
  const library = path.join(root, "Chau7Core/Sources/Chau7Core");
  for (const file of fs.readdirSync(library, { recursive: true })) {
    if (file.endsWith(".swift")) core[file] = fs.readFileSync(path.join(library, file), "utf8");
  }
  const rust = path.resolve(root, "../../crates/chau7_terminal/src");
  const rustInputs = fs.readFileSync(path.join(root, "Scripts/rust-terminal.xcfilelist"), "utf8").trim().split(/\r?\n/);
  const rustSources = fs.readdirSync(rust, { recursive: true }).filter(file => file.endsWith(".rs"));
  return { sources, images, resources, project, settings, core, rustInputs, rustSources };
}

// Only executable tokens count as references. Track interpolation depth so
// nested calls and quoted arguments survive without counting literal text.
function swiftReferences(text) {
  const tokens = /\/\*|\*\/|\/\/|\n|#*(?:"""|")#*|\\#*["\\(]|[()]|[A-Za-z_]\w*/g;
  const words = [];
  const strings = [];
  let blockDepth = 0;
  let lineComment = false;
  for (const [token] of text.matchAll(tokens)) {
    const string = strings.at(-1);
    if (lineComment) {
      if (token === "\n") lineComment = false;
    } else if (blockDepth) {
      if (token === "/*") blockDepth++;
      if (token === "*/") blockDepth--;
    } else if (string?.depth === 0) {
      if (token === string.end) strings.pop();
      else if (token === string.interpolation) string.depth++;
    } else if (token === "//") lineComment = true;
    else if (token === "/*") blockDepth++;
    else if (token.includes('"') && !token.startsWith("\\")) {
      const hashes = token.slice(0, token.indexOf('"'));
      strings.push({ end: token.slice(hashes.length) + hashes, interpolation: "\\" + hashes + "(", depth: 0 });
    } else if (string && token === "(") string.depth++;
    else if (string && token === ")") string.depth--;
    else if (/^[A-Za-z_]/.test(token)) words.push(token);
  }
  return words;
}

// Follow files through top-level Swift declarations starting at the two
// shipped targets. Keep ambiguous references and skip unrecognized syntax.
// A pair of files referenced only by one another is still unreachable.
function unreachableFiles(sources, core) {
  const declarations = /^(?:(?:public|package|open|internal|fileprivate|final|private|nonisolated|indirect|@MainActor)\s+)*(?:enum|typealias|class|protocol|actor|struct|func|let|var|extension)\s+(\w+)/gm;
  const references = new Map();
  const pending = new Map();
  const queue = [];
  function index(file, text, words) {
    const names = [...text.matchAll(declarations)].map(match => match[1]);
    if (!names.length || /@objc\b|@_cdecl\b/.test(text)) {
      queue.push(words);
      return;
    }
    pending.set(file, words);
    for (const name of names) {
      if (!references.has(name)) references.set(name, []);
      references.get(name).push(file);
    }
  }
  for (const [file, { code: text, words }] of Object.entries(sources)) {
    // Conservatively root non-UI files and framework entry points. A view
    // file must be reached from outside its own group of references.
    if (!/^(?:(?:private|fileprivate|internal) )?struct \w+:\s*(?:View|ButtonStyle|PrimitiveButtonStyle)\b/m.test(text) ||
        /@(?:main|UIApplicationMain)\b/.test(text)) queue.push(words);
    else index(file, text, words);
  }
  for (const [file, text] of Object.entries(core)) {
    // Public package API can be used outside the app and widget.
    const words = swiftReferences(text);
    if (words.includes("public") || words.includes("open")) queue.push(words);
    else index("Chau7Core/" + file, text, words);
  }
  while (queue.length) {
    for (const word of queue.pop()) {
      for (const file of references.get(word) ?? []) {
        if (pending.has(file)) {
          queue.push(pending.get(file));
          pending.delete(file);
        }
      }
    }
  }
  return Array.from(pending.keys(), file => file + " has no app or widget consumer");
}

// Restrict source-only reachability to explicit Swift references. Public
// package symbols, Objective-C callbacks and stored ABI fields need an index.
export function audit({ sources, images, resources, project, settings = [], core = {}, rustInputs, rustSources }) {
  const failures = [];
  if (rustInputs) {
    const required = [
      "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "chau7_md/Cargo.toml",
      "chau7_terminal/Cargo.toml", "chau7_terminal/build.rs",
      ...rustSources.map(file => "chau7_terminal/src/" + file),
    ];
    const declared = new Set(rustInputs);
    for (const file of required) {
      if (!declared.delete("$(PROJECT_DIR)/../../../crates/" + file)) failures.push("Missing Rust build input " + file);
    }
    for (const file of declared) failures.push("Unexpected Rust build input " + file);
    const phase = project.match(/\/\* Build Rust Terminal \*\/ = \{[^}]*\}/)?.[0] ?? "";
    if (/alwaysOutOfDate = 1/.test(phase) || !phase.includes("/Scripts/rust-terminal.xcfilelist") ||
        !phase.includes("$(CHAU7_RUST_LIB_DIR)/libchau7_terminal.a")) failures.push("Declare incremental Rust inputs and output");
  }
  const production = {};
  const assetReferences = new Set();
  for (const plist of settings) {
    if (/\$\([A-Z0-9_]*(?:PRIVATE_KEY|SECRET|SIGNING_KEY|PASSWORD|ACCESS_TOKEN)\)/.test(plist)) {
      failures.push("private build setting in bundled plist");
    }
  }
  const mentions = new Map();
  const candidates = [];
  for (const [file, text] of Object.entries(sources)) {
    if (file.startsWith("Chau7RemoteAppTests/")) {
      // A new suite inserted after @MainActor can accidentally inherit it.
      const suite = /^(?:final )?class RemoteTransportTests\s*:/m;
      if (suite.test(text) && !/^@MainActor\s+(?:final )?class RemoteTransportTests\s*:/m.test(text)) {
        failures.push(file + " keep RemoteTransportTests on the main actor");
      }
      continue;
    }
    const code = text.replace(/"(?:\\.|[^"\\\n])*"|\/\*[\s\S]*?\*\/|\/\/[^\n]*/g,
      match => match.startsWith('"') ? match : match.replace(/[^\n]/g, " "));
    const words = swiftReferences(text);
    production[file] = { code, words };
    // A type can share the asset name. Only string keys and generated
    // member references provide evidence that the asset is consumed.
    for (const match of code.matchAll(/"([^"\n]+)"|\.(\w+)/g)) {
      assetReferences.add(match[1] ?? match[2]);
    }
    const local = new Map();
    for (const word of words) {
      local.set(word, (local.get(word) ?? 0) + 1);
      mentions.set(word, (mentions.get(word) ?? 0) + 1);
    }
    if (/\bcatch\s*\{\s*\}/.test(code)) failures.push(file + " unhandled catch");
    if (file.endsWith("View.swift")) {
      const flags = code.match(/\bvar (?:isLoading|isSubmitting|didSubmit|isSuccess|isFailed|isError|isSending|isPending)\b/g) ?? [];
      if (flags.length >= 3) failures.push(file + " model submission as an enum");
      if (/Task\s*\{\s*await \w+\.submit\(/.test(code)) failures.push(file + " lock before starting submission");
      if (/\b(?:tabs|entries|pendingApprovals)\.sorted\b/.test(code)) failures.push(file + " sort outside rendering");
    }
    if (file.endsWith("/RemoteTerminalComposer.swift") && /\.(?:sendInput|sendKeyInput|sendEncrypted)\s*\(/.test(code)) {
      failures.push(file + " keep native editing local");
    }
    if (/\/Terminal(?:View|InputPanel)\.swift$/.test(file)) {
      if (/\bPasteButton\s*\(/.test(code)) failures.push(file + " use native paste in the editor");
      if (/\bRemoteTerminalComposer\([\s\S]*?\n\s*\)\s*\.disabled\([^)]*isPending/.test(code)) {
        failures.push(file + " keep the draft editable during delivery");
      }
    }
    if (file.endsWith("/TerminalInputPanel.swift") && code.includes(".onLongPressGesture")) {
      const hold = code.match(/\.onLongPressGesture\b[\s\S]*?onPressingChanged:[\s\S]*?hold\.begin\(intent\)/)?.[0];
      if (!hold?.includes("hold.finish(for: intent)") || !hold.includes("onFire(held)") ||
          !/func submitInput\([^{]+\{\s*guard intent == inputIntent\b/.test(code)) {
        failures.push(file + " pin terminal input to the original hold target");
      }
    }
    if (file.endsWith("/RemoteClient.swift")) {
      const pairing = code.match(/var pairingInfo:[\s\S]*?\n    \}/)?.[0] ?? "";
      if (/telemetrySendAttempts\s*:\s*\[String:\s*Int\]/.test(code) ||
          !pairing.includes("telemetryBuffer.removeAll()")) failures.push(file + " bound telemetry retries and reset them on pairing change");
      if (!/approvalHistory\.removeAll\(/.test(pairing)) failures.push(file + " clear approval history on pairing change");
      if (!/approvalConfirmationTasks\.values[^\n]*\.cancel\(\)/.test(code) ||
          !/approvalConfirmationTasks\.removeAll\(/.test(code)) failures.push(file + " dispose confirmation tasks");
      const fetch = code.slice(code.indexOf("private func fetchPendingState"), code.indexOf("private func isCurrentPendingStateFetch"));
      if (!/await URLSession[^\n]*\s+guard isCurrentPendingStateFetch/.test(fetch)) failures.push(file + " reject stale pending snapshots");
    }
    if (file.endsWith("/RemoteIssueService.swift") &&
        (!/maxBodyLength = 65_535\b/.test(code) || !/try validateSize\(report\)/.test(code))) {
      failures.push(file + " enforce worker body limit");
    }
    if (file.endsWith("/DiagnosticsLog.swift")) {
      if ((code.match(/ISO8601DateFormatter\(\)/g) ?? []).length > 1) failures.push(file + " share export formatter");
      if (!/func clear\(\)[^}]+saveQueue\.(?:async|sync)/.test(code)) failures.push(file + " serialize diagnostics deletion");
    }
    const lines = code.split("\n");
    for (const [index, line] of lines.entries()) {
      const at = file + ":" + (index + 1);
      if (file.endsWith("View.swift") && /try\? await Task\.sleep/.test(line) &&
          !lines[index + 1]?.includes("Task.isCancelled")) failures.push(at + " guard cancellation after sleep");
      const declaration = line.match(/^\s*(?:(?:private|fileprivate) )?struct (\w+):\s*(?:View|ButtonStyle|PrimitiveButtonStyle)\b/) ??
        line.match(/^\s*(?:private|fileprivate) (?:static )?func (\w+)\s*\(/) ??
        line.match(/^\s*(?:(?:private|fileprivate) )?var (\w+): Bool \{\s*self == \./);
      if (declaration && !/@(?:objc|IBAction|main)\b/.test(lines[index - 1] ?? "")) {
        const references = /\b(?:fileprivate|private)\b/.test(line) ? local : mentions;
        candidates.push({ at, name: declaration[1], references });
      }
      if (/\b(?:as!|try!)\s|JSONSerialization\.jsonObject/.test(line)) failures.push(at + " use typed decoding");
      if (/\bProcessInfo\.processInfo\.environment\b/.test(line)) failures.push(at + " keep environment in launch configuration");
      if (file.endsWith("View.swift") && /\b(?:URLSession|URLRequest|https?:\/\/)/.test(line)) {
        failures.push(at + " put network access in a service");
      }
      if (/^\s*import (?:XCTest|Testing)\b/.test(line)) failures.push(at + " test module in production");
      if (/(?:paste .*pairing|paste or scan)/i.test(line)) failures.push(at + " pairing is QR only");
    }
  }
  for (const { at, name, references } of candidates) {
    if (references.get(name) === 1) failures.push(at + " unreferenced " + name);
  }
  failures.push(...unreachableFiles(production, core));
  for (const image of images) {
    const symbol = image[0].toLowerCase() + image.slice(1);
    if (!assetReferences.has(image) && !assetReferences.has(symbol)) failures.push("unused image " + image);
  }
  if (/\/SDKs\/iPhoneOS[\d.]+\.sdk\//.test(project)) failures.push("use SDKROOT for system frameworks");
  for (const [target, kib] of [["Chau7RemoteApp", 2400], ["Chau7RemoteWidget", 20]]) {
    if (resources[target] > kib * 1024) failures.push(target + " asset catalog exceeds " + kib + " KiB");
  }
  return failures;
}

if (import.meta.main) {
  const failures = audit(readInputs());
  if (failures.length) {
    console.error(failures.join("\n"));
    process.exitCode = 1;
  }
}
