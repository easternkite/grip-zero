# `grip-zero` project map

Generated from Weft profile `cmp-client-only`. This is the root landmark: read it, then the `AGENTS.md` of the module you are changing. Each module landmark is deliberately short so an agent loads one module's map instead of the whole repository.

## Role

GRIP ZERO: cross-platform 3D extreme driving & vehicle recovery game built with Weft (`cmp-client-only`, Montage design system, Navigation 3, Koin Annotations) targeting Android, iOS, Desktop JVM, and Web Wasm.

## Modules

- `build-logic` (`:build-logic`) — Included Gradle build for versioned app convention plugins, Ktorfit/KSP, Koin Compiler Plugin, and shared build checks.
- `androidApp` (`:androidApp`) — Android application entry, edge-to-edge Activity, manifest, release R8 rules, adaptive launcher icons, and CC0 3D models; depends on `composeApp`.
- `iosApp` (`:iosApp`) — Minimal Swift bootstrap (`iOSApp.swift`, `ContentView.swift`), AppIcon asset catalog, and CC0 3D models; product UI and lifecycle stay in `composeApp`.
- `desktopApp` (`:desktopApp`) — Desktop JVM entry point: Compose for Desktop window host, window icon, and CC0 3D model resources; depends on `composeApp`.
- `webApp` (`:webApp`) — Web Wasm entry point: browser host page, `ComposeViewport` bootstrap, web icons, and CC0 3D model resources; depends on `composeApp`.
- `composeApp` (`:composeApp`) — Shared Compose root, Koin composition root (`AppWeftModule`), `GripZeroMontageContribution`, `GripZeroGameWeftContribution`, `WeftNavHost`, and `AppGraphSmokeTest`.
- `core/network` (`:core:network`) — Shared Kotlin network contracts using Ktor and Ktorfit, with platform HTTP adapters.
- `core/physics` (`:core:physics`) — Pure KMP 60Hz vehicle dynamics engine, Auto/Manual/Neutral transmission, 6 stages, and 1-3 star evaluator.
- `core/engine` (`:core:engine`) — Cross-platform 3D perspective renderer implementing Weft's `WeftGameEngine` / `WeftGamePlugin` contract (`GripZeroGame`).
- `core/ui` (`:core:ui`) — Shared Navigation 3 routes, platform progress persistence (`StageProgressStore`), and pure Compose Foundation icons.
- `feature/home` (`:feature:home`) — Stage selection hub, category filters, star mastery summary, and driving physics survival guide.
- `feature/drive` (`:feature:drive`) — Full-bleed 3D driving screen with steering wheel, Auto/Manual/Neutral shifter, brake/accel pedals, keyboard support, and result dialogs.

## Entry points

- `WEFT.md` records the selected architecture decisions and verified toolchain tuple.
- `DESIGN.md` records the dark-mode cockpit design specification mapped to `WeftTheme`.
- Each module's own `AGENTS.md` names the files to read first there.

## Dependencies

- Every Gradle project applies a `weft.*` convention plugin from `build-logic`.
- App shells depend on `:composeApp` and the profile's `core/<capability>` and `feature/<capability>` modules.

## Rules

- Keep every module landmark present and current; `verifyWeftAgents` fails a build whose module document is missing or a placeholder.
- Keep the required Weft stack and the direct-dependency allowlist in every module.

## Verification

- `npx --yes @google/design.md lint DESIGN.md`
- `python3 /Users/easternkite/.gemini/antigravity/scratch/weft/scripts/weft.py verify --project .`
- `./gradlew check`
