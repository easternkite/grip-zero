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
    installedTypes.addAll("WeftDesignSystem", "WeftGameEngine")
}

kotlin {
    listOf(iosArm64(), iosSimulatorArm64()).forEach { target ->
        target.binaries.framework {
            baseName = "GripZeroApp"
            isStatic = true
        }
    }

    sourceSets {
        commonMain.dependencies {
            implementation(project.dependencies.platform(libs.weft.bom))
            implementation(project(":core:network"))
            implementation(project(":core:physics"))
            implementation(project(":core:engine"))
            implementation(project(":core:ui"))
            implementation(project(":feature:home"))
            implementation(project(":feature:drive"))
            implementation(libs.weft.core)
            implementation(libs.weft.designsystem.montage)
            implementation(libs.weft.navigation)
            implementation(libs.navigation3.ui)
            implementation(libs.lifecycle.viewmodel.navigation3)
            implementation(libs.koin.core)
            implementation(libs.koin.annotations)
            implementation(libs.compose.runtime)
            implementation(libs.compose.foundation)
            implementation(libs.compose.ui)
            implementation(libs.compose.ui.tooling.preview)
        }
    }
}
