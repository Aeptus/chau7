#!/usr/bin/env bash
# Build the isolated Rust app bundle. The default Next channel remains
# Chau7 Next.app / com.chau7.next; production is opt-in via CHANNEL.
# Usage:
#   ./scripts/bundle-macos.sh            # fast optimized build for this Mac's arch
#   BUILD_MODE=diagnostic ./scripts/bundle-macos.sh # explicit symbol-rich rebuild
#   CHANNEL=production RELEASE_VERSION=0.6.0-rc.1 BUILD_NUMBER=123 ./scripts/bundle-macos.sh
#   CARGO_BUILD_VERBOSE=1 BUILD_LOG=target/logs/fast.log ./scripts/bundle-macos.sh
#   OUT_DIR=/path/to/new-artifacts ./scripts/bundle-macos.sh
#   TARGET=x86_64-apple-darwin ./scripts/bundle-macos.sh   # another Mac arch
set -euo pipefail

# Every binary in the bundle is built for the same target and the same
# minimum macOS as LSMinimumSystemVersion below.
MIN_MACOS="13.0"
export MACOSX_DEPLOYMENT_TARGET="$MIN_MACOS"
case "${TARGET:-$(uname -m)}" in
  aarch64-apple-darwin | arm64) TARGET="aarch64-apple-darwin"; GOARCH="arm64" ;;
  x86_64-apple-darwin | x86_64) TARGET="x86_64-apple-darwin"; GOARCH="amd64" ;;
  *) echo "error: unsupported target ${TARGET:-$(uname -m)}" >&2; exit 1 ;;
esac
export GOOS="darwin" GOARCH

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CARGO_PACKAGE_VERSION="$(grep -m1 '^version' "$ROOT/Cargo.toml" | sed -E 's/.*"(.*)"/\1/')"
CHANNEL="${CHANNEL:-next}"
case "$CHANNEL" in
  next)
    APP_NAME="Chau7 Next"
    BUNDLE_IDENTIFIER="com.chau7.next"
    URL_SCHEME="chau7-next"
    INFO_REVISION_KEY="Chau7NextSourceRevision"
    METADATA_STEM="Chau7-Next"
    APP_CARGO_FEATURES=()
    RELEASE_VERSION="${RELEASE_VERSION:-$CARGO_PACKAGE_VERSION}"
    ;;
  production)
    APP_NAME="Chau7"
    BUNDLE_IDENTIFIER="com.chau7.app"
    URL_SCHEME="chau7"
    INFO_REVISION_KEY="Chau7SourceRevision"
    METADATA_STEM="Chau7-Production"
    APP_CARGO_FEATURES=("chau7_next_core/production")
    : "${RELEASE_VERSION:?production packaging requires RELEASE_VERSION (for example 0.6.0-rc.1)}"
    ;;
  *)
    echo "error: CHANNEL must be 'next' or 'production' (got '$CHANNEL')" >&2
    exit 1
    ;;
esac
SEMVER_PATTERN='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-([0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*))?(\+([0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*))?$'
if [[ "$RELEASE_VERSION" =~ $SEMVER_PATTERN ]]; then
  VERSION="${BASH_REMATCH[1]}.${BASH_REMATCH[2]}.${BASH_REMATCH[3]}"
else
  echo "error: RELEASE_VERSION must be a valid semantic version (got '$RELEASE_VERSION')" >&2
  exit 1
