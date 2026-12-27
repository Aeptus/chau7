#!/bin/bash
# Install an opt-in link to this production bundle. Never replace a user command.
set -euo pipefail
contents="$(cd "$(dirname "$0")/.." && pwd -P)"
app="$(dirname "$contents")"
helper="$contents/MacOS/chau7-next-cli"
dest="${HOME:?}/.local/bin/chau7"
[[ "$app" == */Chau7.app && -x "$helper" ]] || { echo "Run the installer inside Chau7.app." >&2; exit 1; }
[[ "$(plutil -extract CFBundleIdentifier raw "$contents/Info.plist")" == "@CHAU7_BUNDLE_ID@" ]]
[[ "$(plutil -extract Chau7BuildChannel raw "$contents/Info.plist")" == production ]]
/usr/bin/codesign --verify --deep --strict "$app"
if [[ -L "$dest" && "$(readlink "$dest")" == "$helper" ]]; then
  echo "Chau7 CLI already installed at $dest"
  exit 0
fi
if [[ -e "$dest" || -L "$dest" ]]; then
  echo "Existing command left unchanged: $dest" >&2
  exit 1
fi
mkdir -p "$(dirname "$dest")"
ln -sh "$helper" "$dest"
echo "Installed $dest. Run ~/.local/bin/chau7 --help or add ~/.local/bin to PATH."
