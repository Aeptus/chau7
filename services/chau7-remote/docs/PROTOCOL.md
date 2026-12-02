# Chau7 Remote Protocol

This document defines the remote-control transport shared by:

- the macOS app
- the `chau7-remote` Go agent
- the Cloudflare relay
- the iOS companion app

## Overview

Remote view and input for Chau7 terminal sessions from an iPhone. Works over the
internet without accounts using a relay that only forwards encrypted frames.

## Architecture

```text
iOS App <-> Relay (CF Worker + Durable Object) <-> chau7-remote (Go) <-> Chau7 (Swift) <-> PTY
```

- macOS owns PTY and UI state.
- `chau7-remote` handles relay connection and E2E crypto.
- the relay only forwards encrypted frames.

## Pairing

Mac generates:

- `device_id` (UUID)
- `mac_pub` (X25519 public key)
- `pairing_code` (6 digits, TTL 10 minutes)
- `pairing_key` (32 random bytes, same lifetime as the code)

Pairing payload:

- `relay_url`
- `device_id`
- `mac_pub` (base64)
- `pairing_code`
- `pairing_key` (base64) — shown in the QR only; never sent over the relay
- `expires_at` (ISO8601)
- `relay_secret` — derived iOS-only credential for this Mac device namespace
- `relay_key_id` — public server key ID; both fields are required for v3 admission
- `relay_pair_id`, `relay_pair_secret` — a relay credential that works only
  until `expires_at`; present when the relay supports per-phone credentials

Legacy pairing payloads remain decodable for migration but cannot connect.
Settings displays/copies public device details without the credential; pair by
scanning the secure QR. The server root and Mac credential never enter the QR.

Flow:

1. Mac connects to relay and waits for pair requests.
2. iOS scans the pairing QR and connects to relay.
3. iOS sends `PAIR_REQUEST` to the Mac through the relay, carrying a
   `pairing_proof` instead of the code.
4. Mac validates `pairing_proof` and replies `PAIR_ACCEPT` carrying `mac_pub`.
5. Both sides derive session keys via X25519 and exchange an encrypted
   `SESSION_READY`.
6. Only when the Mac accepts that encrypted `SESSION_READY` — which only the
   holder of the matching iOS private key can produce — does it persist the
   iOS identity as trusted.

`PAIR_REQUEST` is cleartext and the relay forwards it verbatim. The proof is

```
pairing_proof = base64(HMAC-SHA256(pairing_key,
    "chau7-pair-v2" 0x00 device_id 0x00 ios_pub 0x00 pairing_code))
```

with `ios_pub` exactly as sent (base64 text). It reveals nothing reusable and
covers the iOS public key, so whoever forwards the request cannot pair a key of
its own. A request that carries only `pairing_code` comes from an app older
than the proof and is rejected with `update_required`; a phone the Mac already
trusts needs neither.

Even with a valid proof, the
`ios_pub` it carries must not be trusted on arrival. The
Mac therefore treats a claimed identity as *provisional* until the handshake
proves possession. Trust is anchored in the Mac's own private key, which never
leaves the Mac: a relay that observes the pairing code still cannot derive the
shared secret, so it cannot complete a handshake and is never persisted.

Pairing is long-lived. The pairing code is a bootstrap credential used once;
after the first confirmed handshake the iOS public key is stored permanently and
authorises later reconnects on its own, so the code is never re-entered.

## Session Establishment

Both sides connect to relay:

`wss://relay.chau7.sh/connect/{device_id}?role=mac|ios`

### Relay authentication

Every authenticated relay request requires a provisioned role credential and carries a scoped,
single-use HMAC-SHA256 token in the `Authorization: Bearer` header (never the
query string):

```
wire:    v3.{key_id}.{ts}.{nonce}.{scope}.{base64url_sig}
signed:  v3:{key_id}:{device_id}:{role}:{scope}:{ts}:{nonce}
```

- `role` is `mac` or `ios`; `scope` is `connect`, `push`, `pending`, or
  `issues` (the latter is used only by the dedicated issue intake Worker).
- `ts` is unix seconds; tokens are valid for 120s (+30s future skew).
- `nonce` is 16 random bytes (base64url) and is single-use — the relay rejects
  reuse, defeating replay/connection-takeover.
