package it.astraos.player

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.MediaMetadataRetriever
import android.media.MediaPlayer
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.provider.Settings
import android.util.Log
import java.io.File
import java.util.TimeZone
import java.util.concurrent.Executors
import org.json.JSONArray
import org.json.JSONObject

/** What an app asks of the phone itself: to play, to see, to write down what it hears, to ring. (crates/lyra/src/bridge.rs) */
@SuppressLint("StaticFieldLeak")
object Hands {
    lateinit var app: Context; val main = Handler(Looper.getMainLooper()); val slow = Executors.newCachedThreadPool()
    private val films = HashMap<Int, Reel>(); private val ears = HashMap<Int, Ear>()

    /** What only one app brings along (src/vlc). */
    interface More { fun ask(w: JSONObject): Any? }
    private var more: More? = null; private var cut: More? = null
    /** Who plays: the kit of the phone (Film), or, in the apps that live from what comes over the net, src/stream. */
    interface Reel { fun does(c: JSONArray) }
    private val flow = runCatching { Class.forName("it.astraos.player.Stream").getDeclaredConstructor(Int::class.java, String::class.java) }.getOrNull()

    fun say(id: Int, v: JSONObject) = Engine.answer(JSONArray().put(id).put(v).toString())
    fun prop(id: Int, name: String, data: Any?) = say(id, JSONObject().put("event", "property-change").put("name", name).put("data", data ?: JSONObject.NULL))
    private fun reply(id: Int, what: String = "", f: () -> Any?) { val a = JSONArray().put(id); try { val v = f() ?: JSONObject.NULL; a.put(true).put(v) } catch (e: Exception) { Log.w("Lyra", "asked${if (what.isEmpty()) "" else " $what"}: $e"); a.put(false).put(e.message ?: "$e") }; Engine.answer(a.toString()) }

    /** Its app.json says that it waits for messages also when nobody looks (`"stays": true`). For what only rings at a time there is `Due`. */
    private val stays by lazy { runCatching { JSONObject(app.assets.open("app/app.json").use { it.readBytes().decodeToString() }).optBoolean("stays") }.getOrDefault(false) }

