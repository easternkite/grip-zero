plugins {
    id("weft.kmp-library")
    id("weft.koin")
    id("weft.target-android")
    id("weft.target-ios")
    id("weft.target-desktop")
    id("weft.target-wasm")
}

weft {
    requireDesignSystemForComposeUi = false
    targets.set(setOf("ios", "desktop", "wasm"))
}

kotlin {
    sourceSets {
        commonMain.dependencies {
            implementation(project.dependencies.platform(libs.weft.bom))
            implementation(project(":core:physics"))
            implementation(libs.weft.core)
            implementation(libs.compose.runtime)
            implementation(libs.compose.foundation)
            implementation(libs.compose.ui)
            implementation(libs.compose.ui.tooling.preview)
            implementation(libs.kotlinx.coroutines.core)
            implementation(libs.kotlinx.serialization.json)
            implementation(libs.koin.core)
            implementation(libs.koin.annotations)
        }
    }
}
