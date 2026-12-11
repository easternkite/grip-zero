# `:feature:home` stage hub module

Read the project map in [../../AGENTS.md](../../AGENTS.md) first; this file is the landmark for this module only.

## Role

Stage selection hub, vehicle/drivetrain filter, 1-3 star mastery summary, and driving physics survival guide (`HomeNavEntry` -> `StageSelectRoute`) across `android`, `ios`, `desktop`, and `wasm`.

## Entry points

- `src/commonMain/kotlin/run/thespot/gripzero/feature/home/HomeFeature.kt` — `HomeKoinModule` and `HomeNavEntry` (`@Factory(binds = [WeftNavEntry::class])`).
- `src/commonMain/kotlin/run/thespot/gripzero/feature/home/StageSelectScreen.kt` — `StageSelectScreen` and stage/guide cards built with `Weft*` components and `LocalWeftTheme`.
- `src/androidMain/`, `src/iosMain/`, `src/jvmMain/`, `src/wasmJsMain/` — Platform target source-set anchors.

## Dependencies

- Depends on: `:core:physics`, `:core:network`, `:core:ui`, `weft-core`, `weft-navigation`, `weft-designsystem-montage`, Koin Annotations, Compose.
- Depended on by: `:composeApp`.

## Rules

- Compose exclusively with `Weft*` components and `LocalWeftTheme` tokens (never import Montage, Material, or MIUIX directly).
- Keep one root vertical `LazyColumn` inside `WeftScaffold` with `innerPadding` and `consumeWindowInsets(innerPadding)`.
- Provide `@Preview @Composable` coverage for every concrete composable.
- Keep all four target source sets (`android`, `ios`, `desktop`, `wasm`) intact and documented here.

## Verification

- `./gradlew :feature:home:check`
