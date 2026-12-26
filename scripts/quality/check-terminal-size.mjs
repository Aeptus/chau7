import { statSync } from "node:fs";

// Stripped Linux x86_64 cdylib at 6b59558 with Rust 1.99.0 and no default
// features. Keep the 20% saving separate from static archive and app sizes.
const baseline = 3_149_344;
const maxBytes = Math.floor(baseline * 0.8);
const file = process.argv[2];
const artifact = statSync(file);
if (!artifact.isFile() || !artifact.size || artifact.size > maxBytes) {
  throw new Error(`${file} has ${artifact.size} bytes, expected 1 to ${maxBytes}`);
}
process.stdout.write(`${file} uses ${artifact.size} of ${maxBytes} bytes\n`);
