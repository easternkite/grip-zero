plugins {
    `kotlin-dsl`
}

repositories {
    google()
    mavenCentral()
    gradlePluginPortal()
}

dependencies {
    implementation(libs.kotlin.gradle.plugin)
    implementation(libs.agp.gradle.plugin)
    implementation(libs.compose.gradle.plugin)
    implementation(libs.kotlin.compose.compiler.plugin)
    implementation(libs.kotlin.serialization.plugin)
    implementation(libs.koin.compiler.gradle.plugin)
    implementation(libs.ksp.gradle.plugin)
    implementation(libs.ktorfit.gradle.plugin)
    implementation(libs.weft.verify.gradle.plugin)
}
