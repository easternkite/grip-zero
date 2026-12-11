plugins {
    id("weft.jvm-app")
}

weft {
    targets.set(setOf("desktop"))
    appTargets = true
}

dependencies {
    implementation(project.dependencies.platform(libs.weft.bom))
    implementation(project(":composeApp"))
    implementation(libs.weft.core)
    implementation(libs.compose.desktop)
}

compose.desktop {
    application {
        mainClass = "run.thespot.gripzero.desktop.MainKt"
    }
}
