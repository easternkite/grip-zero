#!/usr/bin/env bash
# Build the Bevy game binary with Cargo and place it where Xcode expects the
# app executable ($TARGET_BUILD_DIR/$EXECUTABLE_PATH). This is the current
# Bevy iOS route (examples/mobile): rustc links the iOS executable directly,
# no staticlib / C trampoline.
set -euo pipefail

export PATH="$PATH:$HOME/.cargo/bin"

# Xcode puts its toolchain first on PATH, which breaks rustc linking
# ("ld: library 'System' not found"). Drop that entry, as in Bevy's example.
XCODE_TOOLCHAIN_BIN="/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/bin"
PATH="$(printf '%s' "$PATH" | tr ':' '\n' | grep -vx "$XCODE_TOOLCHAIN_BIN" | paste -sd: -)"
export PATH

# bevy-game/ is one level above this script (bevy-game/ios/build_rust.sh).
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GAME_DIR="$(dirname "$SCRIPT_DIR")"

# Reuse the normal Cargo target dir so `cargo build` and Xcode share artifacts.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$GAME_DIR/target}"
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-16.0}"

CONFIGURATION="${CONFIGURATION:-Release}"
if [ "$CONFIGURATION" = "Release" ]; then
    PROFILE="release"
    RELFLAG="--release"
else
    PROFILE="debug"
    RELFLAG=""
fi

# When run outside Xcode (manual proof builds), default to a device build.
ARCHS="${ARCHS:-arm64}"
PLATFORM_NAME="${PLATFORM_NAME:-iphoneos}"

EXECUTABLES=""
for arch in $ARCHS; do
    case "$arch" in
        arm64)
            if [ "$PLATFORM_NAME" = "iphonesimulator" ]; then
                TARGET="aarch64-apple-ios-sim"   # Apple Silicon simulator
            else
                TARGET="aarch64-apple-ios"       # iPhone / iPad device
            fi
            ;;
        x86_64)
            TARGET="x86_64-apple-ios"            # Intel simulator
            export CFLAGS_x86_64_apple_ios="-target x86_64-apple-ios${IPHONEOS_DEPLOYMENT_TARGET}-simulator"
            ;;
        *)
            echo "error: unsupported ARCHS entry '$arch'" >&2
            exit 1
            ;;
    esac

    if ! rustup target list --installed 2>/dev/null | grep -qx "$TARGET"; then
        echo "error: Rust target $TARGET is not installed. Run: rustup target add $TARGET" >&2
        exit 1
    fi

    # shellcheck disable=SC2086
    cargo build $RELFLAG --manifest-path "$GAME_DIR/Cargo.toml" \
        --target "$TARGET" --bin grip_zero_bevy
    EXECUTABLES="$EXECUTABLES $CARGO_TARGET_DIR/$TARGET/$PROFILE/grip_zero_bevy"
done

if [ -n "${TARGET_BUILD_DIR:-}" ] && [ -n "${EXECUTABLE_PATH:-}" ]; then
    mkdir -p "$TARGET_BUILD_DIR/$(dirname "$EXECUTABLE_PATH")"
    # shellcheck disable=SC2086
    lipo -create -output "$TARGET_BUILD_DIR/$EXECUTABLE_PATH" $EXECUTABLES
    chmod +x "$TARGET_BUILD_DIR/$EXECUTABLE_PATH"
    echo "Installed Rust executable at $TARGET_BUILD_DIR/$EXECUTABLE_PATH"
else
    echo "Built:$EXECUTABLES (no TARGET_BUILD_DIR/EXECUTABLE_PATH, nothing copied)"
fi
