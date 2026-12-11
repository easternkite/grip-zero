@file:OptIn(org.jetbrains.kotlin.gradle.ExperimentalWasmDsl::class)

plugins {
    id("org.jetbrains.kotlin.multiplatform")
}

kotlin {
    wasmJs {
        browser {
            testTask {
                enabled = false
            }
        }
    }
}
