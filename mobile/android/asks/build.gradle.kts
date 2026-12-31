// Not an app: the dress of the questions about rights (camera, place, …). The package that asks them has to stay: Android looks
// for exactly that one. What it looks like is ours.
plugins { id("com.android.application") }
android { namespace = "it.astraos.look.asks"; compileSdk = 36; defaultConfig { applicationId = "it.astraos.look.asks"; minSdk = 34; targetSdk = 35; versionCode = 1; versionName = "1" }; buildTypes { release { isMinifyEnabled = false } }; lint { checkReleaseBuilds = false; abortOnError = false } }
