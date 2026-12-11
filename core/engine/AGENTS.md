# `:core:engine` 3D driving engine module

Read the project map in [../../AGENTS.md](../../AGENTS.md) first; this file is the landmark for this module only.

## Role

Cross-platform 3D perspective driving renderer and fixed-timestep game loop implementing Weft's `WeftGameEngine` / `WeftGamePlugin` contract (`GripZeroGame`) for `android`, `ios`, `desktop`, and `wasm`.

## Entry points

- `src/commonMain/kotlin/run/thespot/gripzero/engine/GripZeroGamePlugin.kt` — `GripZeroGame`, `GripZeroGameEngine`, `GripZeroGameWeftContribution`, and `GripZeroRuntime` telemetry/input bridge.
- `src/commonMain/kotlin/run/thespot/gripzero/engine/Renderer3D.kt` — Perspective camera, near-plane clipping, painter-sorted 3D polygon pipeline, and fixed-60Hz game loop composable.
- `src/commonMain/kotlin/run/thespot/gripzero/engine/VehicleMesh3D.kt` — Multi-part 3D vehicle models (Sedan, Sports Coupe, SUV, Bus) matching inspected Kenney car-kit proportions with steering front wheels and brake lights.
- `src/commonMain/kotlin/run/thespot/gripzero/engine/Environment3D.kt` — 3D curved/sloped road slices, black-ice sheen, guardrails, finish gantry, skidmarks, cones/barriers/wrecks, alpine horizon, and rain/snow particles.
- `src/androidMain/`, `src/iosMain/`, `src/jvmMain/`, `src/wasmJsMain/` — Platform target source-set anchors.

## Dependencies

- Depends on: `:core:physics`, `weft-core`, Compose UI/Foundation/Runtime, Koin Annotations.
- Depended on by: `:composeApp`, `:feature:drive`.

## Rules

- Implement `WeftGameEngine` strictly via `WeftGamePlugin` and register `GripZeroGameWeftContribution` with `@Single(binds = [WeftContribution::class])`.
- Provide `@Preview @Composable` coverage with deterministic fake state for every concrete composable.
- Keep all four target source sets (`android`, `ios`, `desktop`, `wasm`) intact and documented here.

## Verification

- `./gradlew :core:engine:check`
