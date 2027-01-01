// SysBoard as a part of Android: what is drawn is in Rust (mobile/sysboard, laid into src/main/jniLibs by mobile/engine.sh),
// here are the windows, and what the system knows and does.
plugins { id("com.android.application"); id("org.jetbrains.kotlin.android") }
val version = Regex("version = \"([0-9.]+)\"").find(file("../../../Cargo.toml").readText())!!.groupValues[1]

android {
    namespace = "it.astraos.sysboard"
    compileSdk = 36
    defaultConfig {
        applicationId = "it.astraos.sysboard"
        minSdk = 34
        targetSdk = 35
        versionCode = version.split(".").map { it.toInt() }.let { it[0] * 10000 + it[1] * 100 + it[2] }
        versionName = version
    }
    buildTypes { release { isMinifyEnabled = false } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    buildFeatures { buildConfig = true }
    testOptions { unitTests { isReturnDefaultValues = true; all { it.testLogging { showStandardStreams = true; exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL } } } }
    lint { checkReleaseBuilds = false; abortOnError = false }
    packaging { resources.excludes += listOf("META-INF/{AL2.0,LGPL2.1,LICENSE*,NOTICE*,DEPENDENCIES,*.version}", "**/*.proto", "DebugProbesKt.bin") }
    androidResources { noCompress += listOf("ttf", "png", "txt") }
    sourceSets["main"].java.srcDir("../feel")
    sourceSets["main"].assets.srcDir(layout.buildDirectory.dir("astra"))
}
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies {
    compileOnly(project(":stubs")); implementation(project(":finger"))
    // Google Play without Google on the phone: the library of the Aurora project, GPL-3.0-or-later like astraOS (Play.kt)
    implementation("com.auroraoss:gplayapi:4.0.1"); implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
    testImplementation("junit:junit:4.13.2")
}

// the pictures, letters and words of astraOS, as many of them as a phone needs
val astra by tasks.registering(Sync::class) {
    from("../../../assets") { include("fonts/*.ttf", "icons/png/*.png", "lang/*.txt", "words/*.z", "symbols.txt", "signs.txt", "phone-licences.json", "wallpapers/wallpaper_*.png", "wallpapers/*.art", "faces/*.jpg") }
    from("../../walls") { into("wallpapers") }
    into(layout.buildDirectory.dir("astra/astra"))
}
tasks.named("preBuild") { dependsOn(astra) }