- The signature uses HMAC-SHA256 with the UTF-8 device/role-derived credential.
- [Credential provisioning and rotation](CREDENTIALS.md) keeps server roots off clients, limits old-key overlap to 24 hours, and rejects revoked device namespaces.
- v2/global-secret admission is rejected; iOS never opens an unauthenticated connection as a legacy fallback.

#### Per-phone credentials (v4)

The iOS role credential above is shared by every phone paired with a Mac, so
it cannot be taken away from one phone. A phone therefore also gets a
credential of its own:

```
phone_secret = base64url(HMAC-SHA256(key = mac role credential (32 raw bytes),
                                     "chau7-v4:phone:" + phone_id))
wire:    v4.{key_id}.{phone_id}.{ts}.{nonce}.{scope}.{base64url_sig}
signed:  v4:{key_id}:{device_id}:ios:{phone_id}:{scope}:{ts}:{nonce}
```

- `phone_id` is `d` + base64url of the first 16 bytes of SHA-256 of the
  phone's public key. Only the Mac and the relay can derive `phone_secret`;
  one phone cannot derive another's.
- A pairing window has its own label, `p` + the unix second the pairing code
  expires, with a secret derived the same way. It is carried in the QR
  (`relay_pair_id`, `relay_pair_secret`) and the relay refuses it after that
  second, and for any window longer than 20 minutes.
- The Mac sends the relay the full list of phones it trusts:
  `PUT /phones/:deviceId` (role=mac, scope=`phones`), body
  `{ "phones": ["d...", ...] }`. A relay without this route answers 404 and the
  helper then leaves the pairing-window credential out of the QR.
- For `role=ios` the relay admits: a `phone_id` on the list; an open pairing
  window; and the shared v3 credential **until a phone has been removed from
  the list**. From the first removal on, the shared credential is refused for
  that Mac for good, because the removed phone still holds it. Connected
  sockets that are no longer admitted are closed (1008).
- After `SESSION_READY` the helper sends the phone `RELAY_CREDENTIAL`
  (encrypted). The phone stores it in the Keychain and signs with it from then
  on. A phone that only ever had the shared credential (an older app) must be
  updated and scan a fresh QR once a removal has happened.

Each side then sends `HELLO` (cleartext). They compute:

- `shared_secret = X25519(own_priv, peer_pub)`
- `session_key = HKDF(shared_secret, salt=nonce_mac || nonce_ios)`
- `nonce_prefix = HKDF(shared_secret, info="nonce")` (4 bytes)

After `HELLO`, all frames are encrypted.

## Encryption

- Algorithm: ChaCha20-Poly1305
- Nonce: `nonce_prefix (4 bytes) + seq (8 bytes LE)`
- AAD: header bytes (`version/type/flags/tab_id/seq/payload_len`)

## Frame Format

All frames, cleartext or encrypted, use the same binary header.

Header (little-endian):

- `version` (`u8`)
- `type` (`u8`)
- `flags` (`u8`)
- `reserved` (`u8`)
- `tab_id` (`u32`) where `0` means active tab
- `seq` (`u64`) per-sender incrementing counter
- `payload_len` (`u32`)
- `payload` (`bytes`)

Flags:

- bit 0: encrypted payload
- bit 1: reserved

## Message Types

Type codes (`u8`). The Swift enum `RemoteFrameType`
(`apps/chau7-ios/Chau7Core/Sources/Chau7Core/RemoteFrame.swift`) and the Go table in
`internal/protocol/frame.go` must both match this list:

