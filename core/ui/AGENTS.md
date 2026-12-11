# `:core:ui` shared UI contracts module

Read the project map in [../../AGENTS.md](../../AGENTS.md) first; this file is the landmark for this module only.

## Role

Shared Navigation 3 `@Serializable` routes, platform-backed stage mastery & star progress persistence (`StageProgressStore`), pure Compose Foundation cockpit vector icons (`GripZeroIcons`), and `UiKoinModule` across `android`, `ios`, `desktop`, and `wasm`.

## Entry points

- `src/commonMain/kotlin/run/thespot/gripzero/ui/Routes.kt` — `StageSelectRoute`, `DrivingStageRoute`, and `UiKoinModule`.
- `src/commonMain/kotlin/run/thespot/gripzero/ui/StageProgressStore.kt` — `StageRecord`, `StageProgressStore`, and `expect`/`actual` persistence bridge.
- `src/commonMain/kotlin/run/thespot/gripzero/ui/GripZeroIcons.kt` — Pure Compose vector icons (no Material icon dependency).
- `src/androidMain/`, `src/iosMain/`, `src/jvmMain/`, `src/wasmJsMain/` — Platform persistence adapters.

## Dependencies

- Depends on: `:core:physics`, `weft-core`, `weft-navigation`, Compose UI/Foundation/Runtime, Koin Annotations, `kotlinx-serialization-json`.
- Depended on by: `:composeApp`, `:feature:home`, `:feature:drive`.

## Rules

- Keep `ImageVector` definitions in pure `androidx.compose.ui.graphics.vector` without Material icon libraries.
- Stay inside the required Weft stack and direct-dependency allowlist.
- Keep all four target source sets (`android`, `ios`, `desktop`, `wasm`) intact and documented here.

## Verification

- `./gradlew :core:ui:check`
