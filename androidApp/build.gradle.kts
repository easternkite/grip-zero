plugins {
    id("weft.android-app")
}

weft {
    targets.set(setOf("android"))
    appTargets = true
}

android {
    defaultConfig {
        applicationId = "run.thespot.gripzero.android"
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            // Unsigned debug key allows offline release APK assembly checks without keystore secrets.
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

dependencies {
    implementation(project.dependencies.platform(libs.weft.bom))
    implementation(project(":composeApp"))
    implementation(libs.weft.core)
    implementation(libs.androidx.activity.compose)
}