    /** On the main thread. true: it was for here. */
    fun act(what: String, with: String): Boolean {
        when (what) {
            "player" -> { val j = JSONObject(with); val id = j.getInt("id"); val c = j.optJSONArray("do"); if (c == null) films[id] = flow?.takeIf { !j.optString("picture").endsWith("eye") }?.newInstance(id, j.optString("picture")) as Reel? ?: Film(id, j.optString("picture")) else { films[id]?.does(c); if (c.optString(0) == "quit") films.remove(id) } }
            "recording" -> { val j = JSONObject(with); val id = j.getInt("id"); val c = j.optJSONArray("do"); if (c == null) ears[id] = Ear(j.getString("path")).also { it.start() } else if (c.optString(0) == "pause") ears[id]?.still = c.optBoolean(1, true) else ears.remove(id)?.end() }
            "ask" -> { val a = JSONArray(with); val (id, name) = a.getInt(0) to a.getString(1); val w = a.opt(2); if (name == "recorded") { val e = ears.remove(w as Int); slow.execute { reply(id) { e?.end(); e?.join(3000); true } } } else slow.execute { reply(id) { asked(name, w) } } }
            "due" -> { val s = with; slow.execute { runCatching { Due.keep(app, s) }.onFailure { Log.w("Lyra", "due: $it") } } }
            "stay" -> if (stays) Stay.want("near", with == "true")
            "live" -> Live.show(if (with == "null") null else JSONObject(with))
            "gone" -> MediaScannerConnection.scanFile(app, arrayOf(with), null, null)
            "bell" -> bell(with)
            "launch" -> { val a = JSONArray(with); launch(a.getString(0), a.getJSONArray(1).let { l -> List(l.length()) { l.getString(it) } }) }
            else -> return false
        }; return true
    }
    private fun asked(what: String, w: Any?): Any? = when (what) {
        "about" -> about(w as String)
        "picture" -> { val j = w as JSONObject; picture(j.getString("path"), j.getString("to"), j.optDouble("at", 0.0), j.optInt("wide", 600)) }
        "cameras" -> Eye.all(app)
        "feeds" -> { Feeds.keep(app, w as JSONObject); true }
        "offset" -> TimeZone.getTimeZone((w as? String)?.ifEmpty { null } ?: TimeZone.getDefault().id).getOffset(System.currentTimeMillis()) / 60000
        "screen" -> Screen.ask(w as JSONObject)
        "vlc" -> { val o = more ?: Class.forName("it.astraos.player.Vlc").getDeclaredConstructor().newInstance().let { it as More }.also { more = it }; o.ask(w as JSONObject) }
        // (a film of one's own: src/stream, Cut)
        "film.make" -> { val o = cut ?: Class.forName("it.astraos.player.Cut").getDeclaredConstructor().newInstance().let { it as More }.also { cut = it }; o.ask(w as JSONObject) }
        // what the app needs now, and was not asked for at its start ("asks": "late")
        "sound" -> Heard.want(w == true)
        "keep" -> { val l = (w as? JSONArray)?.let { l -> List(l.length()) { l.getString(it) } } ?: listOf("$w"); keep(l[0], l.getOrNull(1) ?: "astraOS") }
        "may" -> Web.wants((w as JSONArray).let { l -> List(l.length()) { l.getString(it) } })
        "share" -> { val l = (w as? JSONArray)?.let { l -> List(l.length()) { l.getString(it) } } ?: listOf("$w"); main.post { share(l) }; true }
        "open" -> { val p = (w as? JSONObject)?.optString("path") ?: "$w"; main.post { open(p) }; true }
        "set" -> { val j = w as? JSONObject; if (j?.optString("k") == "wallpaper") { val p = j.getString("v"); main.post { wallpaper(p) } }; true }
        "refresh" -> true
        // what somebody waits for: files, or none
        "give" -> { val l = (w as? JSONArray)?.let { l -> List(l.length()) { l.getString(it) } } ?: listOfNotNull((w as? String)?.ifEmpty { null }); main.post { (Run.seen as? Give)?.done(l) }; true }
        "people" -> People.show(app)
        "people.keep" -> { People.keep(app, w as JSONArray); true }
        "days" -> Days.all(app)
        "days.keep" -> { Days.keep(app, w as JSONArray); true }
        "place" -> Place.now(app)
        "where" -> Place.where(app, w as? JSONObject)
        "steps" -> app.contentResolver.call(android.net.Uri.parse("content://it.astraos.sysboard.steps"), if (w is Number) "goal" else "days", (w as? Number)?.toInt()?.toString(), null)?.getString("days")?.let { JSONObject(it) } ?: throw Exception("This is only on astraOS")
        // the city whose weather stands on the home screen
        "sky" -> { app.contentResolver.call(android.net.Uri.parse("content://it.astraos.sysboard.sky"), "city", (w as? JSONObject)?.toString().orEmpty(), null); true }
        "sense" -> Sense.look(app, w as? JSONObject)
        // a code in a picture: which one, a blank, what it says
        "reads" -> Engine.reads(w as String)
        "net" -> Net.go(w as JSONObject)
        // as bright as it can be, for as long as a code is held to a reader
        "bright" -> { main.post { (Run.seen as? android.app.Activity)?.window?.let { v -> v.attributes = v.attributes.apply { screenBrightness = if (w is Number) w.toFloat().coerceIn(0.01f, 1f) else if (w == true) 1f else -1f } } }; true }
        // a network that a code tells of: the phone asks, and joins it
        "wifi" -> { val j = w as JSONObject; val b = android.net.wifi.WifiNetworkSuggestion.Builder().setSsid(j.getString("name")); val k = j.optString("word"); if (k.isNotEmpty()) { if (j.optString("kind") == "SAE") b.setWpa3Passphrase(k) else b.setWpa2Passphrase(k) }; val l = arrayListOf(b.build()); main.post { go(Intent(android.provider.Settings.ACTION_WIFI_ADD_NETWORKS).putParcelableArrayListExtra(android.provider.Settings.EXTRA_WIFI_NETWORK_LIST, l)) }; true }
        // what was open over the lock is done: the lock is there again
        // (the clock for the bedside: it stays lit, and goes away from above the lock when it ends)
        "bed" -> { Screen.wake("bed", w == true); if (w != true) main.post { (Run.seen as? Main)?.over() }; true }
        "power" -> { val i = app.registerReceiver(null, android.content.IntentFilter(Intent.ACTION_BATTERY_CHANGED)); JSONObject().put("level", (i?.getIntExtra("level", 50) ?: 50) * 100 / (i?.getIntExtra("scale", 100) ?: 100).coerceAtLeast(1)).put("plug", (i?.getIntExtra("plugged", 0) ?: 0) != 0) }
        "over" -> { main.post { (Run.seen as? Main)?.over() }; true }
        "me" -> Me.look(app, w as? JSONObject)
        // Miria, for the apps of the system (MindDoor in SysBoard); nothing where she is not
        "mind" -> { val j = w as JSONObject; app.contentResolver.call(android.net.Uri.parse("content://it.astraos.sysboard.mind"), j.getString("do"), j.toString(), null)?.getString("is")?.let(::JSONObject) }
        "web" -> Web.ask(w as JSONObject)
        "web.shot" -> Web.shot(w as String)
        "web.call" -> Web.call(w as JSONObject)
        "calls" -> Calls.all(app)
        // (the app for calls asks the same on a computer, of the phone that is near: crates/near)
        "near" -> { val j = w as JSONObject; when (j.optString("do")) { "look" -> Talk.look(app); "calls" -> JSONObject().put("list", Calls.all(app)); "shut" -> { j.optString("number").takeIf { it.isNotEmpty() }?.let { Calls.shut(app, it, j.optBoolean("on")) }; Calls.shut(app) }; "say" -> { val d = j.getJSONObject("with"); main.post { runCatching { Talk.say(app, d.getString("do"), d.optJSONObject("with") ?: JSONObject()) }.onFailure { Log.w("Lyra", "call: $it") } }; true }; else -> throw Exception("This is only on astraOS for computers") } }
        "pdf" -> Paper.about(w as String)
        "pdf.page" -> { val j = w as JSONObject; Paper.page(j.getString("path"), j.getInt("at"), j.getString("to"), j.optInt("wide", 1400)) }
        "zip" -> { val j = w as JSONObject; Paper.pack(j.getJSONArray("of").let { l -> List(l.length()) { File(l.getString(it)) } }, File(j.getString("to"))); true }
        "book" -> { val j = w as JSONObject; Paper.book(File(j.getString("path")), File(j.getString("to"))) }
        "unzip" -> { val j = w as JSONObject; Paper.unpack(File(j.getString("path")), File(j.getString("to"))); true }
        "m4a" -> { val j = w as JSONObject; Ear.press(j.getString("path"), j.getString("to")); true }
        else -> throw Exception("This is only on astraOS for computers")
    }