fi
OUT_DIR="${OUT_DIR:-$ROOT/target/bundle}"
assert_safe_output() {
# Packaging must never double as installation. Resolve symlinked parents before
# deciding whether an old bundle can be replaced, and reject installed trees.
mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd -P)"
case "$OUT_DIR" in
  */Applications|*/Applications/*|*.app|*.app/*)
    echo "error: packaging output must not be inside Applications or an app bundle" >&2
    exit 1
    ;;
esac
APP="$OUT_DIR/$APP_NAME.app"
if [ -L "$APP" ]; then
  echo "error: packaging refuses an app bundle symlink" >&2
  exit 1
fi
if [ -e "$APP" ]; then
  case "$OUT_DIR" in
    "$ROOT"/target/*) ;;
    *) echo "error: packaging refuses to replace an existing app outside the build cache" >&2; exit 1 ;;
  esac
  if ! command -v lsof >/dev/null 2>&1; then
    echo "error: cannot verify whether the existing generated bundle is in use" >&2
    exit 1
  fi
  # lsof returns 1 when it finds no open files; all other errors fail closed.
  if OPEN_BUNDLE_PIDS="$(lsof -t +D "$APP" 2>&1)"; then
    echo "error: the generated app bundle is in use; choose a fresh OUT_DIR" >&2
    exit 1
  else
    LSOF_STATUS=$?
    if [ "$LSOF_STATUS" -ne 1 ] || [ -n "$OPEN_BUNDLE_PIDS" ]; then
      echo "error: cannot verify whether the existing generated bundle is in use" >&2
      exit 1
    fi
  fi
fi
}
assert_safe_output

BUILD_NUMBER="${BUILD_NUMBER:-$(date +%Y%m%d%H%M)}"
if [ "$CHANNEL" = "production" ] && [[ ! "$BUILD_NUMBER" =~ ^[0-9]+$ ]]; then
  echo "error: production CFBundleVersion must be numeric (got '$BUILD_NUMBER')" >&2
  exit 1
fi
SOURCE_REVISION="$(git -C "$ROOT" rev-parse HEAD)"
if [ -z "$(git -C "$ROOT" status --porcelain --untracked-files=all)" ]; then
  SOURCE_DIRTY_BEFORE_JSON=false
else
  SOURCE_DIRTY_BEFORE_JSON=true
fi

cd "$ROOT"
# Resolve a caller-selected relative target directory from the app workspace so
# both workspaces use the same explicit target path after changing directories.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
  case "$CARGO_TARGET_DIR" in
    /*) ;;
    *) CARGO_TARGET_DIR="$ROOT/$CARGO_TARGET_DIR" ;;
  esac
  export CARGO_TARGET_DIR
fi
# shellcheck source=apps/chau7-next/scripts/build-mode.sh
source "$ROOT/scripts/build-mode.sh"
APP_CARGO_COMMAND=(cargo build "${CARGO_BUILD_ARGS[@]}" --target "$TARGET" \
  --bin chau7-next --bin chau7-next-mcp-bridge --bin chau7-next-cli)
if [ "${#APP_CARGO_FEATURES[@]}" -gt 0 ]; then
  APP_CARGO_COMMAND+=(--features "${APP_CARGO_FEATURES[*]}")
fi
run_cargo "${APP_CARGO_COMMAND[@]}"
RELEASE_DIR="${CARGO_TARGET_DIR:-$ROOT/target}/$TARGET/release"
BIN="$RELEASE_DIR/chau7-next"
# MCP bridge: the app copies it to ~/.chau7-next/bin on launch.
BRIDGE="$RELEASE_DIR/chau7-next-mcp-bridge"

# Recheck after compilation in case an app opened while the build was running.
assert_safe_output
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/$APP_NAME"
cp "$BRIDGE" "$APP/Contents/MacOS/chau7-next-mcp-bridge"
cp "$RELEASE_DIR/chau7-next-cli" "$APP/Contents/MacOS/chau7-next-cli"
cp -R "$ROOT/resources/skills" "$APP/Contents/Resources/Skills"
# The Next installer is opt-in and must not redirect the production CLI to the
# beta binary. Production CLI installation remains unavailable until migrated.
if [ "$CHANNEL" = "next" ]; then
  cp "$ROOT/scripts/install-chau7-next-cli.sh" "$APP/Contents/Resources/install-chau7-next-cli.sh"
  chmod 755 "$APP/Contents/Resources/install-chau7-next-cli.sh"
fi
cp "$ROOT/resources/AppDockIcon.icns" "$APP/Contents/Resources/AppIcon.icns"

# Ship attribution and the source audit trail for the three modified, locked
# Apache-2.0 GPUI packages. Missing required notices fail packaging before signing.
GPUI_LICENSES="$APP/Contents/Resources/licenses/gpui"
mkdir -p "$GPUI_LICENSES"
for audit_file in README.md gpui-provenance.json gpui-modifications.json gpui-rebase-0.3.8-to-0.3.9.json; do
  cp "$ROOT/vendor/$audit_file" "$GPUI_LICENSES/$audit_file"
done
mkdir -p "$GPUI_LICENSES/history"
cp -R "$ROOT/vendor/history/0.3.8" "$GPUI_LICENSES/history/0.3.8"
for package in gpui-pre gpui-pre-macos gpui-pre-apple; do
  mkdir -p "$GPUI_LICENSES/$package"
  cp "$ROOT/vendor/$package/LICENSE-APACHE" "$GPUI_LICENSES/$package/LICENSE-APACHE"
done

# Ondine includes Pele-derived MIT code; ship both preserved upstream notices.
mkdir -p "$APP/Contents/Resources/licenses/ondine"
cp "$ROOT/resources/licenses/ondine/"* "$APP/Contents/Resources/licenses/ondine/"

# Local QR pairing uses Nayuki's MIT-licensed encoder.
mkdir -p "$APP/Contents/Resources/licenses/qrcodegen"
cp "$ROOT/resources/licenses/qrcodegen/LICENSE-MIT" "$APP/Contents/Resources/licenses/qrcodegen/LICENSE-MIT"

# Token optimizer and markdown renderer (the top-level crates/
# workspace), next to the app binary. The app installs them into
# ~/.chau7-next/bin; the wrappers pass CHAU7_CTO_BIN_DIR so chau7-optim also
# strips Chau7 Next's wrapper folder from PATH. That workspace pins its own
# toolchain (rust-toolchain.toml), which may lack the target's standard library.
OPTIM_DIR="$ROOT/../../crates"
HELPER_CARGO_COMMAND=()
if [ -d "$OPTIM_DIR" ]; then
  # Reuse the app's private per-worktree target cache by default. Explicit
  # helper-cache selection wins; otherwise CARGO_TARGET_DIR applies to both.
  OPTIM_TARGET_DIR="${OPTIM_TARGET_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}}"
  case "$OPTIM_TARGET_DIR" in
    /*) ;;
    *) OPTIM_TARGET_DIR="$ROOT/$OPTIM_TARGET_DIR" ;;
  esac
  HELPER_CARGO_COMMAND=(cargo build "${CARGO_BUILD_ARGS[@]}" --target "$TARGET" \
    -p chau7_optim -p chau7_md)
  (cd "$OPTIM_DIR" && { rustup target add "$TARGET" >/dev/null 2>&1 || true; } \
    && CARGO_TARGET_DIR="$OPTIM_TARGET_DIR" run_cargo "${HELPER_CARGO_COMMAND[@]}")
  OPTIM_OUT="$OPTIM_TARGET_DIR/$TARGET/release"
  for tool in chau7-optim chau7-md; do
    if [ ! -f "$OPTIM_OUT/$tool" ]; then
      echo "error: $tool was not built at $OPTIM_OUT" >&2
      exit 1
    fi
    cp "$OPTIM_OUT/$tool" "$APP/Contents/MacOS/$tool"
  done
elif [ "$CHANNEL" = "production" ]; then
  echo "error: the production bundle requires the shared Rust helper workspace" >&2
  exit 1
fi

# Remote control agent (services/chau7-remote), next to the app binary. The
# app copies it into its own state folder and starts it when Remote Control
# is enabled. Needs Go; set REQUIRE_REMOTE_AGENT=1 to fail without it (CI).
REMOTE_SRC="$ROOT/../../services/chau7-remote"
if command -v go >/dev/null 2>&1; then
  if [ "$BUILD_MODE" = "fast" ]; then
    (cd "$REMOTE_SRC" && CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" \
      -o "$APP/Contents/MacOS/chau7-remote" ./cmd/chau7-remote)
  else
    (cd "$REMOTE_SRC" && CGO_ENABLED=0 go build -trimpath \
      -o "$APP/Contents/MacOS/chau7-remote" ./cmd/chau7-remote)
  fi
elif [ "${REQUIRE_REMOTE_AGENT:-0}" = "1" ]; then
  echo "error: Go is required to build the remote control agent" >&2
  exit 1
else
  echo "warning: Go not found, the app is built without the remote control agent" >&2
fi

# API analytics proxy (services/chau7-proxy), next to the app binary.
# Chau7 Next starts it with its own ports, database and socket when "Enable
# API Analytics" is on. Needs Go; set REQUIRE_PROXY=1 to fail without it (CI).
PROXY_SRC="$ROOT/../../services/chau7-proxy"
if command -v go >/dev/null 2>&1; then
  if [ "$BUILD_MODE" = "fast" ]; then
    (cd "$PROXY_SRC" && CGO_ENABLED=0 go build -trimpath -ldflags "-s -w" \
      -o "$APP/Contents/MacOS/chau7-proxy" .)
  else
    (cd "$PROXY_SRC" && CGO_ENABLED=0 go build -trimpath \
      -o "$APP/Contents/MacOS/chau7-proxy" .)
  fi
elif [ "${REQUIRE_PROXY:-0}" = "1" ]; then
  echo "error: Go is required to build the API analytics proxy" >&2
  exit 1
else
  echo "warning: Go not found, the app is built without the API analytics proxy" >&2
fi

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>${APP_NAME}</string>
  <key>CFBundleIdentifier</key><string>${BUNDLE_IDENTIFIER}</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>${APP_NAME}</string>
  <key>CFBundleDisplayName</key><string>${APP_NAME}</string>
  <key>Chau7BuildChannel</key><string>${CHANNEL}</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${BUILD_NUMBER}</string>
  <key>${INFO_REVISION_KEY}</key><string>${SOURCE_REVISION}</string>
  <key>LSMinimumSystemVersion</key><string>${MIN_MACOS}</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>LSMultipleInstancesProhibited</key><true/>
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key><string>${BUNDLE_IDENTIFIER}</string>
      <key>CFBundleURLSchemes</key>
      <array><string>${URL_SCHEME}</string></array>
    </dict>
  </array>
  <key>NSUserNotificationUsageDescription</key><string>${APP_NAME} notifies you when a command finishes or an AI agent needs your attention.</string>
  <key>NSUserNotificationAlertStyle</key><string>alert</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
PLIST

# Ad-hoc signature so macOS runs it locally. Downloaded builds still carry the
# quarantine flag: see apps/chau7-next/README.md. The helpers next to the app
# binary are signed one by one first (--deep does not cover Contents/MacOS),
# then the app, which seals them.
SYMBOL_MAP=''
SYMBOL_UUID=''
SYMBOL_ARCH=''
if [ "$BUILD_MODE" = fast ]; then
  XCRUN="/usr/bin/xcrun"
  SYMBOL_NM="$("$XCRUN" --find nm)"
  SYMBOL_STRIP="$("$XCRUN" --find strip)"
  SYMBOL_DWARFDUMP="$("$XCRUN" --find dwarfdump)"
  for apple_tool in "$SYMBOL_NM" "$SYMBOL_STRIP" "$SYMBOL_DWARFDUMP"; do
    case "$apple_tool" in /*) ;; *) echo "error: non-absolute symbol tool path" >&2; exit 1 ;; esac
    [ -x "$apple_tool" ] || exit 1
  done
  SYMBOL_BINARY="$APP/Contents/MacOS/$APP_NAME"
  SYMBOL_UUID_ROWS="$("$SYMBOL_DWARFDUMP" --uuid "$SYMBOL_BINARY")"
  case "$TARGET" in
    aarch64-apple-darwin) SYMBOL_ARCH=arm64 ;;
    x86_64-apple-darwin) SYMBOL_ARCH=x86_64 ;;
    *) echo "error: unsupported symbol map architecture" >&2; exit 1 ;;
  esac
  SYMBOL_UUID="$(printf '%s\n' "$SYMBOL_UUID_ROWS" | sed -nE "s/^UUID: ([[:xdigit:]-]+) \\($SYMBOL_ARCH\\) .*/\\1/p")"
  if ! printf '%s\n' "$SYMBOL_UUID" | grep -E '^[[:xdigit:]]{8}(-[[:xdigit:]]{4}){3}-[[:xdigit:]]{12}$' >/dev/null; then
    echo "error: symbol map requires exactly one matching Mach-O UUID" >&2
    exit 1
  fi
  SYMBOL_MAP="$(cd "$OUT_DIR" && pwd -P)/$APP_NAME.symbols.txt"
  SYMBOL_STAGE="$(mktemp "$OUT_DIR/.symbols.XXXXXX")"
  if ! "$SYMBOL_NM" -n -U "$SYMBOL_BINARY" > "$SYMBOL_STAGE" \
    || ! grep -Eq '^[[:xdigit:]]+[[:space:]]+[tT][[:space:]]+.' "$SYMBOL_STAGE"; then
    rm -f "$SYMBOL_STAGE"
    echo "error: empty or invalid Rust symbol map" >&2
    exit 1
  fi
  mv "$SYMBOL_STAGE" "$SYMBOL_MAP"
  # Strip the copied Rust products only; compiler-cache artifacts and Go
  # runtime tables are unchanged. Signing and receipt hashing follow this.
  for rust_product in "$APP_NAME" chau7-next-mcp-bridge chau7-next-cli chau7-optim chau7-md; do
    if [ -f "$APP/Contents/MacOS/$rust_product" ]; then
      "$SYMBOL_STRIP" -S -x "$APP/Contents/MacOS/$rust_product"
    fi
  done
  if [ "$("$SYMBOL_DWARFDUMP" --uuid "$SYMBOL_BINARY")" != "$SYMBOL_UUID_ROWS" ]; then
    echo "error: stripping changed symbol map UUID" >&2
    exit 1
  fi
