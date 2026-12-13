# GRIP ZERO Android build

`./android/build_apk.sh [output.apk]` builds the arm64-v8a APK
(NativeActivity, debug-signed) from `bevy-game/`:

1. `cargo ndk -t arm64-v8a build --release --lib` — the crate is a
   `cdylib` and `#[bevy_main]` exports `android_main`
   (`android-native-activity` Bevy feature, see `Cargo.toml`).
   `android/java/.../GripZeroActivity.java` (a `NativeActivity`
   subclass) is compiled with `javac` + `d8` into `classes.dex`; it
   enables immersive fullscreen (status/navigation bars hidden,
   transient swipe-to-reveal via `WindowInsetsController` on API 30+,
   immersive-sticky flags on API 26-29).
2. `aapt2` links `android/AndroidManifest.xml`
   (package `com.easternkite.gripzero`, landscape, minSdk 26, immersive fullscreen).
3. `libgrip_zero_bevy.so` + `assets/` (minus unused `truck.glb`) are
   zipped in; Bevy reads assets from the APK via `AndroidAssetReader`.
4. `zipalign` + `apksigner` with the local debug keystore.

Requirements: cargo-ndk, `aarch64-linux-android` Rust target, Android
SDK platform 35 + build-tools + NDK (`ANDROID_HOME` defaults to
`~/Library/Android/sdk`).
