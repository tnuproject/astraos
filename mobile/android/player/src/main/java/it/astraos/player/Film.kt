package it.astraos.player

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.SurfaceTexture
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadataRetriever
import android.media.MediaPlayer
import android.os.PowerManager
import android.util.Log
import android.view.Surface
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/** A texture that Android draws into; what is in it is shown by the app under a name. */
class Glass(private val name: String, private val ready: (Surface, SurfaceTexture) -> Unit) {
    /** So many pictures have come. */
    @Volatile var n = 0
    @Volatile var w = 0; @Volatile var h = 0; private var st: SurfaceTexture? = null; private var sf: Surface? = null; private val m = FloatArray(16); @Volatile private var over = false
    init { Run.does { val t = Engine.film(name, true); if (t != 0) { val s = SurfaceTexture(t); st = s; s.setOnFrameAvailableListener({ x -> Run.does { if (!over) { try { x.updateTexImage(); x.getTransformMatrix(m); val ok = Engine.shown(name, w, h, m); if (n++ == 0 || !ok && n % 200 == 1) Log.i("Lyra", "$name: picture $n of $w x $h, ${if (ok) "shown" else "not shown"}") } catch (e: RuntimeException) { if (n++ % 200 == 0) Log.w("Lyra", "$name: $e") } } } }, Run.board); val f = Surface(s); sf = f; Hands.main.post { if (!over) ready(f, s) } } } }
    fun end() { over = true; Run.does { sf?.release(); st?.release(); Engine.film(name, false) } }
}

/** A film may have the screen for itself: on its side, without the bars; and while one is seen, the phone does not fall asleep. */
object Screen {
    private val seen = HashSet<Any>(); private var side = ""; private var bare = false
    fun wake(who: Any, on: Boolean) { Hands.main.post { if (on) seen.add(who) else seen.remove(who); lay() } }
    /** {side: "wide" | "high" | "", bare: whether it is without the bars} */
    fun ask(w: JSONObject): Any? { Hands.main.post { side = w.optString("side"); bare = w.optBoolean("bare"); lay() }; return true }
    fun lay() { val a = Run.seen ?: return; val f = android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON; if (seen.isNotEmpty()) a.window.addFlags(f) else a.window.clearFlags(f)
        val o = when (side) { "wide" -> android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE; "high" -> android.content.pm.ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT; else -> android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED }; if (was || side.isNotEmpty()) { was = side.isNotEmpty(); if (a.requestedOrientation != o) a.requestedOrientation = o }
        val i = a.window.insetsController ?: return; val t = android.view.WindowInsets.Type.systemBars(); if (bare) { i.systemBarsBehavior = android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE; i.hide(t); gone = true } else if (gone) { gone = false; i.show(t) } }
    private var was = false; private var gone = false
}

/** Plays music and films, and shows what the camera sees. It is spoken to like the player of the computer (mpv). */
class Film(private val id: Int, private val name: String) : Hands.Reel {
    private var p: MediaPlayer? = null; private var eye: Eye? = null; private var glass: Glass? = null; private var pane: Surface? = null
    private var start = 0.0; private var paused = false; private var vol = 1f; private var mute = false; private var speed = 1f; private var path = ""; private var ready = false; private var ended = false; private var list = JSONArray(); private var lamp = false; private var heads = mapOf<String, String>()
    private val am = Hands.app.getSystemService(AudioManager::class.java); private var focus: AudioFocusRequest? = null
    private val tick = object : Runnable { override fun run() { val m = p ?: return; if (!ready) return; runCatching { Hands.prop(id, "time-pos", m.currentPosition / 1000.0); if (m.isPlaying) Hands.main.postDelayed(this, 250) } } }
    private val loud = object : BroadcastReceiver() { override fun onReceive(c: Context?, i: Intent?) { hold(true) } }; private var hears = false

