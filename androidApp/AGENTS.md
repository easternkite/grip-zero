# `:androidApp` android-application module

Read the project map in [../AGENTS.md](../AGENTS.md) first; this file is the landmark for this module only.

## Role

Android application entry (`android` target), edge-to-edge Activity, manifest, adaptive launcher icons, R8 release rules, and CC0 3D model assets; depends on `composeApp`.

## Entry points

- `src/main/kotlin/run/thespot/gripzero/android/MainActivity.kt` — `enableEdgeToEdge()`, `AndroidProgressStorage` context wiring, `startGripZeroApp()`, and `setContent { App(weft) }`.
- `src/main/AndroidManifest.xml` — Launcher activity and adaptive `@mipmap/ic_launcher` icon wiring.
- `proguard-rules.pro` — Release R8 keep rules for Navigation 3 `@Serializable` routes, Ktorfit, and Koin.
- `src/main/assets/models/` — Kenney `car-kit` CC0 `.glb` files and `CREDITS.md`.

## Dependencies

- Depends on: `:composeApp`, `weft-core`, `androidx.activity:activity-compose`.
- Depended on by: nothing; this module is a product entry point.

## Rules

- Stay inside the required Weft stack and the direct-dependency allowlist in `harness/dependency-policy.json`.
- Give every concrete `@Composable` a deterministic `@Preview`; `verifyWeftPlugins` fails without it.
- Never declare two unqualified definitions of one shared type (`WeftContribution`, `WeftNavEntry`).

## Verification

- `./gradlew :androidApp:check :androidApp:assembleDebug :androidApp:assembleRelease`
