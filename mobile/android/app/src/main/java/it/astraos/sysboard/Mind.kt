package it.astraos.sysboard

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.MediaRecorder
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.PowerManager
import android.os.Process
import android.provider.AlarmClock
import android.provider.ContactsContract
import android.provider.Settings
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.security.MessageDigest
import kotlin.math.sqrt

/** The way to Miria for the apps of the system: "Translate" gives her words and reads what she makes of them. Nobody else gets in, and
 *  nothing of it is kept. */
class MindDoor : ContentProvider() {
    override fun onCreate() = true
    override fun call(what: String, with: String?, more: Bundle?): Bundle? {
        val sh = Shell.now ?: return null; val uid = Binder.getCallingUid(); val pass = Binder.clearCallingIdentity()
        try { if (sh.enter.app(uid)?.ours != true) return null; val m = sh.mind.state(); val r = when (what) {
            "state" -> m; "get" -> { sh.main.post { sh.mind.act("get first") }; m }; "stop-get" -> { sh.main.post { sh.mind.act("stop") }; m }
            "do" -> JSONObject(Engine.turn("do", JSONObject(with ?: "{}").put("mind", m).toString()) ?: "{}"); "look", "stop" -> JSONObject(Engine.turn(what, with ?: "{}") ?: "{}"); else -> return null }
            return Bundle().apply { putString("is", r.toString()) } } catch (e: Exception) { Log.w(Shell.TAG, "mind: $e"); return null } finally { Binder.restoreCallingIdentity(pass) }
    }
    override fun query(u: Uri, a: Array<String>?, s: String?, b: Array<String>?, o: String?) = null
    override fun getType(u: Uri): String? = null
    override fun insert(u: Uri, v: ContentValues?): Uri? = null
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
}

/** What Miria needs of the phone: her model is fetched (only when somebody asks for it), the microphone is listened to, a page of the
 *  web is looked at. The thinking itself is in the engine (mobile/sysboard/src/miria.rs). */
class Mind(private val sh: Shell) {
    /** The same ones as on the computer (sysboard/src/models.rs). */
    private class Part(val id: String, val name: String, val url: String, val size: Long, val sum: String)
    private val hub = "https://huggingface.co"
    private val parts = listOf(
        Part("light", "light.gguf", "$hub/unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf", 1280835840, "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223"),
        Part("medium", "medium.gguf", "$hub/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf", 2740937888, "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4"),
        Part("ear", "ear.bin", "$hub/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q5_1.bin", 190085487, "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb"))
    private val dir = File(sh.createDeviceProtectedStorageContext().filesDir, "mind")
    @Volatile private var comes = ""; @Volatile private var at = 0.0; @Volatile private var goes = false; @Volatile private var stop = false
    private fun file(p: Part) = File(dir, p.name)
    private fun web() = Settings.Secure.getInt(sh.contentResolver, "astra_miria_web", 1) != 0
    private fun mic() = sh.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    fun begin() { dir.mkdirs(); tell() }
    private fun tell() = sh.sys.say("mind" to state())
    /** What is here, what is still to come and how far that is. */
    fun state(): JSONObject {
        val here = parts.filter { file(it).exists() }.map { it.id }; val minds = here.filter { it != "ear" }; val which = sh.store().getString("mind", "light").let { if (it in minds) it else minds.firstOrNull() ?: "" }; val both = parts.filter { it.id != "medium" && it.id !in here }
        return JSONObject().put("bin", "/system/system_ext/bin/miria").put("dir", dir.path).put("here", JSONArray(minds)).put("which", which).put("best", "light").put("size", (both.sumOf { it.size } / 1000000).toInt()).put("at", at).put("goes", goes).put("comes", comes).put("web", web()).put("ear", "ear" in here).put("mic", mic())
    }

    fun act(what: String) { val w = what.substringAfter(' ', ""); when (what.substringBefore(' ')) {
        "get" -> get(w); "stop" -> stop = true; "here" -> tell()
        "drop" -> { parts.firstOrNull { it.id == w }?.let { file(it).delete(); File(dir, it.name + ".part").delete() }; at = 0.0; tell() }
        "pick" -> { sh.store().edit().putString("mind", w).apply(); tell() }
        "web" -> { Settings.Secure.putInt(sh.contentResolver, "astra_miria_web", w.toIntOrNull() ?: 1); tell() }
        "look" -> Thread { sh.say("looked", runCatching { look(w) }.getOrElse { Log.w(Shell.TAG, "the web: $it"); "" }) }.start()
        // (our own question was answered with yes: there is no window of Android's that asks a second time)
        "mic-quiet" -> Hidden.call(sh.packageManager, "grantRuntimePermission", sh.packageName, android.Manifest.permission.RECORD_AUDIO, Process.myUserHandle())
        "mic" -> { Hidden.call(sh.packageManager, "grantRuntimePermission", sh.packageName, android.Manifest.permission.RECORD_AUDIO, Process.myUserHandle()); tell(); if (mic()) sh.tell("mic", "null") }
        "hear" -> hear(); "enough" -> ends = 1; "quiet" -> ends = 2
    } }

