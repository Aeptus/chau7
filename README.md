# Chau7

Your coding agents are running. All of them. Across models, across windows, sometimes at 3 AM. Chau7 is the macOS terminal that notices they exist, tracks what they cost, and lets you steer from the outside. Named after a sock. We're not even sorry.

> **Chau7 for macOS** uses Rust and GPUI. See the [macOS source](apps/chau7-next/README.md) and [production release guide](docs/rust-port/PRODUCTION-RELEASE.md).

[![Release](https://github.com/aeptus/chau7/actions/workflows/release.yml/badge.svg)](https://github.com/aeptus/chau7/actions/workflows/release.yml)
![License](https://img.shields.io/badge/license-AGPL--3.0-blue)

## What it does

- **See every agent.** Detects 13+ AI tools automatically: Claude Code, Codex, Cursor, Windsurf, Copilot, Aider, Cline, Continue, Goose, Devin, Mentat, Amazon Q, Amp. Knows when they finish, fail, or need approval. Zero config.
- **Know what it costs.** Per-run token counts, cost tracking, tool call distribution. Across providers, across models. All in one place.
- **Steer from the outside.** MCP tools over an owner-only local Unix socket. Read terminal output, send input, approve tool use, launch agents, stop them. Control from another terminal, a script, or your phone.
- **Trust it.** Everything stays on your machine. No analytics, no heartbeats, no "anonymous" usage data. API keys forwarded by the local proxy, never stored. [Full privacy details](PRIVACY.md).
- **The terminal underneath.** Rust from the terminal emulator to the GPUI interface, with GPU rendering through Metal. Tabs auto-group by git repo. Not Electron. Not a wrapper.

## FAQ

**Why is it named Chau7?** Long story involving a sock, a French RPG audio comedy, and questionable life choices. [The origin story](https://chau7.sh/about) explains everything. Or nothing. Depends on your tolerance for absurdity.

**Why AGPL?** Chau7 is free software. Use it on your machine, modify it, share it. If you offer a modified version as a service, share your changes too. That's the deal.

**Does the proxy send my data anywhere?** No. `chau7-proxy` runs locally. API keys pass through to the original provider. Nothing is stored, nothing is transmitted elsewhere. See [SECURITY.md](SECURITY.md) for the full picture.

**Is it stable?** It's a beta built by one person with a lot of AI agents helping. It works well enough that we use it every day. It crashes occasionally. We fix things fast.

## Layout

```
apps/
  chau7-next/               # Chau7 for macOS: Rust/GPUI app (Cargo workspace)
  chau7-ios/                # Native iOS companion app
    Chau7Core/              #   Shared Swift package used by the iOS app and widget
crates/                     # Shared Rust workspace (own toolchain and lockfile)
  chau7_terminal/           #   Terminal emulator, used by the macOS and iOS apps
  chau7_md/                 #   Terminal markdown renderer
services/
  chau7-proxy/              # Go TLS proxy for API analytics
  chau7-relay/              # Cloudflare Workers relay
  chau7-remote/             # Go relay client for macOS
  chau7-issues/             # Bug-report intake worker
scripts/                    # Repo-level CI and build orchestration
```

- [macOS app (Rust/GPUI)](apps/chau7-next/README.md), port history in [docs/rust-port](docs/rust-port/)
- [iOS app](apps/chau7-ios/README.md)
- [Rust terminal crate](crates/chau7_terminal/README.md)
- [Analytics proxy](services/chau7-proxy/README.md)
- [Relay service](services/chau7-relay/README.md)
- [Remote agent](services/chau7-remote/README.md)
- [Remote protocol](services/chau7-remote/docs/PROTOCOL.md)
- [Scripts reference](scripts/README.md)
- [Documentation map](docs/README.md)

## Install

```bash
brew tap aeptus/chau7
brew install --cask chau7
```

Or grab the DMG from the [latest release](https://github.com/aeptus/chau7/releases/latest). Check the release notes for the version and upgrade instructions.

## Command-line tools

After moving Chau7 0.6.0 or later to Applications, run these commands in Terminal to install and check the optional skills CLI.

```bash
/bin/bash /Applications/Chau7.app/Contents/Resources/install-chau7-cli.sh
~/.local/bin/chau7 --version
~/.local/bin/chau7 skills list
```

The installer creates a link in `~/.local/bin` and refuses to replace an existing command. Check `type -a chau7` if another launcher appears first on your PATH. The link follows future app updates at the same location.

## Build

```bash
cd apps/chau7-next
CHANNEL=production RELEASE_VERSION=0.6.0 BUILD_NUMBER="$(date -u +%Y%m%d%H%M)" ./scripts/bundle-macos.sh
```

This creates `target/bundle/Chau7.app` without installing it. For development with
a separate profile, see the [macOS build guide](apps/chau7-next/README.md).
The directory name `chau7-next` is historical.

Requirements: macOS 13+, Xcode 26.6 and the tool baseline in [mise.toml](mise.toml). The bundle script also builds the Go helpers (`services/chau7-proxy`, `services/chau7-remote`) and the shared `crates/` tools when Go is installed. See [contributor setup](CONTRIBUTING.md#setting-up).

## Local CI

```bash
mise install
mise exec -- pnpm install
mise exec -- pnpm setup:check
```

`pre-commit` runs `pnpm quality:staged`. `pre-push` runs `pnpm quality:prepush`, which scopes to the affected integration surface and upgrades to full validation for high-impact changes.

## Rule #1

Document decisions near the code. Every subdirectory has a README explaining its contents. When someone reads a file, the *why* should be reachable without leaving the directory. If you're looking for the canonical doc entry points, see the [documentation map](docs/README.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). We read every PR. Yes, actually.

## License

[AGPL 3.0](LICENSE). [Privacy](PRIVACY.md). Third-party notices in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<!-- AETHYME:BEGIN skill-learning -->

## Skill learning and maintenance

Skills are editable procedures. After meaningful work, review confirmed fixes,
user corrections, pitfalls, and repeatable techniques for a reusable lesson.

- Read the relevant existing skill before changing it; prefer the skill used
  for the work. Correct inaccurate guidance and add missing durable steps.
- Keep skills focused on reusable procedures. Exclude session transcripts,
  secrets, one-off details, and unconfirmed guesses.
- Create a new skill only for a reusable class of work with no suitable home.
- Follow this repository's skill conventions in `.codex/skills/` and
  `.claude/skills/`; keep matching mirrors aligned where the repository
  requires it. Respect ownership and do not edit system or plugin caches.

<!-- AETHYME:END skill-learning -->
