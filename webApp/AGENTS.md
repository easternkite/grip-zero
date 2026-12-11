# `:webApp` wasm-application module

Read the project map in [../AGENTS.md](../AGENTS.md) first; this file is the landmark for this module only.

## Role

Web Wasm entry point (`wasm` target): browser host page, `ComposeViewport` bootstrap, web icons, CC0 3D model resources, and static distribution packaging.

## Entry points

- `src/wasmJsMain/kotlin/run/thespot/gripzero/web/Main.kt` — `startGripZeroApp()` + `ComposeViewport(viewportContainerId = "compose-root")`.
- `src/wasmJsMain/resources/index.html` — Responsive host page loading `grip-zero.js`.
- `src/wasmJsMain/resources/models/` — Kenney `car-kit` CC0 `.glb` files and `CREDITS.md`.

## Dependencies

- Depends on: `:composeApp`, `weft-core`, Compose runtime/UI/foundation.
- Depended on by: nothing; this module is a product entry point.

## Rules

- Stay inside the required Weft stack and the direct-dependency allowlist in `harness/dependency-policy.json`.
- Keep `testTask { enabled = false }` on `wasmJs` browser configuration so offline `check` remains reproducible.

## Verification

- `./gradlew :webApp:check :webApp:wasmJsBrowserDistribution`
