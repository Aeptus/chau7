"""Keep direct Go environment reads at the proxy startup boundary."""

import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[3] / "services/chau7-proxy"
if not (root / "config.go").is_file():
    sys.exit("Missing proxy configuration module")

violations = []
for path in root.rglob("*.go"):
    if path == root / "config.go" or path.name.endswith("_test.go"):
        continue
    source = path.read_text()
    aliases = {"os", "syscall"}
    aliases.update(re.findall(r'^\s*(\w+)\s+"(?:os|syscall)"', source, re.MULTILINE))
    reads = re.compile(r"\b(?:" + "|".join(sorted(aliases)) + r")\s*\.\s*(?:Getenv|LookupEnv|Environ)\b")
    for number, line in enumerate(source.splitlines(), 1):
        if reads.search(line.partition("//")[0]):
            violations.append(f"{path}:{number} read environment in config.go")
if violations:
    sys.exit("\n".join(violations))
