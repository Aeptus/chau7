import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));

export function readInputs() {
  const sources = {};
  const images = [];
  const resources = {};
  for (const target of ["Chau7RemoteApp", "Chau7RemoteWidget", "Chau7RemoteAppTests"]) {
    const dir = path.join(root, target);
    let bytes = 0;
    for (const file of fs.readdirSync(dir, { recursive: true })) {
      const absolute = path.join(dir, file);
      if (file.endsWith(".swift")) sources[target + "/" + file] = fs.readFileSync(absolute, "utf8");
      if (file.endsWith(".imageset")) images.push(path.basename(file, ".imageset"));
      if (file.includes(".xcassets/") && fs.statSync(absolute).isFile()) bytes += fs.statSync(absolute).size;
    }
    resources[target] = bytes;
  }
  const project = fs.readFileSync(path.join(root, "Chau7RemoteApp/Chau7RemoteApp.xcodeproj/project.pbxproj"), "utf8");
  return { sources, images, resources, project };
}

// Restrict source-only reachability to explicit Swift references. Public
// package symbols, Objective-C callbacks and stored ABI fields need an index.
export function audit({ sources, images, resources, project }) {
  const failures = [];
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
    for (const [index, line] of code.split("\n").entries()) {
      const at = file + ":" + (index + 1);
      const declaration = line.match(/^\s*(?:(?:private|fileprivate) )?struct (\w+):\s*View\b/) ??
        line.match(/^\s*(?:private|fileprivate) (?:static )?func (\w+)\s*\(/) ??
        line.match(/^\s*(?:(?:private|fileprivate) )?var (\w+): Bool \{\s*self == \./);
      if (declaration) {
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
