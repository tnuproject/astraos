// An app for phones without the app: the program that runs what is written in Lyra (mobile/player, laid into src/main/jniLibs by
// mobile/engine.sh), its letters and symbols. Astra Code puts the app of somebody into a copy of this (crates/apkg/src/phone.rs):
// the names in the manifest, the picture and the files; it needs no kit of Android for it. Whoever changes the manifest here
// looks there too.
plugins { id("com.android.application"); id("org.jetbrains.kotlin.android") }

android {
    namespace = "it.astraos.player"
    compileSdk = 36
    defaultConfig { applicationId = "it.astraos.player.id"; minSdk = 30; targetSdk = 35; versionCode = 1; versionName = "LYRA-VERSION" }
    buildTypes { release { isMinifyEnabled = false; isCrunchPngs = false } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    lint { checkReleaseBuilds = false; abortOnError = false }
    dependenciesInfo { includeInApk = false; includeInBundle = false }
    packaging { resources.excludes += listOf("META-INF/**", "kotlin/**", "**/*.kotlin_builtins", "DebugProbesKt.bin") }
    // whole: with everything that an app needs, for any phone. thin: for the apps that come with astraOS, which has the engine, the
    // letters and the symbols once for all of them (mobile/rom/build.py). vlc: thin, and with libVLC (src/vlc). stream:
    // thin, and with ExoPlayer (src/stream), for what comes over the net in pieces: the player of the kit knows only some of it; and with what
    // makes a film of one's own (src/stream, Cut)
    flavorDimensions += "kind"; productFlavors { create("whole") { dimension = "kind" }; create("thin") { dimension = "kind" }; create("vlc") { dimension = "kind"; ndk { abiFilters += listOf("arm64-v8a", "x86_64") } }; create("stream") { dimension = "kind" } }
    sourceSets["main"].java.srcDir("../feel")
    sourceSets["main"].jniLibs.setSrcDirs(emptyList<String>())
    sourceSets["whole"].jniLibs.setSrcDirs(listOf("src/main/jniLibs")); sourceSets["whole"].assets.srcDir(layout.buildDirectory.dir("astra"))
}
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

// (private tabs of a browser: a place of their own for what pages keep; the kit itself has no word for it)
dependencies { "vlcImplementation"("org.videolan.android:libvlc-all:3.7.8") { isTransitive = false }; "streamImplementation"("androidx.media3:media3-exoplayer-hls:1.8.0"); "streamImplementation"("androidx.media3:media3-effect:1.8.0"); "streamImplementation"("androidx.media3:media3-transformer:1.8.0"); "streamImplementation"("androidx.annotation:annotation-jvm:1.9.1"); implementation("androidx.webkit:webkit:1.12.1") { isTransitive = false }; compileOnly("androidx.annotation:annotation-jvm:1.9.1") }

val astra by tasks.registering(Sync::class) {
    from("../../../assets") { include("fonts/Inter.ttf", "fonts/Inter-Italic.ttf", "fonts/JetBrainsMono.ttf", "fonts/NotoSans.ttf", "fonts/NotoColorEmoji.ttf", "icons/png/*.png", "lang/*.txt", "symbols.txt", "signs.txt") }
    into(layout.buildDirectory.dir("astra/astra"))
}
tasks.named("preBuild") { dependsOn(astra) }
