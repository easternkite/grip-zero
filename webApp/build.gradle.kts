plugins {
    id("weft.wasm-app")
}

weft {
    targets.set(setOf("wasm"))
    appTargets = true
}

kotlin {
    sourceSets {
        wasmJsMain.dependencies {
            implementation(project.dependencies.platform(libs.weft.bom))
            implementation(project(":composeApp"))
            implementation(libs.weft.core)
            implementation(libs.compose.runtime)
            implementation(libs.compose.ui)
            implementation(libs.compose.foundation)
        }
    }
}
