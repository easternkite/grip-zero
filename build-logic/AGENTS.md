# `:build-logic` gradle-build-logic module

Read the project map in [../AGENTS.md](../AGENTS.md) first; this file is the landmark for this module only.

## Role

Included Gradle build for versioned app convention plugins, Ktorfit/KSP, Koin Compiler Plugin, and shared build checks.

## Entry points

- `src/main/kotlin/` — planned source set; record the files an agent should read first.
- Public API: record the types and functions this module exposes to the rest of the app.

## Dependencies

- Depends on: the Gradle, Kotlin, and version-catalog baseline only.
- Depended on by: every Gradle project in this build through the `weft.*` convention plugins.

## Rules

- Stay inside the required Weft stack and the direct-dependency allowlist in `harness/dependency-policy.json`.
- Update this landmark when the module's role, entry points, or dependencies change.

## Verification

- `./gradlew :build-logic:check`
