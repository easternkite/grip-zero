# `:feature:drive` 3D driving cockpit module

Read the project map in [../../AGENTS.md](../../AGENTS.md) first; this file is the landmark for this module only.

## Role

Interactive 3D driving stage screen (`DriveNavEntry` -> `DrivingStageRoute`), hosting `WeftGameView` with multi-touch & keyboard steering wheel, Auto/Manual/Neutral gear shifter, accelerator/brake pedals, live telemetry HUD, and 1-3 star / accident diagnosis dialogs across `android`, `ios`, `desktop`, and `wasm`.

## Entry points

- `src/commonMain/kotlin/run/thespot/gripzero/feature/drive/DriveFeature.kt` — `DriveKoinModule` and `DriveNavEntry` (`@Factory(binds = [WeftNavEntry::class])`).
- `src/commonMain/kotlin/run/thespot/gripzero/feature/drive/DrivingStageScreen.kt` — Full-bleed `WeftGameView`, keyboard listener, top telemetry strip, and briefing/pause/result dialogs.
- `src/commonMain/kotlin/run/thespot/gripzero/feature/drive/CockpitControls.kt` — `SteeringWheelControl`, `TransmissionConsole`, and `PedalRack`.
- `src/androidMain/`, `src/iosMain/`, `src/jvmMain/`, `src/wasmJsMain/` — Platform target source-set anchors.

## Dependencies

- Depends on: `:core:physics`, `:core:engine`, `:core:ui`, `weft-core`, `weft-navigation`, `weft-designsystem-montage`, Koin Annotations, Compose.
- Depended on by: `:composeApp`.

## Rules

- Compose HUD overlays strictly with `Weft*` components and `LocalWeftTheme` tokens.
- Keep `rememberWeftGameController()` and `WeftGameView` as the single game surface boundary.
- Provide `@Preview @Composable` coverage for every concrete composable.
- Keep all four target source sets (`android`, `ios`, `desktop`, `wasm`) intact and documented here.

## Verification

- `./gradlew :feature:drive:check`
