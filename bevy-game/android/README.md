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

## Renderer backend selection (v0.3.4)

Android was Vulkan-only before v0.3.4 (Bevy/wgpu does not
compile the GLES backend in by default), which black-screened
old GPUs such as the Galaxy S10+ (Mali-G76, Vulkan 1.1). The
APK now also compiles the GLES backend (`bevy_render/gles` in
`Cargo.toml`). At startup `main.rs` probes the Vulkan adapter:
modern phones keep the Vulkan profile (GL as automatic
fallback), while Bifrost Mali (G51/G52/G71/G72/G76, driver
< r48), Adreno <= 640, storage-buffer-starved adapters, or
devices with no Vulkan adapter run the GLES 3.0 downlevel
profile (`downlevel_webgl2_defaults` limits, no optional
features -- the same path as the WebGL2 build). The chosen
profile is logged as `grip-zero: render profile ...` (logcat).
`GripZeroLauncherActivity` shows a Korean unsupported-device
message on pre-GLES-3.0 hardware instead of a black screen.
