package it.astraos.sysboard

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URL

/** Whether a version is ours, and laying it down (crates/rom). Not on the thread that draws: it may take minutes. */
object Rom {
    init { System.loadLibrary("sysboard") }
    fun interface Far { fun far(part: Float): Boolean }
    /** What the signed list says, or `{"fault": …}`. */
    external fun news(list: ByteArray, sig: String, here: String): String
    /** Unpacks the bundle beside the system that runs; nothing comes back when it went well, else what was wrong. */
    external fun lay(bundle: String, list: ByteArray, sig: String, here: String, at: String, far: Far): String
    /** The version that is taken at the next start, or nothing. */
    external fun waits(at: String): String
    /** The system came up: it need not go back to the one before. */
    external fun up(at: String, here: String)
    /** The version before this one, if it is still there. */
    external fun old(at: String): String
    /** That one is taken at the next start; what is wrong comes back, or nothing. */
    external fun back(at: String): String
    external fun word(s: String): String
    /** A picture that is described (Walls). */
    external fun art(what: String, dark: Boolean, w: Int, h: Int): IntArray?
    /** A drawing (SVG), 512 dots or more: how wide, how high, its dots. Android has no reader for them. */
    external fun drawing(b: ByteArray): IntArray?
    /** Our server is asked in the name of who is signed in (`dir`: where the account lies); `{"wrong": …}` if it says no. */
    external fun asks(dir: String, how: String, path: String, with: String): String
    /** What an app of astraOS (.apkg) says of itself; what Android takes of it is laid down at `to`. */
    external fun pack(path: String, to: String): String
}

/** New versions of astraOS: the signed list is on GitHub, the system itself comes from Raynet or from GitHub. The drivers stay. */
class Update(private val sh: Shell) {
    private val at = File(sh.createDeviceProtectedStorageContext().filesDir, "rom"); private val here: String = ((Hidden.static("android.os.SystemProperties", "get", "ro.astraos.version") as? String).orEmpty()).ifEmpty { BuildConfig.VERSION_NAME }
    private var list = ByteArray(0); private var sig = ""; private var news: JSONObject? = null; @Volatile private var stop = false; @Volatile private var busy = false; private var told = ""; private var part = -1
    @Volatile private var held = false; private var left = 0; private val keep get() = sh.store(); private fun waits() = keep.getLong("versions_wait", 0L).takeIf { it > System.currentTimeMillis() } ?: 0L; private fun prop(n: String) = (Hidden.static("android.os.SystemProperties", "get", n) as? String).orEmpty()
    private val model: String = prop("ro.astraos.name").ifEmpty { Build.MODEL }
    private fun tell(state: String, far: Float = 0f, fault: String = "") {
        val n = news; val o = JSONObject().put("here", here).put("android", Build.VERSION.RELEASE).put("patch", Build.VERSION.SECURITY_PATCH).put("state", state).put("far", far.toDouble()).put("fault", fault)
            .put("version", n?.optString("version") ?: "").put("notes", n?.optString("notes") ?: "").put("size", ((n?.optLong("size") ?: 0L) / 1000000).toInt())
            .put("model", model).put("held", held).put("left", left).put("auto", keep.getBoolean("versions_auto", true)).put("old", Rom.old(at.path)).put("wait", waits().let { if (it == 0L) "" else android.text.format.DateFormat.getLongDateFormat(sh).format(java.util.Date(it)) }); last = Triple(state, far, fault); sh.sys.say("rom" to o)
    }
    private var last = Triple("", 0f, ""); private fun again() = tell(last.first, last.second, last.third)
    fun begin() {
        val w = Rom.waits(at.path); tell(if (w.isEmpty()) "" else "ready"); drivers()
        // a minute of life is enough to say that this version starts; a list is asked for soon after, then once a day
        sh.main.postDelayed({ Thread { Rom.up(at.path, here) }.start() }, 60_000); val day = object : Runnable { override fun run() { if (keep.getBoolean("versions_auto", true) && waits() == 0L) go("quiet"); sh.main.postDelayed(this, 86_400_000L) } }; sh.main.postDelayed(day, 90_000)
    }
    fun go(what: String) { val n = what.substringAfter(' ', ""); when (what.substringBefore(' ')) {
        "stop" -> stop = true
        "hold" -> { held = true; stop = true }
        "start" -> { tell("ready"); restart() }
        "check", "quiet" -> run { look(what == "check") }
        "get" -> run { fetch() }
        "wait" -> { val d = n.toLongOrNull() ?: 0L; keep.edit().putLong("versions_wait", if (d == 0L) 0L else System.currentTimeMillis() + d * 86_400_000L).apply(); if (d == 0L) run { look(true) } else again() }
        "auto" -> { keep.edit().putBoolean("versions_auto", n == "1").apply(); again() }
        "back" -> Thread { val x = Rom.back(at.path); if (x.isEmpty()) sh.main.post(::restart) else Log.w(Shell.TAG, "back: $x") }.start()
    } }
    private fun restart() = sh.getSystemService(PowerManager::class.java).reboot(null)
    private fun online() = sh.getSystemService(android.net.ConnectivityManager::class.java)?.activeNetwork != null
    private fun run(f: () -> Unit) { synchronized(this) { if (busy) return; busy = true; stop = false; held = false }; Thread({ try { f() } catch (e: Throwable) { Log.w(Shell.TAG, "new version: $e"); tell(if (news != null) "new" else "", fault = if (e is Wrong) e.message!! else if (stop) "" else if (!online()) "No internet connection" else "The update server cannot be reached") } finally { busy = false } }, "versions").start() }
    private class Wrong(s: String) : Exception(s)

