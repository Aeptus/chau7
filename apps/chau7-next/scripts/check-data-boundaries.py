"""Reject lossy conversions at the persistence boundary before compiling."""

import re
import sys
from pathlib import Path

core = Path(__file__).resolve().parents[1] / "crates/chau7_next_core/src"
rules = [
    ("telemetry/store.rs", r"\bas\s+[iu](?:8|16|32|64|size)\b", "use checked SQLite conversions"),
    ("telemetry/store.rs", r"unwrap_or\(\s*ToolCallStatus::Success", "preserve unknown tool status"),
    (
        "session_recorder.rs",
        r"DateTime::from_timestamp\([^;{}]*?\)\s*\.unwrap_or_default\(",
        "reject invalid timestamps",
    ),
]
for relative, pattern, message in rules:
    path = core / relative
    text = re.sub(r"(?m)^[ \t]*//.*$", "", path.read_text())
    for match in re.finditer(pattern, text):
        line = text.count("\n", 0, match.start()) + 1
        sys.exit(f"{relative}:{line} {message}")
