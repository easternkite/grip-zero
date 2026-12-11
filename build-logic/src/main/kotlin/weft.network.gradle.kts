// Plugin versions come from the validated toolchain tuple recorded in WEFT.md.
plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("com.google.devtools.ksp")
    id("de.jensklingenberg.ktorfit")
}

ktorfit {
    // Ktorfit's optional Kotlin compiler plugin targets <= Kotlin 2.4; KSP generates API factories directly.
    compilerPluginVersion.set("-")
}