    // ---- fetching
    /** The one that is asked for; the first time what she hears with comes along. */
    private fun get(id: String) {
        val first = id == "first"; if (goes) return; val l = parts.filter { (it.id == id || first && it.id != "medium") && !file(it).exists() }; if (l.isEmpty()) return; goes = true; stop = false; comes = if (first) "light" else id; at = 0.0; tell()
        Thread {
            val lock = sh.getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "astra:mind"); lock.acquire(6 * 3600_000L); val all = l.sumOf { it.size }; var done = 0L; var end = 0.0
            for (p in l) { val base = done; end = try { part(p) { n -> val f = (base + n).toDouble() / all; if (f - at >= 0.005 || f < at) { at = Math.round(f * 1000) / 1000.0; tell() } } } catch (e: Exception) { Log.w(Shell.TAG, "${p.id} did not come: $e"); -1.0 }; if (end != 0.0) break; done += p.size }
            if (stop) end = 0.0; goes = false; at = end; if (end == 0.0) comes = ""; tell(); runCatching { lock.release() }
        }.start()
    }
    /** 0: it is here and it is the right one, -1: it did not arrive, -2: there is no room. What came of it stays for the next time. */
    private fun part(p: Part, far: (Long) -> Unit): Double {
        val f = File(dir, p.name + ".part"); if (dir.usableSpace < p.size - f.length() + (1L shl 30)) return -2.0; var tries = 0
        while (f.length() < p.size) {
            if (stop) return -1.0; val had = f.length()
            try {
                val c = URL(p.url).openConnection() as HttpURLConnection; c.connectTimeout = 20_000; c.readTimeout = 40_000; c.setRequestProperty("User-Agent", AGENT); if (had > 0) c.setRequestProperty("Range", "bytes=$had-")
                val code = c.responseCode; if (code != 200 && code != 206) throw IOException("answer $code")
                RandomAccessFile(f, "rw").use { o -> if (code == 206) o.seek(had) else o.setLength(0); c.inputStream.use { i -> val b = ByteArray(1 shl 18); while (!stop) { val n = i.read(b); if (n < 0) break; o.write(b, 0, n); far(o.filePointer) } } }; c.disconnect()
            } catch (e: IOException) { if (f.length() <= had && ++tries > 6) throw e; for (n in 0 until 30) { if (stop) return -1.0; Thread.sleep(100) } }
        }
        val m = MessageDigest.getInstance("SHA-256"); f.inputStream().use { i -> val b = ByteArray(1 shl 20); while (true) { val n = i.read(b); if (n < 0) break; m.update(b, 0, n) } }
        if (m.digest().joinToString("") { "%02x".format(it) } != p.sum) { f.delete(); throw IOException("not what it should be") }
        return if (f.renameTo(file(p))) 0.0 else -1.0
    }
    private fun look(q: String): String { val c = URL("https://html.duckduckgo.com/html/?q=" + URLEncoder.encode(q, "UTF-8")).openConnection() as HttpURLConnection; c.connectTimeout = 6000; c.readTimeout = 8000; c.setRequestProperty("User-Agent", AGENT); return try { if (c.responseCode != 200) "" else c.inputStream.use { String(it.readNBytes(400_000), Charsets.UTF_8) } } finally { c.disconnect() } }

    // ---- hearing
    /** 0: goes on, 1: it is enough, 2: forget it */
    @Volatile private var ends = 2
    /** What is heard is for the keyboard. */
    @Volatile private var types = false
    /** Speaking instead of writing, with the same ear: nothing of it leaves the phone. */
    fun dictate(w: String) { when (w) { "on" -> { if (!File(dir, "ear.bin").exists()) { sh.keys("said", "\"\""); sh.tell("page", "\"miria\""); return }; if (!mic()) act("mic-quiet"); types = true; sh.keys("loud", "0"); Sounds.play(sh, "listen"); hear() }; "enough" -> ends = 1; else -> hush() } }
    fun hush() { if (types) { ends = 2; types = false } }
    /** Listens until the voice is done: a pause after it, or the button. Nothing is kept: the file goes once it was understood. */
    private fun hear() {
        if (!mic()) { if (types) sh.keys("said", "\"\"") else sh.say("heard", ""); types = false; return }; ends = 0; val keys = types
        Thread {
            val rate = 16000; val step = rate / 25; var file: File? = null
            try {
                val r = AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, maxOf(AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), step * 8))
                val all = java.io.ByteArrayOutputStream(); val b = ShortArray(step); var floor = 0.0; var spoke = 0; var still = 0; var n = 0; r.startRecording()
                try {
                    // (25 steps in a second: a pause of 1.3 s after some words, 7 s without any, 30 s at most)
                    while (ends == 0 && n < 750) {
                        val k = r.read(b, 0, step); if (k <= 0) break; n++; var s = 0.0; for (i in 0 until k) { all.write(b[i].toInt() and 255); all.write(b[i].toInt() shr 8 and 255); s += b[i].toDouble() * b[i] }
                        val v = sqrt(s / k); floor = if (n == 1) v else if (v < floor) v else floor + (v - floor) * 0.01; if (v > maxOf(floor * 3, 260.0)) { spoke++; still = 0 } else still++
                        if (n % 2 == 0) "%.2f".format(java.util.Locale.ROOT, minOf(1.0, v / 4000)).let { if (keys) sh.keys("loud", it) else sh.tell("loud", it) }; if (spoke >= 6 && still > 32 || spoke < 6 && n > 175) break
                    }
                } finally { r.stop(); r.release() }
                if (ends != 2 && spoke >= 6) { file = File(dir, "said.wav"); val d = all.toByteArray(); file.outputStream().use { o -> o.write(head(d.size, rate)); o.write(d) } }
            } catch (e: Exception) { Log.w(Shell.TAG, "the microphone: $e") }
            if (ends != 2) { if (keys) { Sounds.play(sh, "done"); sh.keys("said", JSONObject.quote(file?.path ?: "")) } else sh.say("heard", file?.path ?: "") }; ends = 2; types = false
        }.start()
    }
    private fun head(n: Int, rate: Int): ByteArray { val b = java.nio.ByteBuffer.allocate(44).order(java.nio.ByteOrder.LITTLE_ENDIAN); b.put("RIFF".toByteArray()).putInt(36 + n).put("WAVEfmt ".toByteArray()).putInt(16).putShort(1).putShort(1).putInt(rate).putInt(rate * 2).putShort(2).putShort(16).put("data".toByteArray()).putInt(n); return b.array() }

    // ---- what other apps do for her
    fun timer(s: String) = start(Intent(AlarmClock.ACTION_SET_TIMER).putExtra(AlarmClock.EXTRA_LENGTH, s.toIntOrNull() ?: 60).putExtra(AlarmClock.EXTRA_SKIP_UI, true))
    fun alarm(s: String) = start(Intent(AlarmClock.ACTION_SET_ALARM).putExtra(AlarmClock.EXTRA_HOUR, s.substringBefore(':').toIntOrNull() ?: 7).putExtra(AlarmClock.EXTRA_MINUTES, s.substringAfter(':').toIntOrNull() ?: 0).putExtra(AlarmClock.EXTRA_SKIP_UI, true))
    fun way(s: String) = start(Intent(Intent.ACTION_VIEW, Uri.parse("geo:0,0?q=${Uri.encode(s)}")))
    private fun start(i: Intent) { runCatching { sh.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.onFailure { Log.w(Shell.TAG, "$i: $it"); says("wrong", "") } }
    private fun says(what: String, of: String) = sh.tell("says", JSONArray(listOf(what, of)).toString())
    /** The number is shown in the phone app, whoever asked presses the button. */
    fun call(who: String) { Thread {
        val digits = who.filter { it.isDigit() || it == '+' }; var name = who; var no: String? = digits.takeIf { it.length >= 3 && who.none(Char::isLetter) }
        if (no == null) runCatching { sh.contentResolver.query(Uri.withAppendedPath(ContactsContract.CommonDataKinds.Phone.CONTENT_FILTER_URI, Uri.encode(who)), arrayOf(ContactsContract.CommonDataKinds.Phone.NUMBER, ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME), null, null, "${ContactsContract.CommonDataKinds.Phone.IS_SUPER_PRIMARY} DESC")?.use { if (it.moveToFirst()) { no = it.getString(0); name = it.getString(1) ?: who } } }.onFailure { Log.w(Shell.TAG, "contacts: $it") }
        val n = no; if (n == null) says("nobody", who) else { says("call", name); sh.main.postDelayed({ start(Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", n, null))) }, 700) }
    }.start() }
    companion object { const val AGENT = "Mozilla/5.0 (Android 17; Mobile) Miria/27" }
}
