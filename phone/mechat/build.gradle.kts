// MeChat for Android. The engine (phone/engine, Rust) is built before this by
// phone/engine.sh, which puts it into src/main/jniLibs.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}
val version = file("version.txt").readText().trim()
val number = (version.split(".").map { it.toInt() } + listOf(0, 0)).let { it[0] * 10000 + it[1] * 100 + it[2] }

android {
    namespace = "it.astraos.mechat"
    compileSdk = 36
    defaultConfig {
        applicationId = "it.astraos.mechat"
        minSdk = 26
        targetSdk = 35
        versionCode = number
        versionName = version
        buildConfigField("String", "BASE", "\"https://astraos.it\"")
    }
    // web: from the site. full: also the messages of the phone's number (SMS), which Play Protect does not let an app from a
    // browser have; it is a part of astraOS for phones, and is put on others with a cable
    flavorDimensions += "way"
    productFlavors { create("web") { dimension = "way"; buildConfigField("boolean", "FULL", "false") }; create("full") { dimension = "way"; buildConfigField("boolean", "FULL", "true") } }
    buildTypes {
        debug {
            applicationIdSuffix = ".trial"
            // (all names lead to the computer it is tried out with: adb reverse tcp:8080 tcp:8080)
            buildConfigField("String", "BASE", "\"http://astra.localhost:8080\"")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "../app/rules.pro")
        }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    buildFeatures { compose = true; buildConfig = true }
    // (packed: the download is a third of the size)
    packaging { jniLibs.useLegacyPackaging = true; resources.excludes += setOf("META-INF/*.kotlin_module", "META-INF/versions/**", "kotlin/**", "DebugProbesKt.bin") }
    lint { checkReleaseBuilds = false; abortOnError = false }
}
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.06.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.1")
}
