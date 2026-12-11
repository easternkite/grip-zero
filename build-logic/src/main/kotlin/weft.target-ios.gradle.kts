plugins {
    id("org.jetbrains.kotlin.multiplatform")
}

kotlin {
    // Compose Multiplatform does not publish iosX64; keep device and Apple Silicon simulator targets.
    iosArm64()
    iosSimulatorArm64()

    listOf(iosArm64(), iosSimulatorArm64()).forEach { target ->
        target.binaries.configureEach {
            freeCompilerArgs += "-Xoverride-konan-properties=minVersion.ios=16.1"
        }
    }
}
