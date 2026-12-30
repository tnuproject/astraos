// Not an app: values that Android (android) reads instead of its own.
plugins { id("com.android.application") }
android { namespace = "it.astraos.look.config"; compileSdk = 36; defaultConfig { applicationId = "it.astraos.look.config"; minSdk = 34; targetSdk = 35; versionCode = 1; versionName = "1" }; buildTypes { release { isMinifyEnabled = false } }; lint { checkReleaseBuilds = false; abortOnError = false } }