fi
for helper in "$APP/Contents/MacOS/"*; do
  [ "$(basename "$helper")" = "$APP_NAME" ] && continue
  codesign --force --sign - --timestamp=none "$helper"
  codesign --verify --strict --verbose=2 "$helper"
done
codesign --force --sign - --timestamp=none "$APP"
codesign --verify --strict --verbose=2 "$APP"

# Keep evidence beside the per-worktree build cache, outside the signed app.
# The hashes cover final post-sign bytes, so the bundle signature remains valid.
BUILD_METADATA_DIR="${BUILD_METADATA_DIR:-$OUT_DIR}"
case "$BUILD_METADATA_DIR" in
  /*) ;;
  *) BUILD_METADATA_DIR="$ROOT/$BUILD_METADATA_DIR" ;;
esac
mkdir -p "$BUILD_METADATA_DIR"
BUILD_METADATA_DIR="$(cd "$BUILD_METADATA_DIR" && pwd -P)"
APP_REAL_PATH="$(cd "$APP" && pwd -P)"
case "$BUILD_METADATA_DIR" in
  "$APP_REAL_PATH"|"$APP_REAL_PATH"/*)
    echo "error: build metadata must be outside the signed app bundle" >&2
    exit 1
    ;;
esac
BUILD_METADATA="$BUILD_METADATA_DIR/$METADATA_STEM-$TARGET-$BUILD_MODE.json"
MANIFEST_TMP="$(mktemp "$BUILD_METADATA_DIR/.$METADATA_STEM-$TARGET-$BUILD_MODE.XXXXXX")"
DSYM_STAGE=''
trap 'rm -f "$MANIFEST_TMP"; if [ -n "$DSYM_STAGE" ] && [ -d "$DSYM_STAGE" ]; then rm -rf "$DSYM_STAGE"; fi' EXIT

json_string() {
  local value="$1"
  local code control
  value=${value//\\/\\\\}
  value=${value//\"/\\\"}
  value=${value//$'\b'/\\b}
  value=${value//$'\f'/\\f}
  value=${value//$'\n'/\\n}
  value=${value//$'\r'/\\r}
  value=${value//$'\t'/\\t}
  # JSON has no literal representation for the other C0 control bytes. Reject
  # these rare compiler/version output bytes instead of writing invalid JSON.
  for code in 1 2 3 4 5 6 7 11 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31; do
    printf -v control '%b' "\\$(printf '%03o' "$code")"
    if [[ "$value" == *"$control"* ]]; then
      echo "error: compiler/build metadata contains an unsupported control character" >&2
      exit 1
    fi
  done
  printf '"%s"' "$value"
}

json_array() {
  local separator=""
  local argument
  printf '['
  for argument in "$@"; do
    printf '%s' "$separator"
    json_string "$argument"
    separator=', '
  done
  printf ']'
}

artifact_sha256() {
  local artifact="$1"
  local digest
  if [ -x "$artifact" ]; then
    digest="$(shasum -a 256 "$artifact" | awk '{print $1}')"
    case "$digest" in
      *[!0123456789abcdefABCDEF]*|'')
        echo "error: invalid SHA-256 output for $artifact" >&2
        exit 1
        ;;
    esac
    if [ "${#digest}" -ne 64 ]; then
      echo "error: incomplete SHA-256 output for $artifact" >&2
      exit 1
    fi
    printf '"%s"' "$digest"
  elif [ -e "$artifact" ]; then
    echo "error: packaged artifact is not executable: $artifact" >&2
    exit 1
  else
    printf 'null'
  fi
}

APP_BINARY="$APP/Contents/MacOS/$APP_NAME"
APP_SHA256="$(artifact_sha256 "$APP_BINARY")"
RUST_SYMBOLS_JSON=null
if [ -n "$SYMBOL_MAP" ]; then
  SYMBOL_SHA256="$(shasum -a 256 "$SYMBOL_MAP" | awk '{print $1}')"
  RUST_SYMBOLS_JSON="{\"path\":$(json_string "$SYMBOL_MAP"),\"uuid\":$(json_string "$SYMBOL_UUID"),\"architecture\":$(json_string "$SYMBOL_ARCH"),\"sha256\":$(json_string "$SYMBOL_SHA256"),\"format\":\"apple-nm\"}"
fi

# Diagnostic Rust symbols are emitted as a sidecar for the main app binary.
# Resolve Apple's tools through the active Xcode toolchain, never PATH.
RUST_DSYM_JSON='null'
if [ "$BUILD_MODE" = "diagnostic" ]; then
  XCRUN="/usr/bin/xcrun"
  if [ ! -x "$XCRUN" ]; then
    echo "error: diagnostic symbols require /usr/bin/xcrun" >&2
    exit 1
  fi
  DSYMUTIL="$("$XCRUN" --find dsymutil)"
  DWARFDUMP="$("$XCRUN" --find dwarfdump)"
  for apple_tool in "$DSYMUTIL" "$DWARFDUMP"; do
    case "$apple_tool" in
      /*) ;;
      *) echo "error: xcrun returned a non-absolute Apple tool path" >&2; exit 1 ;;
    esac
    if [ ! -x "$apple_tool" ]; then
      echo "error: diagnostic symbols require executable Apple tool: $apple_tool" >&2
      exit 1
    fi
  done

  APP_PARENT="$(cd "$(dirname "$APP")" && pwd -P)"
  DSYM_ROOT="$APP_PARENT/$(basename "$APP").dSYM"
  DSYM_STAGE="$(mktemp -d "$APP_PARENT/.$(basename "$APP").dSYM.XXXXXX")"
  DSYM_BUNDLE="$DSYM_STAGE/$(basename "$APP").dSYM"
  "$DSYMUTIL" -o "$DSYM_BUNDLE" "$APP_BINARY"
  DWARF_FILE="$DSYM_BUNDLE/Contents/Resources/DWARF/$APP_NAME"
  if [ ! -s "$DWARF_FILE" ]; then
    echo "error: dsymutil did not produce DWARF data for the main app binary" >&2
    exit 1
  fi

  APP_UUID_ROWS="$("$DWARFDUMP" --uuid "$APP_BINARY" | sed -nE 's/^UUID: ([[:xdigit:]]{8}-[[:xdigit:]]{4}-[[:xdigit:]]{4}-[[:xdigit:]]{4}-[[:xdigit:]]{12}) \(([^)]*)\) .*/\1 \2/p')"
  DWARF_UUID_ROWS="$("$DWARFDUMP" --uuid "$DWARF_FILE" | sed -nE 's/^UUID: ([[:xdigit:]]{8}-[[:xdigit:]]{4}-[[:xdigit:]]{4}-[[:xdigit:]]{4}-[[:xdigit:]]{12}) \(([^)]*)\) .*/\1 \2/p')"
  APP_UUID_COUNT="$(printf '%s\n' "$APP_UUID_ROWS" | awk 'NF { count++ } END { print count + 0 }')"
  DWARF_UUID_COUNT="$(printf '%s\n' "$DWARF_UUID_ROWS" | awk 'NF { count++ } END { print count + 0 }')"
  case "$TARGET" in
    aarch64-apple-darwin) EXPECTED_DSYM_ARCH=arm64 ;;
    x86_64-apple-darwin) EXPECTED_DSYM_ARCH=x86_64 ;;
    *) echo "error: unsupported diagnostic dSYM architecture for $TARGET" >&2; exit 1 ;;
  esac
  APP_UUID="$(printf '%s\n' "$APP_UUID_ROWS" | awk '{ print $1 }')"
  APP_ARCH="$(printf '%s\n' "$APP_UUID_ROWS" | awk '{ print $2 }')"
  DWARF_UUID="$(printf '%s\n' "$DWARF_UUID_ROWS" | awk '{ print $1 }')"
  DWARF_ARCH="$(printf '%s\n' "$DWARF_UUID_ROWS" | awk '{ print $2 }')"
  if [ "$APP_UUID_COUNT" -ne 1 ] || [ "$DWARF_UUID_COUNT" -ne 1 ] \
    || [ "$APP_UUID_ROWS" != "$DWARF_UUID_ROWS" ] \
    || [ "$APP_ARCH" != "$EXPECTED_DSYM_ARCH" ] \
    || [ "$DWARF_UUID" != "$APP_UUID" ] || [ "$DWARF_ARCH" != "$APP_ARCH" ]; then
    echo "error: diagnostic dSYM UUID/architecture does not match the signed app binary" >&2
    exit 1
  fi
  DWARF_SIZE_BYTES="$(wc -c < "$DWARF_FILE" | tr -d '[:space:]')"
  DWARF_SHA256="$(shasum -a 256 "$DWARF_FILE" | awk '{ print $1 }')"
  case "$DWARF_SHA256" in
    *[!0123456789abcdefABCDEF]*|'')
      echo "error: invalid dSYM SHA-256 output for the main app binary" >&2
      exit 1
      ;;
  esac
  if [ "$(printf '%s' "$DWARF_SHA256" | wc -c | tr -d '[:space:]')" -ne 64 ]; then
    echo "error: incomplete dSYM SHA-256 output for the main app binary" >&2
    exit 1
  fi
  case "$DWARF_SIZE_BYTES" in
    *[!0123456789]*|'')
      echo "error: invalid dSYM DWARF size for the main app binary" >&2
      exit 1
      ;;
  esac

  if [ -e "$DSYM_ROOT" ] || [ -L "$DSYM_ROOT" ]; then
    rm -rf "$DSYM_ROOT"
  fi
  mv "$DSYM_BUNDLE" "$DSYM_ROOT"
  rmdir "$DSYM_STAGE"
  DSYM_STAGE=''
  RUST_DSYM_JSON="{\"path\":$(json_string "$DSYM_ROOT"),\"binary\":$(json_string "$APP_BINARY"),\"uuid\":$(json_string "$APP_UUID"),\"architecture\":$(json_string "$APP_ARCH"),\"dwarfSizeBytes\":$DWARF_SIZE_BYTES,\"dwarfSha256\":$(json_string "$DWARF_SHA256"),\"dsymutilPath\":$(json_string "$DSYMUTIL"),\"dwarfdumpPath\":$(json_string "$DWARFDUMP")}"
