// Check the small wire and lifecycle boundaries before starting native builds.
// Keep process and SDK behavior in the Swift, Go and Rust tests.
import fs from "node:fs";

const files = {
  history: "apps/chau7-ios/Chau7RemoteApp/RemoteTerminalHistory.swift",
  replay: "apps/chau7-next/crates/chau7_next/src/remote/replay.rs",
  activity: "apps/chau7-ios/Chau7RemoteApp/RemoteLiveActivityManager.swift",
  diagnostics: "apps/chau7-ios/Chau7RemoteApp/DiagnosticsLog.swift",
  client: "apps/chau7-ios/Chau7RemoteApp/RemoteClient.swift",
  swiftEvents: "apps/chau7-ios/Chau7Core/Sources/Chau7Core/Telemetry/RemoteClientTelemetryEvent.swift",
  swiftFrame: "apps/chau7-ios/Chau7Core/Sources/Chau7Core/RemoteFrame.swift",
  rustEvents: "apps/chau7-next/crates/chau7_next_core/src/telemetry/remote_client_event.rs",
  rustFrame: "apps/chau7-next/crates/chau7_next_core/src/remote/frame.rs",
  host: "apps/chau7-next/crates/chau7_next/src/remote/host.rs",
  agent: "services/chau7-remote/internal/agent/agent.go",
  goFrame: "services/chau7-remote/internal/protocol/frame.go",
};

export function readTransit() {
  const root = new URL("../../../", import.meta.url);
  return Object.fromEntries(Object.entries(files).map(([name, path]) => {
    const source = fs.readFileSync(new URL(path, root), "utf8");
    return [name, source.replace(/^\s*\/\/.*$/gm, "")];
  }));
}

export function auditTransit(input) {
  const failures = [];
  const fail = (file, message) => failures.push(files[file] + " " + message);
  if (!/const WINDOW: usize = 200_000;/.test(input.replay) ||
      !/checked_sub\(cursor.offset\)/.test(input.replay) ||
      !/s.session == session && s.end.stream == cursor.stream/.test(input.replay)) {
    fail("replay", "bound replay and verify session, stream and offset");
  }
  if (!input.history.includes("static let flag: UInt8 = 0x04") ||
      !input.replay.includes("const POSITIONED: u8 = 0x04") ||
      !input.history.includes("AES.GCM.seal(") ||
      !input.history.includes(".completeFileProtection") ||
      !input.client.includes("historyFile(for: oldValue).clear()") ||
      !input.client.includes("hasLiveMacInventory && confirmedTerminalID == tabID")) {
    fail("history", "protect offline history, clear on peer change and require a confirmed terminal");
  }
  const eventCases = source => source.match(/enum RemoteClientTelemetryEventType[^{]*\{([\s\S]*?)\n\}/)?.[1] ?? "";
  const swift = Array.from(eventCases(input.swiftEvents).matchAll(/^\s*case (\w+)(?:\s*=\s*"(\w+)")?/gm), m => m[2] ?? m[1]);
  const rust = new Set(Array.from(eventCases(input.rustEvents).matchAll(/#\[serde\(rename = "(\w+)"\)\]/g), m => m[1]));
  if (!swift.length || !rust.size) fail("rustEvents", "cannot read telemetry cases");
  for (const event of swift) {
    if (!rust.has(event)) fail("rustEvents", "missing iOS event " + event);
  }

  for (const [file, name] of [["swiftFrame", "flagOutputTiming"], ["rustFrame", "FLAG_OUTPUT_TIMING"], ["goFrame", "FlagOutputTiming"]]) {
    if (!new RegExp("\\b" + name + "(?:\\s*:\\s*\\w+)?\\s*=\\s*0x02\\b").test(input[file])) {
      fail(file, "expected OUTPUT timing bit 0x02");
    }
  }
  if (!/supportsOutputTiming:\s*true/.test(input.client) ||
      !/payload\.supports_output_timing\.unwrap_or\(false\)/.test(input.host) ||
      !/RemoteFrame::output\([^;]+,\s*timing\)/.test(input.host)) {
    fail("host", "negotiate OUTPUT timing with the phone");
  }
  if ((input.activity.match(/\bActivity\.request\(/g) ?? []).length !== 1 ||
      !/guard UIApplication\.shared\.applicationState == \.active else \{[^}]*return\s*\}[^{}]*do\s*\{\s*let \w+ = try Activity\.request\(/.test(input.activity) ||
      !/\.resumeIfDeferred\(/.test(input.client)) {
    fail("activity", "defer Live Activity creation until active");
  }
  const startup = input.diagnostics.match(/private init\(\) \{[\s\S]*?\n    \}/)?.[0] ?? "";
  if (!/if UIApplication\.shared\.applicationState == \.active \{\s*markForegroundActive\(\)/.test(startup) ||
      /set\(true, forKey: AppSettings\.diagnosticsForegroundMarkerKey/.test(startup)) {
    fail("diagnostics", "arm the foreground marker only when active");
  }
  const reader = input.agent.match(/func \(a \*Agent\) readRelay\([\s\S]*?\n\}/)?.[0] ?? "";
  if (!/conn\.Ping\(/.test(reader) || !/defer ticker\.Stop\(\)/.test(reader) || !/context\.WithTimeout\(/.test(reader)) {
    fail("agent", "bound and stop the relay heartbeat");
  }
  if (/log\.Printf\("(?:session ready|session rekey|ipc connected):/.test(input.agent)) {
    fail("agent", "keep successful lifecycle events off stderr");
  }
  return failures;
}

if (import.meta.main) {
  const failures = auditTransit(readTransit());
  if (failures.length) {
    console.error(failures.join("\n"));
    process.exitCode = 1;
  }
}
