package it.astraos.my

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.BatteryManager
import android.util.Base64
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.InputStream
import java.net.Inet4Address
import java.net.NetworkInterface
import java.net.ServerSocket
import java.nio.ByteBuffer
import java.util.concurrent.ConcurrentHashMap

fun may(vararg p: String) = p.all { ContextCompat.checkSelfPermission(Hub.app, it) == PackageManager.PERMISSION_GRANTED }

/** What the phone and one's computers say to each other: docs/phone.md. */
object Phone {
    @Volatile private var id = ""; @Volatile private var pcs: List<Peer> = emptyList(); private val said = ConcurrentHashMap<String, Long>(); private var told = ""
    /** How far the server's clock is ahead of ours: what is said has a time, and either clock may be wrong. */
    @Volatile private var ahead = 0L; private fun time() = System.currentTimeMillis() + ahead
    val streams = ConcurrentHashMap<String, Stream>()

    fun who(mine: String, all: List<Peer>, now: Long) { if (now > 0) ahead = now - System.currentTimeMillis(); id = mine; val old = pcs.map { it.id }.toSet(); pcs = all.filter { it.kind == "computer" }; if (pcs.any { it.id !in old }) hi(true) }
    fun gone() { pcs = emptyList(); streams.values.forEach { if (!it.direct) it.stop() } } // (what goes straight does not need the server)
    val there get() = pcs.isNotEmpty()

    // ---- closed for the server
    private fun key() = Hub.me!!.phone
    fun say(to: String, what: String, v: JSONObject = JSONObject()) { if (Hub.me == null || id.isEmpty()) return; v.put("do", what).put("at", time()).put("n", Keys.hex(Keys.random(8)))
        Hub.mine.say(JSONObject().put("to", to).put("t", "phone").put("v", Keys.close(key(), "phone $id $to", v.toString().toByteArray()))) }
    fun all(what: String, v: () -> JSONObject) { pcs.forEach { say(it.id, what, v()) } }
    fun hear(m: JSONObject) {
        val from = m.optString("from"); if (pcs.none { it.id == from } || Hub.me == null) return
        val v = runCatching { JSONObject(String(Keys.open(key(), "phone $from $id", m.getString("v")))) }.getOrNull() ?: return; val now = time()
        if (Math.abs(now - v.optLong("at")) > 300_000) { Log.i("the clocks of phone and computer are too far apart"); return }; said.entries.removeIf { now - it.value > 600_000 }; if (said.putIfAbsent(v.optString("n"), now) != null) return
        Hub.work.execute { runCatching { act(from, v) }.onFailure { Log.w("phone", it); if (v.has("re")) no(from, v, it.message ?: "") } }
    }
    private fun no(to: String, v: JSONObject, why: String) = say(to, "no", JSONObject().put("re", v.optInt("re")).put("why", why))

