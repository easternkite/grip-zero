plugins {
    id("weft.kmp-library")
    id("weft.target-android")
    id("weft.target-ios")
    id("weft.target-desktop")
    id("weft.target-wasm")
}

weft {
    requireDesignSystemForComposeUi = false
    // AGP 9 KMP Android library exposes `compileAndroidMain`; verify Android at :androidApp.
    targets.set(setOf("ios", "desktop", "wasm"))
}

kotlin {
    sourceSets {
        commonMain.dependencies {
            implementation(libs.kotlinx.serialization.json)
        }
    }
}