- `0x01 HELLO` (cleartext, JSON)
- `0x02 PAIR_REQUEST` (cleartext, JSON)
- `0x03 PAIR_ACCEPT` (cleartext, JSON)
- `0x04 PAIR_REJECT` (cleartext, JSON)
- `0x05 SESSION_READY` (encrypted, JSON)
- `0x10 TAB_LIST` (encrypted, JSON)
- `0x11 TAB_SWITCH` (encrypted, JSON)
- `0x12 ACTIVITY_STATE` (encrypted, JSON)
- `0x13 ACTIVITY_CLEARED` (encrypted, JSON)
- `0x14 CACHED_TAB_LIST` (encrypted, JSON — same payload as TAB_LIST, replayed by the agent from cache on connect)
- `0x15 INTERACTIVE_PROMPT_LIST` (encrypted, JSON)
- `0x20 OUTPUT` (encrypted, bytes)
- `0x21 INPUT` (encrypted, bytes)
- `0x22 SNAPSHOT` (encrypted, bytes)
- `0x23 TERMINAL_GRID_SNAPSHOT` (encrypted, bytes)
- `0x24 KEY_INPUT` (encrypted, JSON — semantic key presses, iOS→Mac; forwarded opaquely by the agent)
- `0x25 CHECKPOINT_REQUEST` (encrypted, empty payload — asks macOS for a fresh active-tab snapshot)
- `0x26 INTERACTIVE_PROMPT_RESPONSE` (encrypted, JSON — validated prompt/pane action)
- `0x27 PANE_INPUT` (encrypted, JSON — direct text or semantic keys for an explicit pane)
- `0x28 TERMINAL_SIZE` (encrypted, Mac to phone, JSON) — actual PTY dimensions `{cols, rows}` and optional `alternate_screen_active`, on change and on snapshot/reconnect.
- `0x29 TERMINAL_VIEWPORT` (encrypted, phone to Mac, JSON) — a visible foreground terminal's requested `{cols, rows}`, scoped to a nonzero tab in the frame header. The `terminal_viewport` capability advertises support. Bounds are 20–240 columns and 4–160 rows. Renewals update a 40-second lease without reapplying unchanged dimensions. The lease changes the program's live PTY size and selects its stream without focusing the Mac tab. Send an empty payload with tab zero to release. Backgrounding, expiry, a session change, disconnect or viewer sharing also release it.
- `0x30 PING` (encrypted, JSON)
- `0x31 PONG` (encrypted, JSON)
- `0x40 PAIRING_INFO` (local IPC, JSON)
- `0x41 SESSION_STATUS` (local IPC, JSON)
- `0x42 REMOTE_TELEMETRY` (encrypted over relay, local IPC after relay client decrypts)
- `0x43 CLIENT_STATE` (encrypted, JSON)
- `0x44 RELAY_STATUS` (local IPC, JSON — helper-to-relay transport state and optional reconnect delay)
- `0x45 RELAY_CREDENTIAL` (encrypted, JSON, Mac to iOS — `{ "phone_id", "relay_secret", "relay_key_id" }`, the phone's own relay credential)
- `0x50 APPROVAL_REQUEST` (encrypted, JSON)
- `0x51 APPROVAL_RESPONSE` (encrypted, JSON)
- `0x53 APPROVAL_RESULT` (encrypted, JSON, Mac to iOS). A Mac that supports
  receipts sets `response_confirmation: true` on its approval requests.
  The phone then sets `expects_result: true` on its response. The receipt
  includes `request_id`, the first applied `approved` choice, `accepted`,
  and an optional `message`. The agent clears the pending approval when it
  receives the Mac's result. The host can replay its recent result by
  request ID after a reconnect without applying the choice again.

- `0x52 NOTIFICATION_EVENT` (encrypted, JSON)
- `0x60` to `0x64` VIEWER_SHARE, VIEWER_JOIN, VIEWER_DECISION, VIEWER_LEAVE,
  VIEWER_OUTPUT (cleartext, read-only viewers of a terminal shared by Chau7
  Next; the Swift app never sends them. See
  `docs/remote-control/VIEWER-PROTOCOL.md`)
- `0x65 RELAY_ACK` (cleartext, iOS to relay, never forwarded — 8-byte
  little-endian running total of bytes the phone has received and applied,
  sent about every 256 KiB. The Workers runtime does not report a socket's
  send queue, so the relay subtracts this total from what it has sent: above
  4 MiB unacknowledged it drops `TERMINAL_GRID_SNAPSHOT` frames, above 16 MiB
  it closes the phone's socket (1013). A phone that never acknowledges is
  never measured.)
- `0x7F ERROR` (encrypted, JSON)

JSON payloads are UTF-8.

Golden fixtures for every JSON payload live in `docs/fixtures/` and are
round-trip-tested from both Swift
(`apps/chau7-ios/Chau7Core/Tests/Chau7CoreTests/Remote/RemoteWirePayloadFixtureTests.swift`)
and Go (`internal/agent/fixtures_test.go`). Change a payload by updating the
fixture and both implementations together; this document is the normative
description.

Unless a field is documented as an ISO 8601 string, Swift `Date` values are
encoded with the default `Codable` strategy: a JSON **number** of seconds
since 2001-01-01T00:00:00Z (`timeIntervalSinceReferenceDate`).

### HELLO

```json
{
  "device_id": "uuid",
  "role": "mac|ios",
  "nonce": "base64-16bytes",
  "pub_key_fp": "base64-8bytes",
  "app_version": "x.y.z"
}
```

### PAIR_REQUEST

```json
{
  "device_id": "uuid",
  "pairing_proof": "base64-32bytes",
  "ios_pub": "base64",
  "ios_name": "iPhone"
}
```

### PAIR_ACCEPT

```json
{
  "device_id": "uuid",
  "mac_pub": "base64",
  "mac_name": "MacBook Pro"
}
```

### PAIR_REJECT

```json
{ "reason": "expired_code|invalid_code|update_required|rate_limited|invalid_ios_pub|internal_error" }
```

### SESSION_READY

```json
{ "session_id": "base64-8bytes" }
```

### TAB_LIST

```json
{
  "tabs": [
    { "tab_id": 1, "title": "Shell", "is_active": true, "is_mcp_controlled": false },
    {
      "tab_id": 2,
      "title": "Claude",
      "project_name": "chau7-macos",
      "branch_name": "main",
      "ai_provider": "Claude",
      "is_active": false,
      "is_mcp_controlled": false
    }
  ]
}
```

Tab IDs are session-scoped `u32` values assigned by macOS. `project_name`,
`branch_name`, and `ai_provider` are optional and omitted when unknown. The
tab list aggregates controllable tabs across **all** open macOS windows, so a
client sees every session regardless of which window owns it.

### TAB_SWITCH

```json
{ "tab_id": 2 }
```

### ACTIVITY_STATE

This is the distilled remote AI task state selected by macOS for iOS Live
Activity rendering. Canonical Swift shape: `RemoteActivityState`
(`apps/chau7-ios/Chau7Core/Sources/Chau7Core/RemoteActivityState.swift`).

```json
{
  "activity_id": "tab-2-session-abc123",
  "tab_id": 2,
  "tab_title": "Claude",
  "tool_name": "Claude",
  "project_name": "chau7-macos",
  "session_id": "abc123",
  "status": "running|approval_required|waiting_input|completed|failed|idle",
  "headline": "Claude is active",
  "detail": "swift test",
  "logo_asset_name": "claude-logo",
  "tab_color_name": "purple",
  "is_selected_tab": true,
  "started_at": 804600000,
  "updated_at": 804600042.5,
  "approval": {
    "request_id": "uuid",
    "command": "swift test",
    "flagged_command": "swift test"
  }
}
```

`started_at`/`updated_at` are Swift `Date` numbers (seconds since 2001-01-01).
`project_name`, `session_id`, `detail`, `logo_asset_name`, `tab_color_name`,
`started_at`, and `approval` are optional and omitted when absent.

Rules:

- macOS computes this from session state (`effectiveStatus` + approval contexts) and exports only the single highest-priority activity
- Priority order: `approval_required` > `waiting_input` > `failed` > `running` > `completed` > `idle`
- `completed` and `failed` are transient end states
- iOS must treat this payload as authoritative

### ACTIVITY_CLEARED

```json
{ "reason": "idle|disconnect|selection_changed|activity_ended" }
```

### CACHED_TAB_LIST

Same payload as TAB_LIST, encrypted like it. The agent replays its last cached tab list to a
freshly connected client before live frames resume, so the UI is populated
immediately.

### INTERACTIVE_PROMPT_LIST

The full current set of interactive prompts (list replace, not delta).
Canonical Swift shape: `RemoteInteractivePromptListPayload`
(`apps/chau7-ios/Chau7Core/Sources/Chau7Core/RemoteInteractivePrompt.swift`).

```json
{
  "prompts": [
    {
      "id": "prompt-1",
      "tab_id": 3,
      "tab_title": "migrate",
      "tool_name": "Claude Code",
      "project_name": "Mockup",
      "branch_name": "main",
      "current_directory": "/Users/dev/Mockup",
      "prompt": "Overwrite existing file?",
      "detail": "optional detail line",
      "options": [
        { "id": "yes", "label": "Yes", "response": "y" },
        { "id": "no", "label": "No", "response": "n", "is_destructive": true }
      ],
      "detected_at": 804600000
    }
  ]
}
```

`is_destructive` is present iff `true` (Go `omitempty`; Swift mirrors this).
`detected_at` is a Swift `Date` number.

Current senders include `pane_id` (UUID). Prompt responses require the
`scoped_prompt_response` TAB_LIST capability and never fall back to tab-only
INPUT. Older prompts without pane identity remain visible but must be answered
on the Mac until it is updated.

### INTERACTIVE_PROMPT_RESPONSE

```json
{"prompt_id":"prompt-1","pane_id":"11111111-1111-4111-8111-111111111111","action":"select","option_id":"yes"}
```

The frame header identifies the tab. Actions are `select`, `toggle`, `submit`,
or `custom` (`custom_text` instead of `option_id`). The Mac verifies that the
prompt is still current, belongs to that tab and pane, and offers the named
option before deriving any keystrokes. Toggle/submit require a multi-select
prompt. Missing, closed, mismatched, and already-answered targets fail closed.
The Go helper forwards the encrypted frame without changing the action.

### PANE_INPUT

```json
{"pane_id":"11111111-1111-4111-8111-111111111111","text":"hello\r"}
```

Exactly one of `text` or `keys` (KEY_INPUT key array) is required. Advertised by
the `pane_input` capability; `input_pane_id` in each TAB_LIST entry identifies
the terminal being streamed. The Mac rejects stale pane IDs and ambiguous
legacy tab-only INPUT/KEY_INPUT for split tabs. Protected-action approvals retain
pane, session, and terminal-instance identity until the decision is delivered.

### CLIENT_STATE

Sent by iOS whenever its delivery-relevant state changes. The agent uses it
to gate push notifications (`shouldNotifyClientViaPush`). Canonical Swift
shape: `RemoteClientStatePayload`
(`apps/chau7-ios/Chau7Core/Sources/Chau7Core/Remote/RemoteWirePayloads.swift`).

```json
{
  "app_state": "foreground|background",
  "stream_mode": "full|approvals_only",
  "terminal_presentation": "text|replay|grid",
  "push_token": "hex",
  "push_topic": "bundle-id",
  "push_environment": "development|production",
  "notifications_authorized": true
}
```

`terminal_presentation` is optional for rolling compatibility. `text` sends a
bounded ANSI snapshot followed by incremental output, `replay` sends the same
wire representation for reconstruction by the client's terminal emulator, and
`grid` sends coalesced full-grid snapshots. A missing value requests the legacy
dual text-and-grid stream.

### APPROVAL_REQUEST

Sent by macOS when a command or protected action needs remote approval.
Canonical Swift shape: `ApprovalRequestPayload` (Chau7Core).

```json
{
  "request_id": "uuid",
  "command": "rm -rf build",
  "flagged_command": "rm -rf build",
  "timestamp": "ISO8601",
  "tab_title": "build",
  "tool_name": "Claude Code",
  "project_name": "Mockup",
  "branch_name": "main",
  "current_directory": "/Users/dev/Mockup",
  "recent_command": "swift build",
  "context_note": "optional",
  "session_id": "sess-abc"
}
```

All fields after `timestamp` are optional. Decoders must tolerate a missing
`timestamp` (older agent re-encodes omitted it) and fall back to receipt time.
`push_title` / `push_subtitle` / `push_body` carry pre-formatted push text
composed on the Mac by the shared notification formatter; the agent and iOS
prefer them and fall back to local formatting when absent. `spine_seq`
(optional uint64) is the Mac's event-spine high-water at emit time; the agent
adopts it as the pending-state `state_version` when it is ahead of its local
counter. The prompt-list payload carries the same optional field at the list
level.

### APPROVAL_RESPONSE

```json
{ "request_id": "uuid", "approved": true }
```

Input the phone sends (INPUT, KEY_INPUT, PANE_INPUT, a prompt response) passes
the Mac's dangerous-command guard like input typed on the Mac. When the guard
holds it for confirmation, the Mac does not refuse it: it sends an
APPROVAL_REQUEST whose `command` and `flagged_command` are the held command and
whose `context_note` says why it is held. `approved: true` types the held input
(the Mac's own confirmation is answered the same way); `approved: false` drops
it. The request is withdrawn from the Mac's pending approvals when the
confirmation is answered on the Mac instead. Related ERROR codes, all sent on
the input's tab:

- `input_held`: more input arrived for a pane whose confirmation is still
  waiting. The input is dropped and the APPROVAL_REQUEST is sent again.
- `command_blocked`: the command is on the Mac's block list or would harm
  Chau7 itself. Nothing ran and no approval can run it.
- `approval_stale`: the approval arrived after the terminal changed (other
  input, another directory) or after the Mac answered. Nothing was typed.

### NOTIFICATION_EVENT

A user-facing notification composed entirely on the Mac (semantic kind +
pre-formatted text). The agent relays it as a push when the client is
push-eligible; it dedups on `identity_key` (at most one push per key) and
never formats or decides. This is how non-approval kinds (task finished /
failed) reach the phone. Canonical Swift shape:
`RemoteNotificationEventPayload` (Chau7Core).

```json
{
  "kind": "task_finished",
  "identity_key": "session:sess-abc",
  "title": "Mockup — Claude Code: Finished",
  "subtitle": "build · Mockup (main)",
  "body": "All tests pass",
  "thread_id": "build"
}
```

`subtitle` and `thread_id` are optional.

### OUTPUT

Raw PTY bytes. Current clients advertise `supports_output_timing: true` in
`CLIENT_STATE`. For those clients the frame also carries flag `0x02`, and its
payload starts with a 24-byte `CH7O` v1 timing header: magic (4 bytes),
version/reserved (4 bytes), first-capture Unix microseconds (`u64le`), and send
Unix microseconds (`u64le`). The remaining bytes are the original PTY output.
Clients must continue accepting unwrapped OUTPUT frames from older senders.

### INPUT

Legacy UTF-8 bytes. Submit uses CR (`\r`); modern clients use PANE_INPUT.

### SNAPSHOT

Raw PTY bytes for the last N KB. Sent by macOS on iOS connect.

### TERMINAL_GRID_SNAPSHOT

Binary encoding of the current terminal grid (cells + attributes) for
faithful remote rendering. See `RemoteTerminalGridSnapshot` in Chau7Core for
the layout.

### CHECKPOINT_REQUEST

Empty payload. The iPhone sends this after intentionally fast-forwarding an
overloaded output queue; macOS replies with a fresh SNAPSHOT without changing
the locally focused tab.

### PING / PONG

```json
{ "ts": "ISO8601" }
```

### ERROR

```json
{ "code": "unauthorized|bad_frame|internal_error", "message": "..." }
```

The Mac also reports input it could not deliver with its own codes:
`tab_unavailable`, `invalid_input_encoding`, `stale_prompt`, and the
command-guard codes `input_held`, `command_blocked` and `approval_stale`
(see APPROVAL_RESPONSE).

### PAIRING_INFO

Local IPC payload:

```json
{
  "relay_url": "wss://relay.chau7.sh/connect",
  "device_id": "uuid",
  "mac_pub": "base64",
  "pairing_code": "123456",
  "pairing_key": "base64-32bytes",
  "expires_at": "ISO8601",
  "relay_secret": "derived-ios-role-credential",
  "relay_key_id": "public-key-id",
  "relay_pair_id": "p1782909000",
  "relay_pair_secret": "pairing-window-credential"
}
```

### SESSION_STATUS

Local IPC payload:

```json
{ "status": "connecting|ready|disconnected" }
```

### REMOTE_TELEMETRY

Structured iOS-side telemetry forwarded to macOS for device-scoped debugging.

```json
{
  "id": "uuid",
  "source": "ios",
  "device_id": "uuid",
  "device_name": "Christophe's iPhone",
  "app_version": "1.1.0",
  "session_id": "base64-8bytes",
  "event_type": "connect_requested",
  "status": "connecting",
  "tab_id": 2,
  "tab_title": "Shell",
  "message": "optional detail",
  "metadata": { "relay_host": "wss://..." },
  "timestamp": 794770102.125
}
```

## REST channel (relay HTTP API)

Alongside the WebSocket, the relay exposes an HTTP API used for push
delivery and for state recovery when the WS is not (yet) connected. All
routes require a scoped single-use HMAC relay token unless the relay runs
with `RELAY_ALLOW_UNAUTHENTICATED`.

- `POST /push/register/:deviceId` (role=mac, scope=push) — register an iOS
  device's APNs token. Body: `{ "token", "topic", "environment" }`.
- `POST /push/notify/:deviceId` (role=mac, scope=push) — forward a push
  notification to the registered device. The relay builds the APNs payload
  (`time-sensitive` interruption level, thread grouping by tab title).
- `PUT /phones/:deviceId` (role=mac, scope=phones) — replace the list of
  phones this Mac trusts; see "Per-phone credentials". Answers
  `{ "locked": bool, "phones": n }`.
- `POST /pending/:deviceId` (role=mac, scope=pending) — replace the pending
  approvals/prompts snapshot. Body: the `pending_state.json` fixture shape:

  ```json
  {
    "approvals": [ { /* APPROVAL_REQUEST payload */ } ],
    "interactive_prompts": [ { /* INTERACTIVE_PROMPT_LIST entry */ } ]
  }
  ```

  The agent posts this on every pending-state change (`syncPendingState`).
- `GET /pending/:deviceId` (role=ios, scope=pending) — read the snapshot.
  The relay adds an `updated_at` ISO 8601 string stamped at write time.

**Consistency:** the REST snapshot and the WS delta stream are two
independent channels. Clients must merge (never wholesale-replace) so that a
stale snapshot cannot clobber approvals that arrived over the WS after the
snapshot was written. Additionally, the agent stamps each snapshot with
`session_epoch` (a random identifier minted per agent session generation,
regenerated on `resetSession`) and `state_version` (monotonic within an
epoch): within one epoch a client applies only strictly newer versions, and
a changed epoch resets its arbitration state. Snapshots from older agents
lack the fields and rely on the client's delta-journal merge alone.

`state_version` is sourced from the Mac's `spine_seq` when the inbound
approval/prompt payloads carry it (the Mac's durable event spine keeps that
sequence monotonic even across Mac app restarts); syncs without a Mac seq —
iOS-triggered clears, older Macs — fall back to a strictly-increasing local
increment, so the stream never regresses either way.

### Pending REST validation

The relay preserves canonical session epoch/version metadata, approval push text,
severity and spine sequence, plus prompt pane UUIDs, multi-select flags and the
numeric Swift date encoding (seconds since 2001-01-01). Unknown fields are dropped
and existing count/string caps still apply. A malformed prompt target is dropped
as a whole rather than converted into an unscoped prompt.

A versioned REST snapshot must include both a nonempty ASCII epoch identifier
(`A-Z`, `a-z`, digits, `_`, `-`; at most 128 characters) and a nonnegative exact
integer `state_version`. The relay accepts JSON integers up to `2^53 - 1`; larger
versions are rejected with 400 rather than rounded or converted into legacy
unversioned snapshots. Approval `spine_seq` uses that same exact range. Snapshots
without either ordering field remain compatible with older agents. Invalid
ordering metadata returns 400 and leaves the prior stored snapshot intact.

### Pending REST retention and deletion

WebSocket encryption does not encrypt the pending-state REST snapshot. HTTPS
protects transport; the relay can read and persist the sanitized approval/prompt
metadata for four hours after its latest POST. Expired GET returns empty
`approvals`/`interactive_prompts` with the epoch `updated_at` and deletes the
stored snapshot. `DELETE /pending/:deviceId` requires a mac-role, pending-scope,
single-use bearer token and returns 204; iOS read credentials cannot delete it.
Deletion does not remove live replay entries or push registrations. APNs
registrations last thirty days from registration unless explicitly revoked or
rejected as invalid; their lifetime is separate from pending state. The relay
README defines alarm, legacy activation and platform-delay behavior.