    private fun act(from: String, v: JSONObject) { when (v.optString("do")) {
        "look" -> { say(from, "hi", about()); Ears.here?.let { e -> say(from, "notes", JSONObject().put("all", JSONArray(e.all()))) } }
        "icons" -> v.optJSONArray("pkgs")?.let { l -> for (i in 0 until minOf(l.length(), 60)) icon(l.getString(i))?.let { say(from, "icon", JSONObject().put("pkg", l.getString(i)).put("full", it.first).put("png", it.second)) } }
        "dismiss" -> Ears.here?.dismiss(v.optString("key"))
        "act" -> Ears.here?.act(v.optString("key"), v.optInt("i"), v.optString("text"))
        "answer" -> Calls.answer(); "decline", "hangup" -> Calls.end(); "mute" -> Calls.mute(v.optBoolean("on"))
        "dial" -> if (!Calls.dial(v.optString("number"))) no(from, v, t("Allow calls in MyAstra on the phone."))
        "calls" -> if (!may(android.Manifest.permission.READ_CALL_LOG)) no(from, v, t("Allow calls in MyAstra on the phone.")) else say(from, "calls", JSONObject().put("list", Calls.recent(v.optInt("most", 100))).put("re", v.optInt("re")))
        "ring" -> ring(true); "quiet" -> ring(false)
        "photos" -> if (!Photos.may()) no(from, v, t("Allow photos in MyAstra on the phone.")) else say(from, "photos", Photos.list(v.optLong("since"), v.optLong("after")).put("re", v.optInt("re")))
        "photo" -> if (!Photos.may()) no(from, v, t("Allow photos in MyAstra on the phone.")) else Photos.open(v.optLong("id"), v.optBoolean("small"))?.let { (s, n) -> give(from, v, "photo", n, JSONObject()) { o -> s.use { copy(it, o) } } } ?: no(from, v, t("This photo is no longer available."))
        "sms" -> if (!Hub.flag("sms") || !Texts.can()) no(from, v, t("Text messages are turned off in MyAstra on the phone.")) else say(from, "sms", Texts.ask(v.optString("what"), v.optJSONObject("with") ?: JSONObject()).put("re", v.optInt("re")))
        "smsfile" -> if (!Hub.flag("sms") || !Texts.can()) no(from, v, t("Text messages are turned off in MyAstra on the phone.")) else Texts.file(v.optString("id"), v.optInt("i"))?.let { (s, n) -> give(from, v, "smsfile", n, JSONObject()) { o -> s.use { copy(it, o) } } } ?: no(from, v, t("This photo is no longer available."))
        "screen" -> if (!Hub.flag("screen")) no(from, v, t("Screen sharing is turned off in MyAstra on the phone.")) else Screen.want(from, v)
        "sound" -> if (!Tape.can || !Hub.flag("sound")) no(from, v, t("Sound of the phone is turned off in MyAstra on the phone.")) else Screen.want(from, v)
        "hand" -> if (!v.has("re")) Hand.heard(from, v) else if (!Hand.open(from, v)) no(from, v, "")
        "touch" -> Touch.here?.touch(v); "key" -> Touch.here?.key(v.optString("k")); "type" -> Touch.here?.type(v.optString("text"))
        "clip" -> Hub.ui { Hub.app.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("astraOS", v.optString("text"))) }
        "far" -> streams[v.optString("x")]?.far(); "got" -> streams[v.optString("x")]?.got(v.optLong("n")); "stop" -> streams.remove(v.optString("x"))?.stop()
    } }
    private fun copy(i: InputStream, o: (Int, ByteArray, Int) -> Unit) { val b = ByteArray(1 shl 18); while (true) { var k = 0; while (k < b.size) { val r = i.read(b, k, b.size - k); if (r < 0) break; k += r }; if (k > 0) o(0, b, k); if (k < b.size) break } }

    // ---- how the phone is
    private fun about(): JSONObject { val c = Hub.app; val i = c.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)); val n = c.getSystemService(ConnectivityManager::class.java).run { getNetworkCapabilities(activeNetwork) }; val a = c.getSystemService(AudioManager::class.java)
        val can = JSONArray(); if (Ears.here != null && Hub.flag("notes")) can.put("notes"); if (Calls.may() && Hub.flag("calls")) can.put("calls"); if (Photos.may() && Hub.flag("photos")) can.put("photos"); if (Hub.flag("screen")) can.put("screen"); if (Tape.can && Hub.flag("sound")) can.put("sound"); can.put("hand"); if (Touch.here != null) can.put("touch"); if (Contacts.may() && Hub.flag("contacts")) can.put("contacts"); if (Hub.flag("sms") && Texts.can()) can.put("sms")
        return JSONObject().put("name", Hub.name()).put("model", Net.model()).put("battery", i?.let { it.getIntExtra(BatteryManager.EXTRA_LEVEL, 0) * 100 / it.getIntExtra(BatteryManager.EXTRA_SCALE, 100) } ?: 0).put("charging", i != null && i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0)
            .put("net", when { n == null -> "none"; n.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "wifi"; n.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "mobile"; else -> "other" }).put("silent", a.ringerMode != AudioManager.RINGER_MODE_NORMAL).put("can", can).put("version", BuildConfig.VERSION_NAME) }
    /** To all computers, if something is different (or if it is wanted). */
    fun hi(always: Boolean = false) { if (!there) return; Hub.work.execute { runCatching { val v = about(); if (always || v.toString() != told) { told = v.toString(); all("hi") { JSONObject(told) } } }.onFailure { Log.w("hi", it) } } }
    private val icons = ConcurrentHashMap<String, Pair<Boolean, String>>()
    /** The app's own icon, as it is on the phone. */
    /** An icon of today is a ground and a sign on it: they go whole (true), and the computer gives them its own shape. */
    private fun icon(p: String): Pair<Boolean, String>? = icons[p] ?: runCatching { val d = Hub.app.packageManager.getApplicationIcon(p); val b = Bitmap.createBitmap(192, 192, Bitmap.Config.ARGB_8888); val c = Canvas(b); val full = d is android.graphics.drawable.AdaptiveIconDrawable && d.background != null; if (full) for (l in listOf((d as android.graphics.drawable.AdaptiveIconDrawable).background, d.foreground)) l?.run { setBounds(-48, -48, 240, 240); draw(c) } else { d.setBounds(0, 0, 192, 192); d.draw(c) }; full to png(b) }.getOrNull()?.also { icons[p] = it }
    fun png(b: Bitmap): String = ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray().let { Base64.encodeToString(it, Base64.NO_WRAP) }
    fun jpg(b: Bitmap, q: Int = 80): String = ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.JPEG, q, it) }.toByteArray().let { Base64.encodeToString(it, Base64.NO_WRAP) }

    // ---- where is it?
    private var bell: MediaPlayer? = null; private var loud = -1
    fun ring(on: Boolean): Unit = Hub.ui { val a = Hub.app.getSystemService(AudioManager::class.java); bell?.release(); bell = null; if (loud >= 0) { runCatching { a.setStreamVolume(AudioManager.STREAM_ALARM, loud, 0) }; loud = -1 }; if (!on) return@ui
        loud = a.getStreamVolume(AudioManager.STREAM_ALARM); runCatching { a.setStreamVolume(AudioManager.STREAM_ALARM, a.getStreamMaxVolume(AudioManager.STREAM_ALARM), 0) }
        bell = runCatching { MediaPlayer().apply { setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build()); setDataSource(Hub.app, RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM) ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)); isLooping = true; prepare(); start() } }.getOrNull()
        Hub.note(t("Here I am!"), t("Your computer is looking for this phone. Open MyAstra to stop the sound."), 4); android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ if (bell != null) ring(false) }, 45_000) }
    val ringing get() = bell != null

    // ---- streams
    fun bytes(b: ByteArray) {}
    /** Opens a stream for the computer that asked, and fills it. */
    fun give(to: String, v: JSONObject, what: String, size: Long, more: JSONObject, live: Boolean = false, fill: (((Int, ByteArray, Int) -> Unit)) -> Unit): Stream {
        val s = Stream(to, live); streams[s.x] = s; say(to, "stream", more.put("re", v.optInt("re")).put("x", s.x).put("what", what).put("size", size).put("addrs", JSONArray(addrs())).put("port", s.port))
        Hub.work.execute { try { if (s.ready()) Awake.during { fill(s::put); s.put(9, ByteArray(0), 0); s.finish() } else Log.i("nobody came for ${s.x}") } catch (e: Exception) { Log.w("stream", e) } finally { streams.remove(s.x); s.stop() } }; return s
    }
    fun addrs() = NetworkInterface.getNetworkInterfaces().toList().filter { it.isUp && !it.isLoopback }.flatMap { it.inetAddresses.toList() }.filter { it is Inet4Address || !it.isLinkLocalAddress }.map { it.hostAddress!!.substringBefore('%') }.take(8)

    class Stream(private val to: String, private val live: Boolean) {
        val x: String = Keys.hex(Keys.random(8)); private val key = Keys.hkdf(Hub.me!!.phone, "stream $x"); private val door = ServerSocket(0, 8).apply { soTimeout = 15_000 }; val port: Int = door.localPort; private val gate = Object(); private var out: DataOutputStream? = null; private var far = false; @Volatile var over = false; private set; private var i = 0L; private var sent = 0L; private var sure = 0L
        init { Hub.work.execute { try { while (!over && out == null) { val c = door.accept(); c.tcpNoDelay = true; c.soTimeout = 3000; val b = ByteArray(40); if (runCatching { java.io.DataInputStream(c.getInputStream()).readFully(b) }.isFailure) { runCatching { c.close() }; continue }; if (Keys.hex(b.copyOf(8)) == x && java.security.MessageDigest.isEqual(b.copyOfRange(8, 40), Keys.hmac(key, "here".toByteArray()))) synchronized(gate) { if (far) c.close() else { out = DataOutputStream(c.getOutputStream().buffered(1 shl 18)); gate.notifyAll() } } else c.close() } } catch (_: Exception) {} finally { runCatching { door.close() } } } }
        /** Waits until the computer is there, on one way or the other. */
        fun ready(): Boolean = synchronized(gate) { val end = System.currentTimeMillis() + 15_000; while (!over && out == null && !far) { val w = end - System.currentTimeMillis(); if (w <= 0) break; gate.wait(w) }; !over && (out != null || far) }
        fun far() = synchronized(gate) { if (out == null) { far = true; gate.notifyAll() } }
        val direct get() = out != null
        fun got(n: Long) = synchronized(gate) { sure = maxOf(sure, n); gate.notifyAll() }
        /** Is the way so full that a picture of the film should be left out? */
        val full get() = far && sent - sure > (1 shl 20) || over
        @Synchronized fun put(f: Int, b: ByteArray, n: Int) { if (over) throw java.io.IOException("over"); val p = Keys.spot(f, i++); val c = Keys.seal(key, p, "stream", b, 0, n)
            val o = out; if (o != null) { try { o.writeInt(12 + c.size); o.write(p); o.write(c); if (live || f != 0) o.flush() } catch (e: Exception) { stop(); throw e } }
            else { synchronized(gate) { val most = if (live) 2L shl 20 else 1L shl 20; // (more than a slow line carries in 25 seconds, and its beat does not come through)
                val end = System.currentTimeMillis() + 60_000; while (!over && sent - sure > most) { if (System.currentTimeMillis() > end) { stop(); break }; gate.wait(500) } }; if (over) throw java.io.IOException("over"); if (!Hub.mine.send(to.toByteArray() + Keys.unhex(x) + p + c)) { stop(); throw java.io.IOException("the line is gone") }; sent += c.size } }
        fun finish() { runCatching { out?.flush() } }
        fun stop() { over = true; synchronized(gate) { gate.notifyAll() }; runCatching { door.close() }; runCatching { out?.close() } }
    }
}

/** While something is on its way the phone does not fall asleep, and its Wi-Fi neither. */
object Awake {
    private val cpu by lazy { Hub.app.getSystemService(android.os.PowerManager::class.java).newWakeLock(android.os.PowerManager.PARTIAL_WAKE_LOCK, "astra:stream").apply { setReferenceCounted(true) } }
    @Suppress("DEPRECATION") private val wifi by lazy { Hub.app.getSystemService(android.net.wifi.WifiManager::class.java).createWifiLock(android.net.wifi.WifiManager.WIFI_MODE_FULL_HIGH_PERF, "astra:stream").apply { setReferenceCounted(true) } }
    fun <T> during(f: () -> T): T { val a = runCatching { cpu.acquire(30 * 60_000L) }.isSuccess; val b = runCatching { wifi.acquire() }.isSuccess; try { return f() } finally { if (a) runCatching { cpu.release() }; if (b) runCatching { wifi.release() } } }
}
