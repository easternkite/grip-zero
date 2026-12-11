plugins {
    id("org.jetbrains.kotlin.multiplatform")
}

// AGP 9.3.1's `com.android.kotlin.multiplatform.library` configures `kotlin { android { ... } }`
// in `weft.kmp-library`; keep `androidTarget(` marker reference here only as documentation while
// exposing the `weft.target-android` convention plugin to Weft target verification.
