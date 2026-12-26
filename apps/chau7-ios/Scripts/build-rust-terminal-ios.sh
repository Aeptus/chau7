#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
IOS_APP_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
RUST_WORKSPACE_DIR="$(cd "$IOS_APP_DIR/../../crates" && pwd)"
CRATE_MANIFEST="$RUST_WORKSPACE_DIR/chau7_terminal/Cargo.toml"
# Rustup resolves rust-toolchain.toml from the working directory, not
# --manifest-path. Match macOS/CI for both target checks and compilation.
cd "$RUST_WORKSPACE_DIR"

deployment_target="${IPHONEOS_DEPLOYMENT_TARGET:-20.0}"
platform="${PLATFORM_NAME:-iphonesimulator}"
configuration="${CONFIGURATION:-Debug}"
case "$platform" in
    iphoneos)
        targets=(aarch64-apple-ios)
        slices=arm64
        ;;
    iphonesimulator)
        # Xcode has applied ONLY_ACTIVE_ARCH. Standalone builds default to both.
        read -r -a archs <<< "${ARCHS:-arm64 x86_64}"
        arm=0
        intel=0
        for arch in "${archs[@]}"; do
            case "$arch" in
                arm64) arm=1 ;;
                x86_64) intel=1 ;;
                *) echo "Unsupported iOS simulator architecture: $arch" >&2; exit 1 ;;
            esac
        done
        targets=()
        slices=""
        if ((arm)); then
            targets+=(aarch64-apple-ios-sim)
            slices=arm64
        fi
        if ((intel)); then
            targets+=(x86_64-apple-ios)
            slices="${slices:+arm64_}x86_64"
        fi
        [[ -n "$slices" ]] || { echo "Empty simulator architectures" >&2; exit 1; }
        ;;
    *) echo "Unsupported PLATFORM_NAME for Rust terminal build: $platform" >&2; exit 1 ;;
esac

# Xcode declares the actual archive as its output and links that exact directory.
standalone="$IOS_APP_DIR/BuildArtifacts/rust/lib/$platform/$configuration/$deployment_target/$slices"
archive="${SCRIPT_OUTPUT_FILE_0:-$standalone/libchau7_terminal.a}"
output_dir="$(dirname "$archive")"
export CARGO_TARGET_DIR="$output_dir/target"

# CFFIXED_USER_HOME can make Xcode change HOME while the installed Rust
# toolchain remains in CARGO_HOME. Resolve that toolchain before PATH wrappers.
cargo_tool_home="${CARGO_HOME:-$HOME/.cargo}"
export PATH="$cargo_tool_home/bin:$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:${PATH:-/usr/bin:/bin:/usr/sbin:/sbin}"
export IPHONEOS_DEPLOYMENT_TARGET="$deployment_target"

find_tool() {
    local tool_name="$1"
    local direct_path="${2:-}"
    if [[ -n "$direct_path" && -x "$direct_path" ]]; then
        printf '%s\n' "$direct_path"
        return 0
    fi
    if command -v "$tool_name" >/dev/null 2>&1; then
        command -v "$tool_name"
        return 0
    fi
    return 1
}

CARGO_BIN="$(find_tool cargo "$cargo_tool_home/bin/cargo")" || {
    echo "cargo not found. Install Rust and ensure cargo is available to Xcode build scripts." >&2
    echo "Expected locations checked: $cargo_tool_home/bin/cargo, PATH=$PATH" >&2
    exit 1
}

RUSTUP_BIN="$(find_tool rustup "$cargo_tool_home/bin/rustup")" || {
    echo "rustup not found. Install Rustup so the build script can verify iOS targets." >&2
    echo "Expected locations checked: $cargo_tool_home/bin/rustup, PATH=$PATH" >&2
    exit 1
}

mkdir -p "$output_dir"
build_mode=debug
# Swift calls the C ABI directly. The header parity gate runs separately.
# Respect CARGO_NET_OFFLINE when CI has already fetched the locked graph.
cargo_flags=(build --locked --no-default-features --manifest-path "$CRATE_MANIFEST" --lib)
if [[ "$configuration" == Release ]]; then
    build_mode=release
    cargo_flags+=(--release)
fi

build_target() {
    local target="$1"
    local rustflags_env=""
    local min_version_flag=""

    case "$target" in
        aarch64-apple-ios)
            rustflags_env="CARGO_TARGET_AARCH64_APPLE_IOS_RUSTFLAGS"
            min_version_flag="-miphoneos-version-min=$deployment_target"
            ;;
        aarch64-apple-ios-sim)
            rustflags_env="CARGO_TARGET_AARCH64_APPLE_IOS_SIM_RUSTFLAGS"
            min_version_flag="-mios-simulator-version-min=$deployment_target"
            ;;
        x86_64-apple-ios)
            rustflags_env="CARGO_TARGET_X86_64_APPLE_IOS_RUSTFLAGS"
            min_version_flag="-mios-simulator-version-min=$deployment_target"
            ;;
    esac

    if [[ -n "$rustflags_env" && -n "$min_version_flag" ]]; then
        local current_rustflags="${!rustflags_env:-}"
        if [[ "$current_rustflags" != *"$min_version_flag"* ]]; then
            printf -v "$rustflags_env" '%s%s-C link-arg=%s' \
                "$current_rustflags" \
                "${current_rustflags:+ }" \
                "$min_version_flag"
            export "${rustflags_env}=${!rustflags_env}"
        fi
    fi

    "$CARGO_BIN" "${cargo_flags[@]}" --target "$target"
}

libraries=()
installed="$("$RUSTUP_BIN" target list --installed)"
for target in "${targets[@]}"; do
    if ! grep -Fxq "$target" <<< "$installed"; then
        echo "Missing Rust target $target. Install it with: rustup target add $target" >&2
        exit 1
    fi
    # CI restores only exact source/toolchain hits. Reuse thin simulator
    # archives independently so a native build can consume a universal cache.
    slice=arm64
    if [[ "$target" == x86_64-apple-ios ]]; then slice=x86_64; fi
    cached="${CHAU7_IOS_ARCHIVES:-}/${SDK_NAME:-}/$deployment_target/$target.a"
    if [[ -n "${CHAU7_IOS_ARCHIVES:-}" && -n "${SDK_NAME:-}" &&
          "$platform" == iphonesimulator && "$configuration" == Debug &&
          -z "${RUSTFLAGS:-}${CARGO_ENCODED_RUSTFLAGS:-}" &&
          -z "${CARGO_TARGET_AARCH64_APPLE_IOS_SIM_RUSTFLAGS:-}${CARGO_TARGET_X86_64_APPLE_IOS_RUSTFLAGS:-}" &&
          -s "$cached" ]] && lipo "$cached" -verify_arch "$slice"; then
        libraries+=("$cached")
        continue
    fi
    build_target "$target"
    libraries+=("$CARGO_TARGET_DIR/$target/$build_mode/libchau7_terminal.a")
done

# Publish on the output filesystem, preserving a previous archive on failure.
temporary="$(mktemp "$output_dir/.libchau7_terminal.XXXXXX")"
trap 'rm -f "$temporary"' EXIT
if [[ "$platform" == iphoneos ]]; then
    cp "${libraries[0]}" "$temporary"
else
    lipo -create "${libraries[@]}" -output "$temporary"
fi
[[ -s "$temporary" ]] || { echo "Empty Rust archive" >&2; exit 1; }
if [[ ! -f "$archive" ]] || ! cmp -s "$temporary" "$archive"; then
    mv -f "$temporary" "$archive"
fi
