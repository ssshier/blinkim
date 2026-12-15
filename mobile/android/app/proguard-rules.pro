# Keep JNA & UniFFI generated bindings intact
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class uniffi.blink_ffi.** { *; }
-dontwarn com.sun.jna.**