    /** What a song or a film says of itself. */
    private fun about(p: String): JSONObject {
        val r = MediaMetadataRetriever(); try {
            r.setDataSource(p); 
            fun s(k: Int): String { return r.extractMetadata(k) ?: "" }
            fun n(k: Int): Int { return s(k).toIntOrNull() ?: 0 }
            val turned = n(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION) % 180 != 0; val (w, h) = n(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH) to n(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT)
            return JSONObject().put("len", (s(MediaMetadataRetriever.METADATA_KEY_DURATION).toLongOrNull() ?: 0) / 1000.0).put("w", if (turned) h else w).put("h", if (turned) w else h).put("title", s(MediaMetadataRetriever.METADATA_KEY_TITLE)).put("artist", s(MediaMetadataRetriever.METADATA_KEY_ARTIST).ifEmpty { s(MediaMetadataRetriever.METADATA_KEY_ALBUMARTIST) }).put("album", s(MediaMetadataRetriever.METADATA_KEY_ALBUM)).put("no", s(MediaMetadataRetriever.METADATA_KEY_CD_TRACK_NUMBER).substringBefore('/').trim().toIntOrNull() ?: 0)
                .put("year", s(MediaMetadataRetriever.METADATA_KEY_YEAR).ifEmpty { s(MediaMetadataRetriever.METADATA_KEY_DATE) }.take(4)).put("picture", s(MediaMetadataRetriever.METADATA_KEY_HAS_VIDEO) == "yes" || r.embeddedPicture != null)
        } finally { r.release() }
    }
    private fun picture(p: String, to: String, at: Double, wide: Int): Boolean {
        val r = MediaMetadataRetriever(); try {
            r.setDataSource(p); val b = r.embeddedPicture?.takeIf { at <= 0 }?.let { android.graphics.BitmapFactory.decodeByteArray(it, 0, it.size) } ?: r.getFrameAtTime((at * 1e6).toLong(), MediaMetadataRetriever.OPTION_CLOSEST_SYNC) ?: return false
            val k = minOf(1f, wide.toFloat() / b.width); val s = if (k < 1f) android.graphics.Bitmap.createScaledBitmap(b, wide, maxOf(1, (b.height * k).toInt()), true) else b; val t = File("$to.part"); t.outputStream().use { s.compress(if (to.endsWith(".png")) android.graphics.Bitmap.CompressFormat.PNG else android.graphics.Bitmap.CompressFormat.JPEG, 90, it) }; return t.renameTo(File(to))
        } finally { r.release() }
    }

