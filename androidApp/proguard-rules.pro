# GRIP ZERO release R8 rules

-keep,includedescriptorclasses class run.thespot.gripzero.** { *; }

# Keep @Serializable NavKey routes and Ktorfit generated APIs
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod
-keepclassmembers class * implements androidx.navigation3.runtime.NavKey { *; }
-keepclassmembers class * {
    kotlinx.serialization.KSerializer serializer(...);
}
-keepnames class de.jensklingenberg.ktorfit.** { *; }
