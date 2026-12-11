plugins {
    id("weft.jvm-app")
}

weft {
    targets.set(setOf("desktop"))
    appTargets = true
}

kotlin {
    sourceSets {
        named("main") {
            kotlin.srcDir("src/jvmMain/kotlin")
        }
    }
}

sourceSets {
    named("main") {
        resources.srcDir("src/jvmMain/resources")
    }
}

dependencies {
    implementation(project.dependencies.platform(libs.weft.bom))
    implementation(project(":composeApp"))
    implementation(libs.weft.core)
    implementation(compose.desktop.currentOs)
}

compose.desktop {
    application {
        mainClass = "run.thespot.gripzero.desktop.MainKt"
    }
}
