plugins {
    id("weft.kmp-library")
    id("weft.koin")
    id("weft.target-android")
    id("weft.target-ios")
    id("weft.target-desktop")
    id("weft.target-wasm")
}

weft {
    targets.set(setOf("ios", "desktop", "wasm"))
    installedTypes.add("WeftGameEngine")
}

kotlin {
    sourceSets {
        commonMain.dependencies {
            implementation(project.dependencies.platform(libs.weft.bom))
            implementation(project(":core:physics"))
            implementation(project(":core:engine"))
            implementation(project(":core:ui"))
            implementation(libs.weft.core)
            implementation(libs.weft.navigation)
            implementation(libs.weft.designsystem.montage)
            implementation(libs.compose.runtime)
            implementation(libs.compose.foundation)
            implementation(libs.compose.ui)
            implementation(libs.compose.ui.tooling.preview)
            implementation(libs.koin.core)
            implementation(libs.koin.annotations)
            implementation(libs.navigation3.runtime)
        }
    }
}
