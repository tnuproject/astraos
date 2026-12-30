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
    lint { checkReleaseBuilds = false; abortOnError = false }
    androidResources { noCompress += listOf("ttf", "png", "txt") }
    sourceSets["main"].assets.srcDir(layout.buildDirectory.dir("astra"))
}
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies { compileOnly(project(":stubs")); implementation(project(":finger")) }

// the pictures, letters and words of astraOS, as many of them as a phone needs
val astra by tasks.registering(Sync::class) {
    from("../../../assets") { include("fonts/*.ttf", "icons/png/*.png", "lang/*.txt", "symbols.txt", "signs.txt", "wallpapers/wallpaper_*.png", "faces/*.jpg") }
    into(layout.buildDirectory.dir("astra/astra"))
}
tasks.named("preBuild") { dependsOn(astra) }
