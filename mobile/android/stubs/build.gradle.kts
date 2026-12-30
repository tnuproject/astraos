// What Android has and its public kit leaves out: only the names, for the compiler. On the phone the real ones are there.
plugins { id("com.android.library") }
android { namespace = "it.astraos.stubs"; compileSdk = 36; defaultConfig { minSdk = 34 }; compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 } }
