// Not an app: the dress of its keyboard, that Android reads instead of its own.
plugins { id("com.android.application") }
android { namespace = "it.astraos.keys.config"; compileSdk = 36; defaultConfig { applicationId = "it.astraos.keys.config"; minSdk = 34; targetSdk = 35; versionCode = 1; versionName = "1" }; buildTypes { release { isMinifyEnabled = false } }; lint { checkReleaseBuilds = false; abortOnError = false } }
