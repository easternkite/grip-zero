# `:composeApp` compose-multiplatform-app module

Read the project map in [../AGENTS.md](../AGENTS.md) first; this file is the landmark for this module only.

## Role

Shared Compose root, Koin Annotations composition root (`AppWeftModule`, `AppKoinApplication`), `GripZeroMontageContribution` (`darkTheme = true`), `GripZeroGameWeftContribution`, `WeftNavHost`, iOS `MainViewController`, and `AppGraphSmokeTest` for `android`, `ios`, `desktop`, and `wasm`.

## Entry points

- `src/commonMain/kotlin/run/thespot/gripzero/DependencyInjection.kt` — `AppWeftModule`, `AppKoinApplication`, `startGripZeroApp()`.
- `src/commonMain/kotlin/run/thespot/gripzero/App.kt` — Root `App(weft)` composable.
- `src/commonMain/kotlin/run/thespot/gripzero/Navigation.kt` — `AppNavigation()` collecting `getAll<WeftNavEntry>()`.
- `src/iosMain/kotlin/run/thespot/gripzero/MainViewController.kt` — iOS `ComposeUIViewController` entry point.
- `src/commonTest/kotlin/run/thespot/gripzero/AppGraphSmokeTest.kt` — Real Koin graph startup smoke test.
- `src/androidMain/`, `src/jvmMain/`, `src/wasmJsMain/` — Platform target source-set anchors.

## Dependencies

- Depends on: `:core:network`, `:core:physics`, `:core:engine`, `:core:ui`, `:feature:home`, `:feature:drive`, `weft-core`, `weft-designsystem-montage`, `weft-navigation`, Navigation 3, Koin Annotations.
- Depended on by: `androidApp`, `iosApp`, `desktopApp`, `webApp`.

## Rules

- Keep all contributions distinct concrete types bound via `binds = [WeftContribution::class]`.
- Keep exactly one design system (`MontageDesignSystem`) and one game engine (`GripZeroGame`).
- Keep `@Preview @Composable` coverage for every concrete composable.

## Verification

- `./gradlew :composeApp:check`