    private fun open(u: String, from: Long = 0): HttpURLConnection { val c = URL(u).openConnection() as HttpURLConnection; c.connectTimeout = 15_000; c.readTimeout = 30_000; c.setRequestProperty("User-Agent", "astraOS-mobile"); c.setRequestProperty("Accept-Encoding", "identity"); if (from > 0) c.setRequestProperty("Range", "bytes=$from-"); return c }
    private fun small(u: String): ByteArray { val c = open(u); try { if (c.responseCode != 200) throw IOException("$u: ${c.responseCode}"); return c.inputStream.use { it.readNBytes(1 shl 16) } } finally { c.disconnect() } }
    private fun look(asked: Boolean) {
        val w = Rom.waits(at.path); if (w.isNotEmpty() && !asked) return; if (asked) tell("asks")
        val l = small(LIST); val s = String(small("$LIST.sig")).trim(); val n = JSONObject(Rom.news(l, s, here)); n.optString("fault").takeIf { it.isNotEmpty() }?.let { Log.w(Shell.TAG, "the list: $it"); throw Wrong("This is not what was signed") }
        if (!n.optBoolean("new")) { news = null; tell(""); return }; list = l; sig = s; news = n; if (w == n.getString("version")) { tell("ready"); return }; tell("new"); if (!asked) say(n.getString("version"))
    }
    /** From the mirror first; what broke off goes on at GitHub, which knows how to begin in the middle. */
    private fun fetch() {
        val n = news ?: return look(true); val size = n.getLong("size"); at.mkdirs(); val to = File(at, "coming-${n.getString("version")}"); at.listFiles()?.filter { it.name.startsWith("coming-") && it != to }?.forEach { it.delete() }
        if (at.usableSpace < size - to.length() + n.getLong("image") + (256L shl 20)) throw Wrong("There is not enough room on the phone")
        val awake = sh.getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "astraos:version"); awake.acquire(3 * 3_600_000L); part = -1
        try {
            val p = n.getJSONArray("places"); val all = (0 until p.length()).map { p.getString(it) }; var last: IOException? = null
            for (u in if (to.length() > 0) all.drop(1) + all.take(1) else all) { if (to.length() >= size) break; if (stop) break; try { bring(u, to, size) } catch (e: IOException) { Log.w(Shell.TAG, "$u: $e"); last = e } }
            if (stop) { tell(if (held) "comes" else "new", if (held) to.length().toFloat() / size else 0f); return }; if (to.length() < size) throw last ?: IOException("too short")
            val r = Rom.lay(to.path, list, sig, here, at.path) { f -> far(f, "lays"); !stop }; to.delete(); if (stop) { tell("new"); return }; if (r.isNotEmpty()) { Log.w(Shell.TAG, "laying down: $r"); throw Wrong("This is not what was signed") }
            tell("ready"); say(n.getString("version"))
        } finally { awake.release() }
    }
    private fun far(f: Float, state: String = "comes") { val k = (f * 200).toInt() + if (state == "comes") 0 else 1000; if (k != part) { part = k; tell(state, f) } }
    private fun bring(u: String, to: File, size: Long) {
        val git = u.startsWith("https://github.com/"); val from = if (git) to.length() else 0L; val c = open(u, from); try {
            val on = c.responseCode == 206; if (!on && c.responseCode != 200) throw IOException("${c.responseCode}"); RandomAccessFile(to, "rw").use { f -> var k = if (on) from else 0L; f.setLength(k); f.seek(k); val b = ByteArray(1 shl 18); val k0 = k; val t0 = System.nanoTime(); left = 0
                c.inputStream.use { i -> while (!stop) { val m = i.read(b); if (m < 0) break; k += m; if (k > size) { f.setLength(0); throw IOException("more than was signed") }; f.write(b, 0, m); val t = (System.nanoTime() - t0) / 1e9; if (t > 3 && k > k0) left = kotlin.math.ceil((size - k) / ((k - k0) / t) / 60).toInt().coerceIn(1, 999); far(k.toFloat() / size) } } }
        } finally { c.disconnect() }
    }
    private fun say(v: String) {
        val key = "$v ${Rom.waits(at.path)}"; if (key == told) return; told = key; val m = sh.getSystemService(NotificationManager::class.java); m.createNotificationChannel(NotificationChannel("versions", Rom.word("Updates"), NotificationManager.IMPORTANCE_DEFAULT))
        val to = PendingIntent.getActivity(sh, 1, Intent(sh, Pages::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)
        m.notify(1, Notification.Builder(sh, "versions").setSmallIcon(android.R.drawable.stat_sys_download_done).setContentTitle("astraOS $v").setContentText(Rom.word(if (Rom.waits(at.path).isEmpty()) "Update Now" else "The update is ready")).setContentIntent(to).setAutoCancel(true).build())
    }
    /** What was laid down for this phone when it was set up (`driver lay`). */
    private fun drivers() { val f = File("/oem/etc/astra/drivers.json"); if (!f.canRead()) return; runCatching { val a = JSONArray(f.readText()); val o = JSONArray(); for (i in 0 until a.length()) { val c = a.getJSONObject(i); val fit = c.opt("fit"); if (fit == "No") continue; o.put(JSONArray().put(c.getString("name")).put(fit is JSONObject && fit.has("Yes")).put(c.getString("words"))) }; sh.sys.say("parts" to o) }.onFailure { Log.w(Shell.TAG, "drivers: $it") } }
    private companion object { const val LIST = "https://github.com/tnuproject/astraos/releases/latest/download/mobile.manifest" }
}

/** Android's own way to "Software update" leads to the page of astraOS. */
class Pages : Activity() { override fun onCreate(b: Bundle?) { super.onCreate(b); Shell.now?.tell("page", "\"update\""); finish() } }
