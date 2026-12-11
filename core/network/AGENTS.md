# `:core:network` module

Read the project map in [../../AGENTS.md](../../AGENTS.md) first; this file is the landmark for this module only.

## Role

Shared Kotlin network contracts using Ktor Client, Ktorfit, Kotlin Serialization JSON, and Koin Annotations with platform HTTP engines across `android`, `ios`, `desktop`, and `wasm`.

## Entry points

- `src/commonMain/kotlin/run/thespot/gripzero/network/GripZeroTelemetryApi.kt` — Ktorfit API contract, `NetworkKoinModule`, and JSON config.
- `src/androidMain/kotlin/run/thespot/gripzero/network/HttpClientFactory.android.kt` — OkHttp engine.
- `src/iosMain/kotlin/run/thespot/gripzero/network/HttpClientFactory.ios.kt` — Darwin engine.
- `src/jvmMain/kotlin/run/thespot/gripzero/network/HttpClientFactory.jvm.kt` — CIO engine.
- `src/wasmJsMain/kotlin/run/thespot/gripzero/network/HttpClientFactory.wasmJs.kt` — JS engine.

## Dependencies

- Depends on: `weft-core`, Ktor Client + ContentNegotiation + JSON, Ktorfit, Koin Annotations, platform HTTP engines.
- Depended on by: `:composeApp`, `:feature:home`.

## Rules

- Keep platform HTTP engines scoped strictly to `androidMain`, `iosMain`, `jvmMain`, and `wasmJsMain`.
- Stay inside the required Weft stack and direct-dependency allowlist.
- Keep all four target source sets (`android`, `ios`, `desktop`, `wasm`) intact and documented here.

## Verification

- `./gradlew :core:network:check`