fi

BRIDGE_SHA256="$(artifact_sha256 "$APP/Contents/MacOS/chau7-next-mcp-bridge")"
CLI_SHA256="$(artifact_sha256 "$APP/Contents/MacOS/chau7-next-cli")"
OPTIM_SHA256="$(artifact_sha256 "$APP/Contents/MacOS/chau7-optim")"
MARKDOWN_SHA256="$(artifact_sha256 "$APP/Contents/MacOS/chau7-md")"
REMOTE_SHA256="$(artifact_sha256 "$APP/Contents/MacOS/chau7-remote")"
PROXY_SHA256="$(artifact_sha256 "$APP/Contents/MacOS/chau7-proxy")"
RUSTC_VERSION="$(rustc --version)"
CARGO_VERSION="$(cargo --version)"
if [ -d "$OPTIM_DIR" ]; then
  HELPER_RUSTC_VERSION="$(cd "$OPTIM_DIR" && rustc --version)"
  HELPER_CARGO_VERSION="$(cd "$OPTIM_DIR" && cargo --version)"
else
  HELPER_RUSTC_VERSION="unavailable"
  HELPER_CARGO_VERSION="unavailable"
fi
FINAL_SOURCE_REVISION="$(git -C "$ROOT" rev-parse HEAD)"
if [ "$FINAL_SOURCE_REVISION" != "$SOURCE_REVISION" ]; then
  echo "error: source revision changed during the package build" >&2
  exit 1
