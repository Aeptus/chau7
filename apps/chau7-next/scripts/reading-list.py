#!/usr/bin/env python3
"""Read committed public sources and emit advisory C8 inventory or a selection."""

import argparse
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
APP = "apps/chau7-next/"
IOS = "apps/chau7-ios/"
RUST = APP + "crates/"
GUIDE = "docs/behavior-sources.md"
README = APP + "README.md"
UX = IOS + "docs/REMOTE-UX.md"
REGISTRY = RUST + "chau7_next_core/src/command_detection.rs"
HOST = RUST + "chau7_next/src/remote/host.rs"
# A moved passage must still match both reviewed boundaries.
PASSAGES = [
    (
        "desktop",
        "Chau7 for macOS",
        README,
        "Chau7 for macOS, built",
        "tags.",
        ["viewport", "agents", "pairing-review", "migration", "magi-removal"],
    ),
    (
        "viewport",
        "Phone viewport and verification",
        GUIDE,
        "## Why the phone resizes a live terminal",
        "backgrounding. A renewed lease",
        ["scrolling", "protocol", "replay"],
    ),
    ("scrolling", "Terminal scrolling on iPhone", UX, "## Terminal scrolling", "- Alternate-screen grids", []),
    (
        "protocol",
        "Terminal viewport wire contract",
        "services/chau7-remote/docs/PROTOCOL.md",
        "- `0x28 TERMINAL_SIZE`",
        "- `0x29 TERMINAL_VIEWPORT`",
        [],
    ),
    (
        "replay",
        "Replay and viewport subscriptions",
        IOS + "docs/ARCHITECTURE.md",
        "The phone advertises `terminal_resume`",
        "replacement. Numeric tab IDs",
        ["protocol"],
    ),
    (
        "pairing-review",
        "Multiple Macs require maintainer review",
        GUIDE,
        "**Multiple Macs remain disputed.",
        "support as unconfirmed",
        [],
    ),
    (
        "agents",
        "Agent detection and resume capabilities",
        GUIDE,
        "## What AI detection means",
        "exists, a session can resume",
        ["detection"],
    ),
    (
        "detection",
        "Command and output detection · AIX-001 to AIX-003",
        "docs/rust-port/inventory/AI.md",
        "| AIX-001 |",
        "| AIX-003 |",
        ["parity"],
    ),
    (
        "migration",
        "Rust desktop and retired Swift desktop",
        "docs/rust-port/DUAL-SHIP.md",
        "Status (2026-10-23)",
        "`apps/chau7-ios/Chau7Core`.",
        ["parity"],
    ),
    (
        "parity",
        "How to read historical parity results",
        "docs/rust-port/PARITY.md",
        "Later documentation-only commits",
        "Mac acceptance, production migration",
        [],
    ),
    (
        "magi-removal",
        "MAGI retirement and surviving tools",
        "docs/magi-removal.md",
        "Issue #91 was resolved",
        "tools. Those general capabilities",
        [],
    ),
]
CHECKS = [
    (HOST, "fn viewport_routes_live_output_without_switching_the_mac_tab("),
    (HOST, "fn viewport_expires_and_restores_the_original_session_if_a_pane_changes("),
    (HOST, "fn sharing_and_backgrounding_release_the_viewport_and_refuse_new_sizes("),
    (
        IOS + "Chau7RemoteAppTests/RemoteClientCollaboratorTests.swift",
        "final class RemoteTerminalViewportGeometryTests:",
    ),
    (UX, "- Support for multiple Macs in the iOS app"),
    (IOS + "docs/UX-UI-RECOMMENDATIONS.md", '### 11. "Multiple Macs"'),
    (IOS + "Chau7RemoteApp/RemoteClient.swift", "var pairingInfo: PairingInfo?"),
]


def git(*args):
    return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=ROOT, encoding="utf-8")


def locate(lines, marker):
    hits = [n for n, line in enumerate(lines, 1) if line.lstrip().startswith(marker)]
    if len(hits) != 1:
        raise ValueError(f"review missing or ambiguous passage {marker!r}")
    return hits[0]


def capabilities(source, guide):
    table = source.split("pub const AI_TOOLS: &[AiToolEntry] = &[", 1)[1].split("\n];", 1)[0]
    entries = table.split("AiToolEntry {")[1:]
    tools = {}
    for entry in entries:
        name = re.search(r'display_name: "([^"]+)"', entry)
        command = re.search(r"command_names: &\[(.*?)\],", entry, re.S)
        output = re.search(r"output_patterns: &\[(.*?)\],", entry, re.S)
        resume = re.search(r"resume_format: (Some\(|None,)", entry)
        event = re.search(r"event_source_raw_value: (Some\(|None,)", entry)
        if not (name and command and output and resume and event) or name[1] in tools:
            raise ValueError("review AI registry format")
        tools[name[1]] = dict(
            commands=re.findall(r'"([^"]+)"', command[1]),
            banner=bool(output[1].strip()),
            patterns=len(re.findall(r'"([^"]+)"', output[1])),
            resume=resume[1] == "Some(",
            event=event[1] == "Some(",
        )
    if not tools:
        raise ValueError("empty AI registry")
    block = guide.split("| Tool | Command names | Output patterns | Resume format | Event source |", 1)[1]
    recorded = block.strip().split("\n\n", 1)[0].splitlines()[1:]
    expected = []
    for name, row in tools.items():
        resume_text = "Yes" if row["resume"] else "No"
        event_text = "Yes" if row["event"] else "No"
        expected.append(f"| {name} | {len(row['commands'])} | {row['patterns']} | {resume_text} | {event_text} |")
    if recorded != expected:
        raise ValueError("review registry drift in docs/behavior-sources.md")
    return tools


def inventory():
    revision = git("rev-parse", "--verify", "HEAD^{commit}").strip()
    paths = {p[2] for p in PASSAGES} | {p[0] for p in CHECKS} | {REGISTRY}
    sources = {path: git("show", f"{revision}:{path}") for path in sorted(paths)}
    checks = [dict(path=p, line=locate(sources[p].splitlines(), marker)) for p, marker in CHECKS]
    docs = []
    excerpts = set()
    for slug, title, path, start, end, links in PASSAGES:
        lines = sources[path].splitlines()
        first, last = locate(lines, start), locate(lines, end)
        excerpt = "\n".join(lines[first - 1 : last])
        if not 0 < last - first + 1 <= 80 or len(excerpt.encode()) > 4096 or excerpt in excerpts:
            raise ValueError(f"review bounds or duplicate excerpt for {slug}")
        excerpts.add(excerpt)
        docs.append(dict(slug=slug, title=title, path=path, language="en", first=first, last=last, references=links))
    slugs = {d["slug"] for d in docs}
    if len(docs) != len(slugs) or any(set(d["references"]) - slugs for d in docs):
        raise ValueError("review reading list references")
    return dict(
        revision=revision,
        evidence=checks,
        tools=capabilities(sources[REGISTRY], sources[GUIDE]),
        excluded=["legacy Swift desktop instructions", "archived MAGI protocol"],
        requires_review=["pairing-review"],
        selection=dict(domain="chau7", documents=docs),
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--selection", action="store_true", help="emit only the public selection")
    args = parser.parse_args()
    result = inventory()
    print(json.dumps(result["selection"] if args.selection else result, indent=2))
