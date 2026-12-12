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
  return { sources, images, resources, project, settings };
}

// Restrict source-only reachability to explicit Swift references. Public
// package symbols, Objective-C callbacks and stored ABI fields need an index.
export function audit({ sources, images, resources, project, settings = [] }) {
  const failures = [];
  for (const plist of settings) {
    if (/\$\([A-Z0-9_]*(?:PRIVATE_KEY|SECRET|SIGNING_KEY|PASSWORD|ACCESS_TOKEN)\)/.test(plist)) {
      failures.push("private build setting in bundled plist");
    }
  }
  const mentions = new Map();
  const candidates = [];
  for (const [file, text] of Object.entries(sources)) {
    const code = text.replace(/"(?:\\.|[^"\\\n])*"|\/\*[\s\S]*?\*\/|\/\/[^\n]*/g,
      match => match.startsWith('"') ? match : match.replace(/[^\n]/g, " "));
    const local = new Map();
    for (const word of code.match(/[A-Za-z_]\w*/g) ?? []) {
      local.set(word, (local.get(word) ?? 0) + 1);
      mentions.set(word, (mentions.get(word) ?? 0) + 1);
    }
    if (file.startsWith("Chau7RemoteAppTests/")) continue;
    if (/\bcatch\s*\{\s*\}/.test(code)) failures.push(file + " unhandled catch");
    if (file.endsWith("View.swift")) {
      const flags = code.match(/\bvar (?:isLoading|isSubmitting|didSubmit|isSuccess|isFailed|isError|isSending|isPending)\b/g) ?? [];
      if (flags.length >= 3) failures.push(file + " model submission as an enum");
      if (/Task\s*\{\s*await \w+\.submit\(/.test(code)) failures.push(file + " lock before starting submission");
      if (/\b(?:tabs|entries|pendingApprovals)\.sorted\b/.test(code)) failures.push(file + " sort outside rendering");
    }
    if (file.endsWith("/RemoteClient.swift")) {
      const pairing = code.match(/var pairingInfo:[\s\S]*?\n    \}/)?.[0] ?? "";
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
      const declaration = line.match(/^\s*(?:(?:private|fileprivate) )?struct (\w+):\s*View\b/) ??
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
  for (const image of images) {
    const symbol = image[0].toLowerCase() + image.slice(1);
    if (!mentions.has(image) && !mentions.has(symbol)) failures.push("unused image " + image);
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
