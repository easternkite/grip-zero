# `:core:physics` vehicle dynamics module

Read the project map in [../../AGENTS.md](../../AGENTS.md) first; this file is the landmark for this module only.

## Role

Pure Kotlin Multiplatform vehicle physics engine, transmission model (Auto + Manual + Neutral), 6-stage extreme driving curriculum, and 1-3 star evaluation logic. Targets `android`, `ios`, `desktop`, and `wasm`.

## Entry points

- `src/commonMain/kotlin/run/thespot/gripzero/physics/VehicleSpec.kt` — FWD/RWD/AWD vehicle specs (Sedan, Sports Coupe, SUV, Bus).
- `src/commonMain/kotlin/run/thespot/gripzero/physics/Transmission.kt` — Auto (`P/R/N/D`) and Manual (`M1-M5`) gearboxes with engine braking and neutral coasting.
- `src/commonMain/kotlin/run/thespot/gripzero/physics/TrackAndStage.kt` — Track spline math, surface friction (`BLACK_ICE`, `PACKED_SNOW`, `WET_ASPHALT`, `DRY_ASPHALT`), and `StageCatalog`.
- `src/commonMain/kotlin/run/thespot/gripzero/physics/VehiclePhysicsEngine.kt` — Fixed-timestep 60Hz nonlinear 2-axle + load-transfer simulator.
- `src/commonMain/kotlin/run/thespot/gripzero/physics/StarRatingEvaluator.kt` — 1-3 star grading and Korean accident diagnostics.
- `src/commonTest/` — Deterministic physics verification tests across all 4 vehicle classes.
- `src/androidMain/`, `src/iosMain/`, `src/jvmMain/`, `src/wasmJsMain/` — Platform target source-set anchors.

## Dependencies

- Depends on: `kotlinx-serialization-json`.
- Depended on by: `:core:engine`, `:core:ui`, `:feature:home`, `:feature:drive`.

## Rules

- Keep physics purely deterministic and platform-independent inside `commonMain`.
- Stay inside the required Weft stack and direct-dependency allowlist.
- Keep all four target source sets (`android`, `ios`, `desktop`, `wasm`) intact and documented here.

## Verification

- `./gradlew :core:physics:check`