fi
if [ "$SOURCE_DIRTY_BEFORE_JSON" = false ] \
  && [ -z "$(git -C "$ROOT" status --porcelain --untracked-files=all)" ]; then
  SOURCE_DIRTY_JSON=false
else
  SOURCE_DIRTY_JSON=true
fi
if command -v go >/dev/null 2>&1; then
  GO_VERSION="$(go version)"
  if [ "$BUILD_MODE" = "fast" ]; then
    GO_LDFLAGS_JSON='["-s", "-w"]'
  else
    GO_LDFLAGS_JSON='[]'
  fi
else
  GO_VERSION="unavailable"
  GO_LDFLAGS_JSON='[]'
fi
CLANG_VERSION="$(clang --version | sed -n '1p')"
case "${CARGO_INCREMENTAL:-$CARGO_PROFILE_RELEASE_INCREMENTAL}" in
  1|true) INCREMENTAL_JSON=true ;;
  0|false) INCREMENTAL_JSON=false ;;
  *) echo "error: invalid effective CARGO_INCREMENTAL value" >&2; exit 1 ;;
esac
cat > "$MANIFEST_TMP" <<JSON
{
  "schemaVersion": 1,
  "buildMode": $(json_string "$BUILD_MODE"),
  "channel": $(json_string "$CHANNEL"),
  "target": $(json_string "$TARGET"),
  "minimumMacOS": $(json_string "$MIN_MACOS"),
  "version": $(json_string "$VERSION"),
  "releaseVersion": $(json_string "$RELEASE_VERSION"),
  "cargoPackageVersion": $(json_string "$CARGO_PACKAGE_VERSION"),
  "buildNumber": $(json_string "$BUILD_NUMBER"),
  "sourceRevision": $(json_string "$SOURCE_REVISION"),
  "sourceDirty": $SOURCE_DIRTY_JSON,
  "bundleIdentifier": $(json_string "$BUNDLE_IDENTIFIER"),
  "bundlePath": $(json_string "$(basename "$APP")"),
  "appExecutable": $(json_string "$APP_NAME"),
  "cargoFeatures": $(if [ "${#APP_CARGO_FEATURES[@]}" -gt 0 ]; then json_array "${APP_CARGO_FEATURES[@]}"; else printf '[]'; fi),
  "appSignatureVerified": true,
  "cargoCommands": {
    "app": $(json_array "${APP_CARGO_COMMAND[@]}"),
    "sharedHelpers": $(if [ "${#HELPER_CARGO_COMMAND[@]}" -gt 0 ]; then json_array "${HELPER_CARGO_COMMAND[@]}"; else printf 'null'; fi)
  },
  "cargoBuildJobsEnv": $(json_string "${CARGO_BUILD_JOBS:-unset}"),
  "goBuild": {
    "trimPath": true,
    "ldflags": $GO_LDFLAGS_JSON
  },
  "profile": {
    "optLevel": 3,
    "codegenUnits": 64,
    "lto": "off",
    "incremental": $INCREMENTAL_JSON,
    "debugLevel": $CARGO_PROFILE_RELEASE_DEBUG,
    "strip": $(json_string "$CARGO_PROFILE_RELEASE_STRIP"),
    "buildOverrideDebug": $(json_string "${CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_DEBUG:-default}"),
    "buildOverrideStrip": $(json_string "$CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP"),
    "cargoVerbose": $(json_string "${CARGO_BUILD_VERBOSE:-0}")
  },
  "compilers": {
    "rustc": $(json_string "$RUSTC_VERSION"),
    "cargo": $(json_string "$CARGO_VERSION"),
    "helperRustc": $(json_string "$HELPER_RUSTC_VERSION"),
    "helperCargo": $(json_string "$HELPER_CARGO_VERSION"),
    "go": $(json_string "$GO_VERSION"),
    "clang": $(json_string "$CLANG_VERSION")
  },
  "rustDsym": $RUST_DSYM_JSON,
  "rustSymbols": $RUST_SYMBOLS_JSON,
  "artifacts": {
    $(json_string "$APP_NAME"): {"path": $(json_string "Contents/MacOS/$APP_NAME"), "sha256": $APP_SHA256},
    "chau7-next-mcp-bridge": {"path": "Contents/MacOS/chau7-next-mcp-bridge", "sha256": $BRIDGE_SHA256},
    "chau7-next-cli": {"path": "Contents/MacOS/chau7-next-cli", "sha256": $CLI_SHA256},
    "chau7-optim": {"path": "Contents/MacOS/chau7-optim", "sha256": $OPTIM_SHA256},
    "chau7-md": {"path": "Contents/MacOS/chau7-md", "sha256": $MARKDOWN_SHA256},
    "chau7-remote": {"path": "Contents/MacOS/chau7-remote", "sha256": $REMOTE_SHA256},
    "chau7-proxy": {"path": "Contents/MacOS/chau7-proxy", "sha256": $PROXY_SHA256}
  }
}
JSON
mv -f "$MANIFEST_TMP" "$BUILD_METADATA"
echo "Build evidence: $BUILD_METADATA"
echo "Built: $APP"