    override fun does(c: JSONArray) { when (c.getString(0)) {
        "loadfile" -> load(c.getString(1)); "stop" -> end(); "quit" -> { end(); glass?.end(); glass = null; pane = null }
        "seek" -> { val m = p; if (m != null && ready) { val at = c.getDouble(1) + if (c.optString(2).contains("absolute")) 0.0 else m.currentPosition / 1000.0; ended = false; m.seekTo((at * 1000).toLong().coerceIn(0, maxOf(0, m.duration).toLong()), MediaPlayer.SEEK_CLOSEST) } }
        "set_property" -> set(c.getString(1), c.opt(2))
        "screenshot-to-file" -> shot(c.getString(1)); "frame-step" -> step(1); "frame-back-step" -> step(-1)
        "sub-add" -> { val m = p; if (m != null) runCatching { val f = c.getString(1); m.addTimedTextSource(f, "application/x-subrip"); tracks(); m.trackInfo.indexOfLast { it.trackType == MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_TIMEDTEXT }.let { if (it >= 0) { m.selectTrack(it); Hands.prop(id, "sid", it + 1) } } }.onFailure { Log.w("Lyra", "subtitles: $it") } }
    } }
    private fun step(d: Int) { hold(true); val m = p ?: return; if (ready) m.seekTo((m.currentPosition + d * 40).toLong().coerceAtLeast(0), MediaPlayer.SEEK_CLOSEST) }
    private fun set(k: String, v: Any?) { when (k) {
        "start" -> start = "$v".toDoubleOrNull() ?: 0.0; "pause" -> hold(v == true)
        "volume" -> { vol = ((v as? Number)?.toFloat() ?: 100f).coerceIn(0f, 100f) / 100; noise(); Hands.prop(id, "volume", vol * 100) } "mute" -> { mute = v == true; noise(); Hands.prop(id, "mute", mute) }
        "speed" -> { speed = ((v as? Number)?.toFloat() ?: 1f).coerceIn(0.25f, 4f); fast(); Hands.prop(id, "speed", speed) }
        "sid", "aid" -> pick(k, (v as? Number)?.toInt() ?: 0)
        // ("Cookie: a=b,Referer: https://…", as mpv has it)
        "http-header-fields" -> heads = "$v".split(Regex(",(?=[A-Za-z-]+: )")).filter { ": " in it }.associate { it.substringBefore(": ").trim() to it.substringAfter(": ").trim() }
        "loop-file" -> p?.isLooping = "$v" == "inf" || "$v" == "yes"
        "stream-record" -> { val f = "$v"; if (f.isEmpty() || v == JSONObject.NULL) eye?.endFilm() else eye?.film(f) } "lamp" -> { lamp = v == true || v == "stay"; eye?.lamp(lamp, v == "stay") } "tint" -> { eye?.tint((v as? Number)?.toInt() ?: 0) } "video-zoom" -> eye?.zoom((v as? Number)?.toFloat() ?: 1f)
    } }
    private fun noise() { val x = if (mute) 0f else vol * vol; p?.setVolume(x, x) }
    /** (to say how fast is also to say: go) */
    private fun fast() { val m = p ?: return; if (ready && !paused && !ended) runCatching { m.playbackParams = m.playbackParams.setSpeed(speed) } }
    fun hold(on: Boolean) {
        paused = on; eye?.let { it.still(on); return }; val m = p; if (m != null && ready) { if (on) { if (m.isPlaying) m.pause() } else if (heard()) { if (ended) { ended = false; m.seekTo(0) }; m.start(); fast(); Hands.main.removeCallbacks(tick); Hands.main.post(tick) } else paused = true }
        Hands.prop(id, "pause", paused); Screen.wake(this, name.isNotEmpty() && !paused && p != null)
    }
    /** Somebody else wants to be heard (a call): then this waits, and goes on afterwards. */
    private var waits = false
    private fun heard(): Boolean {
        if (focus == null) focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(sort()).setOnAudioFocusChangeListener({ k -> when (k) { AudioManager.AUDIOFOCUS_LOSS -> { waits = false; hold(true) } AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> { waits = !paused; hold(true) } AudioManager.AUDIOFOCUS_GAIN -> if (waits) { waits = false; hold(false) } } }, Hands.main).build()
        if (!hears) { hears = true; Hands.app.registerReceiver(loud, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), Context.RECEIVER_NOT_EXPORTED) }; return am.requestAudioFocus(focus!!) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
    }
    private fun sort() = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(if (name.isEmpty()) AudioAttributes.CONTENT_TYPE_MUSIC else AudioAttributes.CONTENT_TYPE_MOVIE).build()
    private fun wrong(e: Any?) { Log.w("Lyra", "$path: $e"); Hands.say(id, JSONObject().put("event", "end-file").put("reason", "error")) }

    private fun end() { Screen.wake(this, false); Hands.main.removeCallbacks(tick); p?.release(); p = null; ready = false; ended = false; eye?.end(); eye = null; focus?.let { am.abandonAudioFocusRequest(it) }; focus = null; if (hears) { hears = false; runCatching { Hands.app.unregisterReceiver(loud) } } }
    private fun load(what: String) {
        end(); path = what; val seen = what.startsWith("camera:") || what.startsWith("av:"); if (name.isEmpty()) return open(null); val g = pane; if (g != null) return open(g)
        if (glass == null) glass = Glass(name) { s, t -> pane = s; if (path.isNotEmpty() && p == null && eye == null) { if (seen) t.setDefaultBufferSize(1920, 1080); tex = t; open(s) } }
    }
    private var tex: SurfaceTexture? = null
    private fun open(s: Surface?) {
        if (path.startsWith("camera:") || path.startsWith("av:")) { val g = glass; val t = tex; if (s != null && g != null && t != null) eye = Eye(path.substringAfter(':'), s, t, g, { k, v -> Hands.prop(id, k, v) }, ::wrong).also { it.lamp(lamp) }; return }
        val m = MediaPlayer(); p = m; try {
            m.setAudioAttributes(sort()); m.setWakeMode(Hands.app, PowerManager.PARTIAL_WAKE_LOCK); if (path.startsWith("http")) m.setDataSource(Hands.app, android.net.Uri.parse(path), if (heads.isEmpty()) Web.memory(path) else heads) else m.setDataSource(path); if (s != null) m.setSurface(s)
            m.setOnVideoSizeChangedListener { _, w, h -> glass?.let { it.w = w; it.h = h }; Hands.prop(id, "dwidth", w); Hands.prop(id, "dheight", h) }
            m.setOnPreparedListener { if (p != m) return@setOnPreparedListener; ready = true; Hands.prop(id, "duration", maxOf(0, m.duration) / 1000.0); if (start > 0) m.seekTo((start * 1000).toLong(), MediaPlayer.SEEK_CLOSEST); start = 0.0; noise(); tracks(); Hands.say(id, JSONObject().put("event", "file-loaded")); hold(paused); Hands.main.post(tick) }
            m.setOnCompletionListener { ended = true; paused = true; Screen.wake(this, false); Hands.prop(id, "time-pos", maxOf(0, m.duration) / 1000.0); Hands.prop(id, "pause", true); Hands.prop(id, "eof-reached", true) }
            m.setOnSeekCompleteListener { Hands.main.removeCallbacks(tick); tick.run() }
            m.setOnInfoListener { _, k, _ -> if (k == MediaPlayer.MEDIA_INFO_BUFFERING_START || k == MediaPlayer.MEDIA_INFO_BUFFERING_END) Hands.prop(id, "paused-for-cache", k == MediaPlayer.MEDIA_INFO_BUFFERING_START); false }
            m.setOnTimedTextListener { _, t -> Hands.prop(id, "sub-text", t?.text?.trim() ?: "") }
            m.setOnErrorListener { _, a, b -> ready = false; wrong("$a $b"); true }; m.prepareAsync()
        } catch (e: Exception) { m.release(); p = null; wrong(e) }
    }
    private fun kind(t: MediaPlayer.TrackInfo) = when (t.trackType) { MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_VIDEO -> "video"; MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_AUDIO -> "audio"; MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_TIMEDTEXT, MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_SUBTITLE -> "sub"; else -> "" }
    private fun tracks() { val m = p ?: return; runCatching {
        val on = setOf(m.getSelectedTrack(MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_AUDIO), m.getSelectedTrack(MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_VIDEO), m.getSelectedTrack(MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_TIMEDTEXT)); list = JSONArray()
        m.trackInfo.forEachIndexed { i, t -> val k = kind(t); if (k.isNotEmpty()) list.put(JSONObject().put("id", i + 1).put("type", k).put("lang", t.language?.takeIf { it != "und" } ?: "").put("title", "").put("selected", i in on)) }; Hands.prop(id, "track-list", list)
        for ((k, n) in listOf("aid" to MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_AUDIO, "sid" to MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_TIMEDTEXT)) Hands.prop(id, k, m.getSelectedTrack(n) + 1)
    } }
    private fun pick(k: String, n: Int) { val m = p ?: return; if (!ready) return; runCatching { if (n > 0) m.selectTrack(n - 1) else if (k == "sid") { val o = m.getSelectedTrack(MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_TIMEDTEXT); if (o >= 0) m.deselectTrack(o); Hands.prop(id, "sub-text", "") } }.onFailure { Log.w("Lyra", "track $n: $it") }; tracks() }
    private fun shot(to: String) {
        val e = eye; if (e != null) return e.shoot(to); val at = p?.takeIf { ready }?.currentPosition ?: return; val f = path
        Hands.slow.execute { runCatching { val r = MediaMetadataRetriever(); try { if (f.startsWith("http")) r.setDataSource(f, heads) else r.setDataSource(f); r.getFrameAtTime(at * 1000L, MediaMetadataRetriever.OPTION_CLOSEST)?.let { b -> File(to).outputStream().use { o -> b.compress(if (to.endsWith(".png")) android.graphics.Bitmap.CompressFormat.PNG else android.graphics.Bitmap.CompressFormat.JPEG, 94, o) } } } finally { r.release() } }.onFailure { Log.w("Lyra", "picture: $it") } }
    }
}
