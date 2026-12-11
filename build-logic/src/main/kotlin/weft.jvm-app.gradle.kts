plugins {
    id("org.jetbrains.kotlin.jvm")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.compose")
    id("run.thespot.weft.verify")
}

weft {
    enforceDependencyWhitelist = true
    requireDesignSystemForComposeUi = false
}

compose.desktop {
    application {
        // Application modules configure `mainClass` in their own build.gradle.kts.
    }
}
