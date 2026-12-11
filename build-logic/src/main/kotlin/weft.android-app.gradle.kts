plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.compose")
    id("run.thespot.weft.verify")
}

weft {
    enforceDependencyWhitelist = true
}

android {
    namespace = "run.thespot" + project.path.replace(":", ".").replace("-", ".")
    compileSdk = providers.gradleProperty("android.compileSdk").orElse("37").get().toInt()

    defaultConfig {
        minSdk = providers.gradleProperty("android.minSdk").orElse("26").get().toInt()
        targetSdk = providers.gradleProperty("android.compileSdk").orElse("37").get().toInt()
    }
}
