@file:OptIn(org.jetbrains.kotlin.gradle.ExperimentalWasmDsl::class)

plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("org.jetbrains.compose")
    id("org.jetbrains.kotlin.plugin.compose")
    id("run.thespot.weft.verify")
}

weft {
    enforceDependencyWhitelist = true
    requireDesignSystemForComposeUi = false
}

kotlin {
    wasmJs {
        browser {
            commonWebpackConfig {
                outputFileName = "grip-zero.js"
            }
            testTask {
                enabled = false
            }
        }
        binaries.executable()
    }
}
