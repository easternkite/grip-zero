# Weft project manifest

project: grip-zero
profile: cmp-client-only
generator_version: 0.3.0
ui_sharing: compose
backend: none
targets: android, ios, desktop, wasm
module_layout: top-level-core-feature
module_agents: hierarchical-per-module
auth_flow: oauth2-authorization-code-pkce
app_stack: weft-standard
networking: ktor-client-ktorfit-kotlinx-serialization
design_system: montage
dependency_injection: koin-annotations
navigation: nav3-koin-getall
gradle_structure: multi-project-with-build-logic
dependency_policy: required-stack-and-strict-allowlist
ios_implementation: kotlin-first
toolchain_status: verified-tuple-2026-12-11

## Toolchain tuple (reviewed 2026-12-11)

- Kotlin: `2.5.0`
- Gradle: `9.7.0`
- Android Gradle Plugin: `9.3.1` (`com.android.kotlin.multiplatform.library` + `com.android.application`)
- Compose Multiplatform: `1.12.1`
- KSP: `2.3.15`
- Ktorfit: `2.7.2`
- Ktor: `3.6.2` (`ktor-client-okhttp` on Android, `ktor-client-darwin` on iOS, `ktor-client-cio` on Desktop JVM, `ktor-client-js` on Web Wasm)
- Koin: `4.2.2` + Koin Compiler Plugin `1.3.0-Beta1`
- Navigation 3: `1.2.0` + `lifecycle-viewmodel-navigation3:2.11.0-rc01`
- Weft: `weft-bom:2026.12.11` (`0.9.1`), design system `:weft-designsystem:montage` (`minSdk = 26`, iOS `16.1`)

## Local Persistence & Client-Only Architecture

- `backend: none` means GRIP ZERO runs offline with deterministic physics, stage catalog, and local progress persistence (`SharedPreferences` on Android, `NSUserDefaults` on iOS, `~/.grip-zero/progress.json` on Desktop JVM, `window.localStorage` on Web Wasm).
- `:core:network` provides the required Ktor/Ktorfit/Kotlin Serialization telemetry and stage-challenge schema contract across all four targets without requiring a live backend server.
- Swift usage in `iosApp/` is strictly limited to `iOSApp.swift` and `ContentView.swift` forwarding to Kotlin `ComposeUIViewController`.

## Targets

- **Android** (`android`): source set `androidMain`, app module `androidApp`, entry points: `androidApp/src/main/AndroidManifest.xml`, `androidApp/src/main/kotlin`.
- **iOS** (`ios`): source set `iosMain`, app module `iosApp`, entry points: `iosApp/iosApp/iOSApp.swift`.
- **Desktop JVM** (`desktop`): source set `jvmMain`, app module `desktopApp`, entry points: `desktopApp/build.gradle.kts`, `desktopApp/src/jvmMain/kotlin`.
- **Web Wasm** (`wasm`): source set `wasmJsMain`, app module `webApp`, entry points: `webApp/src/wasmJsMain/resources/index.html`, `webApp/src/wasmJsMain/kotlin`.

## Modules

- `build-logic`: Included Gradle build for versioned app convention plugins, Ktorfit/KSP, Koin Compiler Plugin, and shared build checks.
- `androidApp`: Android application entry, Activity, manifest, variants, R8 release rules, adaptive launcher icons, and CC0 3D model assets; depends on `composeApp`.
- `iosApp`: Xcode project and minimal Swift bootstrap into Kotlin, AppIcon asset catalog, and CC0 3D model assets; product UI and lifecycle behavior stay in `composeApp`.
- `desktopApp`: Desktop JVM entry point: Compose for Desktop window host, application main class, window icon, and CC0 3D model resources; depends on `composeApp`.
- `webApp`: Web Wasm entry point: browser host page, `ComposeViewport` bootstrap, web icons, and CC0 3D model resources; depends on `composeApp`.
- `composeApp`: Shared Compose root, Koin `@KoinApplication` + `AppWeftModule`, `MontageDesignSystem` (`darkTheme = true`), `GripZeroGame`, `WeftNavHost`, and `AppGraphSmokeTest`.
- `core/network`: Shared Kotlin network contracts using Ktor and Ktorfit, with platform HTTP engines.
- `core/physics`: Pure KMP vehicle dynamics engine (load transfer, Kamm friction circle, FWD/RWD/AWD drivetrain, Auto/Manual + Neutral transmission, understeer/oversteer/lockup, 6 extreme stages, and 1-3 star evaluator).
- `core/engine`: Cross-platform 3D perspective renderer implementing Weft's `WeftGameEngine` / `WeftGamePlugin` contract (`GripZeroGame`).
- `core/ui`: Shared Navigation 3 `NavKey` routes, platform stage-progress persistence, and pure Compose Foundation cockpit icons.
- `feature/home`: Stage selection hub with vehicle/drivetrain filters, star mastery summary, and driving recovery technique guide.
- `feature/drive`: Full-bleed 3D driving screen with steering wheel, Auto/Manual/Neutral gear shifter, accelerator/brake pedals, keyboard controls, and 1-3 star / accident diagnosis dialogs.