    /** The small sounds: the same as on the computer (sysboard/src/sound.rs). */
    private fun bell(p: String) { val m = MediaPlayer(); runCatching { m.setAudioAttributes(AudioAttributes.Builder().setUsage(if (p.endsWith("alarm.wav")) AudioAttributes.USAGE_ALARM else AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()); m.setDataSource(p); m.setOnCompletionListener { it.release() }; m.setOnErrorListener { x, _, _ -> x.release(); true }; m.prepare(); m.start() }.onFailure { m.release() } }

    private fun go(i: Intent) { i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK); val a = Run.seen; if (a != null) a.startActivity(i) else app.startActivity(i) }
    /** The app of ours that is there for the site of this address ("links" in its app.json), if one is installed. */
    fun client(u: Uri): android.content.ComponentName? = if (u.scheme != "https" && u.scheme != "http") null else runCatching { app.packageManager.queryIntentActivities(Intent(Intent.ACTION_VIEW, u).addCategory(Intent.CATEGORY_BROWSABLE), android.content.pm.PackageManager.MATCH_ALL).map { it.activityInfo }.firstOrNull { it.name == "it.astraos.player.Links" && it.packageName != app.packageName }?.let { android.content.ComponentName(it.packageName, it.name) } }.getOrNull()
    /** An address in the browser, also when there is an app for it. */
    private fun browse(u: Uri) { val i = Intent(Intent.ACTION_VIEW, u); val p = Intent(i).setPackage("it.astraos.browser"); go(if (p.resolveActivity(app.packageManager) != null) p else i) }
    fun open(p: String) { if (!p.startsWith("/")) { val u = Uri.parse(p); return go(Intent(Intent.ACTION_VIEW, u).apply { client(u)?.let { component = it } }) }; val u = Door.of(app, p); go(Intent(Intent.ACTION_VIEW).setDataAndType(u, Door.kind(p)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)) }
    /** A film, a photo or a song of the app goes where the phone has those, in a folder of that name. Nobody needs to open all files to an app for it. */
    private fun keep(p: String, name: String): Boolean {
        val f = File(p); val k = Door.kind(p); val (to, dir) = when { k.startsWith("video/") -> MediaStore.Video.Media.EXTERNAL_CONTENT_URI to "Movies"; k.startsWith("image/") -> MediaStore.Images.Media.EXTERNAL_CONTENT_URI to "Pictures"; k.startsWith("audio/") -> MediaStore.Audio.Media.EXTERNAL_CONTENT_URI to "Music"; else -> MediaStore.Downloads.EXTERNAL_CONTENT_URI to "Download" }
        val r = app.contentResolver; val u = r.insert(to, ContentValues().apply { put(MediaStore.MediaColumns.DISPLAY_NAME, f.name); put(MediaStore.MediaColumns.MIME_TYPE, k); put(MediaStore.MediaColumns.RELATIVE_PATH, "$dir/$name"); put(MediaStore.MediaColumns.IS_PENDING, 1) }) ?: return false
        try { r.openOutputStream(u)!!.use { o -> f.inputStream().use { it.copyTo(o) } }; r.update(u, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null); return true } catch (e: Exception) { r.delete(u, null, null); throw e }
    }
    fun share(l: List<String>, to: String? = null) {
        val u = ArrayList(l.filter { it.startsWith("/") }.map { Door.of(app, it) }); val i = if (u.isEmpty()) Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, l.joinToString("\n")) else { val k = l.map(Door::kind).distinct(); val t = k.singleOrNull() ?: if (k.all { it.startsWith("image/") }) "image/*" else "*/*"; if (u.size == 1) Intent(Intent.ACTION_SEND).setType(t).putExtra(Intent.EXTRA_STREAM, u[0]) else Intent(Intent.ACTION_SEND_MULTIPLE).setType(t).putParcelableArrayListExtra(Intent.EXTRA_STREAM, u) }
        if (u.isNotEmpty()) { i.clipData = ClipData.newRawUri("", u[0]).also { c -> u.drop(1).forEach { c.addItem(ClipData.Item(it)) } }; i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION) }; if (to != null && Intent(i).setPackage(to).resolveActivity(app.packageManager) != null) go(i.setPackage(to)) else go(Intent.createChooser(i, null))
    }
    private fun wallpaper(p: String) { val u = Door.of(app, p); val i = Intent("it.astraos.action.WALLPAPER").setPackage(BOARD).setDataAndType(u, Door.kind(p)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION); if (i.resolveActivity(app.packageManager) != null) go(i) else go(Intent(Intent.ACTION_ATTACH_DATA).setDataAndType(u, Door.kind(p)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)) }
    const val BOARD = "it.astraos.sysboard"; private const val PETAL = "it.astraos.beside"
    /** Another app of the system, by the name it has on the computer. */
    private fun launch(what: String, files: List<String>) {
        val f = files.firstOrNull() ?: ""; val pm = app.packageManager
        when (what) {
            "petal" -> if (files.isNotEmpty()) share(files, PETAL)
            "browser" -> if (f.isEmpty()) go(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_APP_BROWSER)) else browse(Uri.parse(f))
            "calls" -> go(Intent(Intent.ACTION_DIAL, if (f.isEmpty()) null else Uri.parse(f))); "messages" -> go(Intent(Intent.ACTION_SENDTO, Uri.parse(f.ifEmpty { "smsto:" })))
            "settings" -> go(Intent(Settings.ACTION_SETTINGS)); "market" -> go(Intent(Intent.ACTION_VIEW, Uri.parse("market://search?q=${Uri.encode(f.substringAfter(':'))}")))
            else -> {
                val i = pm.getLaunchIntentForPackage(if (what.contains('.')) what else "it.astraos.$what")
                if (i != null) go(i.putExtra("files", JSONArray(files).toString())) else if (what == "mail" && f.isNotEmpty()) go(Intent(Intent.ACTION_SENDTO, Uri.parse(f))) else if (f.startsWith("/")) open(f)
            }
        }
    }
}
