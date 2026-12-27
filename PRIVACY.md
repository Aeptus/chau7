# Privacy

Chau7 saves sessions and usage statistics locally. Programs you run in a terminal, including AI agents, can send commands, prompts, files and tool results to services you configure. Those services have their own privacy and retention policies.

## Local data on macOS

The Rust production app uses `~/Library/Application Support/Chau7/RustV1/` and `~/.chau7/rust-v1/`. An upgrade can leave earlier profiles and dated backups on disk. A backup can contain the same sensitive data as the original profile.

- Session restoration can save terminal output, working directories, tab names and identifiers used to resume AI conversations.
- Command history, event logs and usage records can reveal project names, commands, models, token counts and costs.
- Treat these files as private. Review diagnostics before sharing them and keep backups out of public issues and repositories.

## Bug reports

When you use the in-app bug reporter (Option+Cmd+I):

1. **You choose what to include.** All diagnostic sections (logs, terminal state, session data) are off by default. You toggle on only what you want to share.
2. **Your report is sent via HTTPS** through a Cloudflare Worker relay ([`services/chau7-issues/src/worker.js`](services/chau7-issues/src/worker.js)) to a [private GitHub repository](https://github.com/aeptus/chau7-issue-intake) that only project maintainers can access.
3. **No data is sent until you hit Submit.** The report is composed locally and you can preview the full markdown content before sending.
4. **Rate limited.** The relay enforces a maximum of 5 reports per hour per IP to prevent abuse.

The in-app privacy page ([`issue_privacy.rs`](apps/chau7-next/crates/chau7_next_core/src/issue_privacy.rs)) provides further details accessible from the bug report dialog.

### Sub-processors

Only two third-party services are involved in bug report submission:

| Service | Role | Data access |
|---------|------|-------------|
| **Cloudflare** (Workers + Durable Objects) | Relay. Receives the report payload, forwards it to GitHub, discards it. No persistent storage. | Transient: report payload in memory during forwarding |
| **GitHub** (private repo) | Storage. The report becomes a GitHub issue in a private repository. | Persistent: report content stored as a GitHub issue |

Both services process data under their respective DPAs. No other third parties are involved.

### Legal basis

Bug report processing is based on legitimate interest (GDPR Art. 6(1)(f)) — you initiate the report, choose the content, and submit it voluntarily. You can request deletion of any submitted report by opening an issue or contacting the maintainer.

## API proxy

When enabled, the local Go proxy forwards requests, including their authentication headers and request bodies, to the configured upstream service. It records usage information such as model, token counts, latency and estimated cost. Check the destination before configuring a proxy or using a custom endpoint.

Source: [`services/chau7-proxy/`](services/chau7-proxy/)

## Remote control

The remote control feature (iOS companion app) relays encrypted frames between your Mac and iPhone through a Cloudflare Worker. The relay does not inspect or store frame payloads — it forwards opaque encrypted data. Encryption uses ChaCha20-Poly1305 with keys derived from a Curve25519 key exchange.

The separate pending-state REST path uses HTTPS and authenticated device/role
access, but its approval commands, prompt text, directory paths and tab/project
metadata are readable by Cloudflare. The latest snapshot is retained for four
hours; stale GETs delete it and return an empty snapshot, and an authenticated
Mac can explicitly delete it. APNs device tokens are retained for thirty days
from registration and removed on explicit revocation, expiry, or a provider
invalid-token response. Notification titles/bodies are shared with Cloudflare
and Apple to deliver the requested alerts. Replay-protection entries remain
until the token's final accepted second ends (120-second TTL plus permitted
future clock skew). Alarms clean idle storage; expired reads and push delivery
also enforce expiry. Legacy records are cleaned on activation, and no immediate
cleanup of a dormant pre-upgrade object is claimed. These remote-control records
are separate from the bug-report sub-processor table above. The relay also keeps, for each Mac, the list of phones that Mac trusts (a short hash of each phone's public key) so that a phone you remove can no longer connect; it is kept until your Mac replaces it.

Source: [`services/chau7-relay/`](services/chau7-relay/) and [`services/chau7-remote/`](services/chau7-remote/)

Protocol: [`services/chau7-remote/docs/PROTOCOL.md`](services/chau7-remote/docs/PROTOCOL.md)

## MCP server

The MCP server exposes tools over a Unix socket at `~/.chau7/rust-v1/mcp.sock` (`~/.chau7-next/mcp.sock` for the side-by-side Chau7 Next build) with permissions `0600` (owner-only). Any process running as your user can connect. The tools can read terminal output, send input, manage tabs, and query history. The socket is local. A connected client can pass tool results to a remote AI provider or run network commands.

Source: [`apps/chau7-next/crates/chau7_next/src/mcp/`](apps/chau7-next/crates/chau7_next/src/mcp/)
