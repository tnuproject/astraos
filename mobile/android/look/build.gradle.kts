// Not an app: values that Android (android) reads instead of its own.
plugins { id("com.android.application") }
android { namespace = "it.astraos.look.config"; compileSdk = 36; defaultConfig { applicationId = "it.astraos.look.config"; minSdk = 34; targetSdk = 35; versionCode = 1; versionName = "1" }; buildTypes { release { isMinifyEnabled = false } }; lint { checkReleaseBuilds = false; abortOnError = false }
    sourceSets["main"].res.srcDir(layout.buildDirectory.dir("map")) }

// What takes the place of what, one by one (android:resourcesMap). Only what stands in this list may point to something of Android's
// in turn: without it the parts of our layouts would have names that Android's own code does not find in them.
val map by tasks.registering {
    val from = file("src/main/res"); val to = layout.buildDirectory.file("map/xml/overlays.xml"); inputs.dir(from); outputs.file(to)
    doLast {
        val l = sortedSetOf<String>()
        from.walk().filter { it.extension == "xml" }.forEach { f -> val d = f.parentFile.name.substringBefore('-'); val t = f.readText()
            if (d == "values") Regex("(?m)^    <(string|dimen|bool|integer|color|style|fraction|string-array|integer-array|array)\\b[^>]*?\\bname=\"([^\"]+)\"").findAll(t).forEach { l += (if (it.groupValues[1].endsWith("array")) "array" else it.groupValues[1]) + "/" + it.groupValues[2] }
            else { l += d + "/" + f.nameWithoutExtension; Regex("@\\+id/(\\w+)").findAll(t).forEach { l += "id/" + it.groupValues[1] } } }
        to.get().asFile.apply { parentFile.mkdirs() }.writeText(l.joinToString("\n", "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<overlay>\n", "\n</overlay>\n") { "    <item target=\"$it\" value=\"@$it\" />" })
    }
}
tasks.named("preBuild") { dependsOn(map) }
