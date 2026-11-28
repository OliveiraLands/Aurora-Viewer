# Keep Activity & JNI callbacks invoked from Rust (`android.rs`).
-keep class org.auroraviewer.aurora.** { *; }

# Keep rustls-platform-verifier classes invoked from Rust JNI.
-keep class org.rustls.** { *; }

# Keep all native method names.
-keepclasseswithmembernames,includedescriptorclasses class * {
    native <methods>;
}

# Keep Firebase Crashlytics methods invoked via reflection in AuroraActivity
# and preserve line numbers in release stack traces.
-keep class com.google.firebase.crashlytics.FirebaseCrashlytics {
    public static com.google.firebase.crashlytics.FirebaseCrashlytics getInstance();
    public void log(java.lang.String);
    public void setCustomKey(java.lang.String, java.lang.String);
    public void recordException(java.lang.Throwable);
}
-keepattributes SourceFile,LineNumberTable
