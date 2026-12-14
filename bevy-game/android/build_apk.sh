#!/usr/bin/env bash
# Reproducible GRIP ZERO Android APK build (arm64-v8a, NativeActivity,
# debug-signed for itch.io sideload). No Gradle needed.
#
# Requirements: cargo-ndk, Rust target aarch64-linux-android, Android SDK
# (platform 35 + build-tools) and NDK. Override locations with
# ANDROID_HOME / ANDROID_NDK_HOME / BUILD_TOOLS_VERSION.
set -euo pipefail
cd "$(dirname "$0")/.."   # bevy-game/

ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
BUILD_TOOLS_VERSION="${BUILD_TOOLS_VERSION:-35.0.1}"
BT="$ANDROID_HOME/build-tools/$BUILD_TOOLS_VERSION"
ANDROID_JAR="$ANDROID_HOME/platforms/android-35/android.jar"
OUT="${1:-$PWD/GRIP-ZERO-android.apk}"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}"

echo "==> cargo ndk build (arm64-v8a, release)"
# --platform 26 matches minSdkVersion and is required for libaaudio
# (cpal/rodio audio backend); the cargo-ndk default platform has no
# libaaudio to link against.
cargo ndk -t arm64-v8a --platform 26 build --release --lib
SO="target/aarch64-linux-android/release/libgrip_zero_bevy.so"
ls -lh "$SO"

echo "==> aapt2 link"
mkdir -p "$STAGE/res/mipmap-xxxhdpi-v4"
cp ios/GripZero/Assets.xcassets/AppIcon.appiconset/icon-1024.png \
   "$STAGE/res/mipmap-xxxhdpi-v4/ic_launcher.png"
"$BT/aapt2" compile --dir "$STAGE/res" -o "$STAGE/res.zip"
"$BT/aapt2" link -o "$STAGE/base.apk" -I "$ANDROID_JAR" \
  --manifest android/AndroidManifest.xml "$STAGE/res.zip"

echo "==> compile immersive-fullscreen activity (javac + d8)"
# GripZeroActivity extends NativeActivity and hides the system bars
# (transient swipe-to-reveal); everything else stays native.
mkdir -p "$STAGE/classes"
javac -source 17 -target 17 -cp "$ANDROID_JAR" -d "$STAGE/classes" \
  android/java/com/easternkite/gripzero/GripZeroActivity.java \
  android/java/com/easternkite/gripzero/GripZeroLauncherActivity.java
"$BT/d8" --lib "$ANDROID_JAR" --output "$STAGE" \
  "$STAGE/classes/com/easternkite/gripzero/GripZeroActivity.class" \
  "$STAGE/classes/com/easternkite/gripzero/GripZeroLauncherActivity.class"

echo "==> add native lib + assets"
mkdir -p "$STAGE/lib/arm64-v8a" "$STAGE/assets"
cp "$SO" "$STAGE/lib/arm64-v8a/"
# Game assets; truck.glb is unused by the runtime, keep the APK lean.
rsync -a --exclude 'models/truck.glb' assets/ "$STAGE/assets/"
(cd "$STAGE" && zip -q -r base.apk lib assets classes.dex)

echo "==> zipalign + sign (debug key)"
"$BT/zipalign" -f 4 "$STAGE/base.apk" "$STAGE/aligned.apk"
KEYSTORE="$HOME/.android/debug.keystore"
if [ ! -f "$KEYSTORE" ]; then
  mkdir -p "$HOME/.android"
  keytool -genkeypair -keystore "$KEYSTORE" -storepass android -keypass android \
    -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=Android Debug,O=Android,C=US"
fi
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-pass pass:android \
  --key-pass pass:android --out "$OUT" "$STAGE/aligned.apk"
"$BT/apksigner" verify "$OUT"
ls -lh "$OUT"
echo "APK: $OUT"
