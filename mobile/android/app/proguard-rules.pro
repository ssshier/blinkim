# Keep JNA & UniFFI generated bindings intact
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class uniffi.blink_ffi.** { *; }
-dontwarn com.sun.jna.**
-dontwarn java.awt.**

# Keep Kotlin Coroutines & reflection metadata used by Compose / ViewModel
-keepclassmembers class kotlinx.coroutines.android.** { *; }
-keepnames class kotlinx.coroutines.internal.MainDispatcherFactory {}
-keepnames class kotlinx.coroutines.CoroutineExceptionHandler {}

# Keep CameraX classes
-keep class androidx.camera.** { *; }
