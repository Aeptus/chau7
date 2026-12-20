# Finding the source of a Chau7 behavior

Use the product surface to choose an entry point. Follow the links into the
implementation before interpreting a migration row as current behavior.

| Question | Start here | Check against |
| --- | --- | --- |
| What did the macOS port preserve? | [Parity summary](rust-port/PARITY.md) | [Inventory rules](rust-port/inventory/README.md), [row format](rust-port/inventory/FORMAT.md) and [Swift source audit](rust-port/inventory/audit/current-swift-sources.tsv) |
| What does the app teach? | [Help topics](../apps/chau7-next/crates/chau7_next_core/src/help_topics/) | [Topic registry and tests](../apps/chau7-next/crates/chau7_next_core/src/help.rs) and [Help window](../apps/chau7-next/crates/chau7_next/src/views/help_window.rs) |
| What should a remote terminal do? | [Remote UX](../apps/chau7-ios/docs/REMOTE-UX.md) | [Wire contract](../services/chau7-remote/docs/PROTOCOL.md) and [shared payloads](../services/chau7-remote/docs/fixtures/) |
| Where do contributors find local rules? | [Repository instructions](../AGENTS.md) | [macOS scope](../apps/chau7-next/AGENTS.md) and [iOS scope](../apps/chau7-ios/AGENTS.md) |

Keep the original parity ID when tracing a behavior. The 1,175-row April
baseline grew by 134 rows across the migration, bringing the inventory to
1,309 rows across 42 modules at [this revision](https://github.com/Aeptus/chau7/tree/629b8beb6edf3614fa6a5539ebec3565a930abe5).
Of these, 1,240 are marked done, 31 are inapplicable and 38 were dropped.
A completed migration row supplies implementation evidence. Release and
manual acceptance claims remain scoped to their tested revision.

## Why the phone resizes a live terminal

[Decision #403](https://github.com/Aeptus/chau7/commit/41835c1dbd86c9fb95cff44d291ddb33d2865b45)
lets the program redraw at a readable size while the Mac keeps focus.
The [remote migration rows](rust-port/inventory/Remote.md) give the port
history. Trace the current behavior in this order.

1. [Remote UX](../apps/chau7-ios/docs/REMOTE-UX.md) explains the visible
   effect of keyboard, rotation and text size changes, including panning
   on older hosts. The [iOS client](../apps/chau7-ios/Chau7RemoteApp/RemoteClient.swift)
   checks the advertised `terminal_viewport` capability.
2. [Frame 0x29](../services/chau7-remote/docs/PROTOCOL.md) carries columns
   and rows for the selected tab. The [Swift wire tests](../apps/chau7-ios/Chau7Core/Tests/Chau7CoreTests/Remote/RemoteWirePayloadFixtureTests.swift)
   exercise the dimensions and bounds inline. The separate
   [client-state fixture](../services/chau7-remote/docs/fixtures/client_state.json)
   is also checked in [Go](../services/chau7-remote/internal/agent/fixtures_test.go).
3. Follow the [frame type](../services/chau7-remote/internal/protocol/frame.go)
   through the [agent](../services/chau7-remote/internal/agent/agent.go)
   and [forwarding tests](../services/chau7-remote/internal/agent/agent_test.go)
   to [the host and its tests](../apps/chau7-next/crates/chau7_next/src/remote/host.rs).
   Search for `viewport_routes_live_output_without_switching_the_mac_tab`.
   The adjacent tests cover expiry, session restoration, sharing and
   backgrounding. A renewed lease lasts 40 seconds.

**Multiple Macs remain disputed.** The UX scope lists multiple Macs.
[UX item 11](../apps/chau7-ios/docs/UX-UI-RECOMMENDATIONS.md) flags the
discrepancy. The client exposes one optional `pairingInfo` and the
[pairing store](../apps/chau7-ios/Chau7RemoteApp/RemotePairingStore.swift)
persists a single pairing payload. These sources establish one active
pairing. They do not establish a shipped Mac switcher. Treat broader
support as unconfirmed until the maintainers reconcile the scope.

## What AI detection means

[AI help](../apps/chau7-next/crates/chau7_next_core/src/help_topics/ai-integration.md)
introduces five tools. Follow [AIX-001 through AIX-003](rust-port/inventory/AI.md)
to [command detection and tests](../apps/chau7-next/crates/chau7_next_core/src/command_detection.rs),
[registry lookups](../apps/chau7-next/crates/chau7_next_core/src/ai/tool_registry.rs)
and [detection state](../apps/chau7-next/crates/chau7_next_core/src/ai/detection_state.rs).
For each `AI_TOOLS` entry the first two counts below come from
`command_names` and `output_patterns`. The last columns indicate whether
`resume_format` and `event_source_raw_value` are populated.

| Tool | Command names | Output patterns | Resume format | Event source |
| --- | ---: | ---: | --- | --- |
| Claude | 5 | 7 | Yes | Yes |
| Codex | 4 | 5 | Yes | Yes |
| Gemini | 3 | 5 | No | No |
| ChatGPT | 5 | 3 | No | No |
| Copilot | 3 | 3 | No | Yes |
| Aider | 2 | 3 | No | Yes |
| Cursor | 1 | 4 | No | Yes |
| Windsurf | 2 | 3 | No | Yes |
| Cline | 1 | 4 | No | Yes |
| Cody | 1 | 3 | No | No |
| Amazon Q | 1 | 3 | No | No |
| Devin | 1 | 2 | No | No |
| Continue | 1 | 1 | No | Yes |
| Goose | 1 | 3 | No | No |
| Mentat | 1 | 2 | No | No |
| Amp | 1 | 2 | No | No |
| OpenCode | 1 | 1 | Yes | No |

Output detection takes the first matching pattern in registry order.
Wrapper and package aliases such as `gh copilot` and `opencode-ai` are
handled separately. A match alone cannot establish that an executable
exists, a session can resume or hooks are configured.

## Interpreting older records

- The [cutover history](rust-port/DUAL-SHIP.md) dates the removal of the
  Swift desktop app. The earlier transition status in the parity summary
  and Swift-era [terminal control responsibilities](terminal-control-architecture.md)
  describe that architecture. Use the [macOS app guide](../apps/chau7-next/README.md)
  for current paths. Swift still participates in the iOS app.
- The [MAGI removal decision](magi-removal.md) governs compatibility.
  The [archived protocol](magi-rfc.md) explains historical artifacts only.

## Checking a documentation change

Run `python3 -B apps/chau7-next/scripts/parity.py --check` from the root.
If the [checker](../apps/chau7-next/scripts/parity.py) reports duplicate
IDs, malformed rows or summary drift, inspect the affected module before
regenerating anything. For an index-only edit, compare the inventory,
help topics, fixtures and agent instructions to the base revision. Their
contents should be identical. Follow changed links and check the registry
fields against the table above. A broken link can be corrected or the
index change reverted without changing any underlying resource.
