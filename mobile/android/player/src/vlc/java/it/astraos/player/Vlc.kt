package it.astraos.player

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.graphics.SurfaceTexture
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Handler
import android.os.HandlerThread
import android.os.PowerManager
import android.util.Log
import java.io.File
import java.util.concurrent.FutureTask
import org.json.JSONArray
import org.json.JSONObject
import org.videolan.libvlc.LibVLC
import org.videolan.libvlc.Media
import org.videolan.libvlc.MediaPlayer
import org.videolan.libvlc.interfaces.IMedia
import org.videolan.libvlc.interfaces.IVLCVout

/**
 * libVLC by VideoLAN, for the app "VLC (for astraOS)" on phones (the flavour "vlc" of the player; the others do not have it).
 * It is asked with the same words as the program that stands beside the app on a computer (bin/engine.py there): {do: "open", path, start,
 * more, n}, "pause", "seek"...; and says by itself, as "news", how far it is ("at"), what it plays is made of ("made"), that a list
 * has opened up ("list") and that it is over ("over").
 */
class Vlc : Hands.More {
    private val own = HandlerThread("vlc").apply { start() }; private val on = Handler(own.looper)
    private var lib: LibVLC? = null; private var mp: MediaPlayer? = null; private var media: Media? = null; private var glass: Glass? = null; @Volatile private var tex: SurfaceTexture? = null
    private var path = ""; private var n = 0; private var a: Double? = null; private var b: Double? = null; private var over = true; private var equal: MediaPlayer.Equalizer? = null; private var told = ""; private var said = ""; private var beats = 0
    private var loud = 100; private var mute = false; private var words = 100; private var film = false; private var length = 0L; private var pauses = false; private var tried = 0

    override fun ask(w: JSONObject): Any? { val t = FutureTask { does(w) }; on.post(t); return try { t.get() } catch (e: java.util.concurrent.ExecutionException) { throw e.cause as? Exception ?: e } }
    private fun news(o: JSONObject) { val s = o.toString(); Run.does { Engine.tell("news", s) } }
    private fun say(what: String) = JSONObject().put("on", what).put("n", n)

    private fun begin(size: Int) {
        if (mp != null && size == words) return; words = size; end()
        val l = LibVLC(Hands.app, arrayListOf("--no-video-title-show", "--no-snapshot-preview", "--no-osd", "--sub-autodetect-file", "--sub-text-scale=${size.coerceIn(50, 200)}", "--audio-time-stretch", "--vout=gles2,none")); l.setUserAgent("VLC (for astraOS)", "VLC/${LibVLC.version().substringBefore(' ')}"); lib = l
        val p = MediaPlayer(l); mp = p; p.setEventListener { e -> on.post { heard(p, e.type) } }; if (glass == null) glass = Glass("vlc") { _, t -> tex = t }
        // (VLC wants to know where the picture goes before it begins)
        val t = System.nanoTime(); while (tex == null && System.nanoTime() - t < 1_500_000_000) Thread.sleep(8); shows(p)
    }
    private fun end() { mp?.let { p -> p.setEventListener(null); runCatching { p.stop(); p.vlcVout.detachViews() }; p.release() }; mp = null; media?.release(); media = null; lib?.release(); lib = null }
    /** The picture goes into the texture that the app shows; VLC says how large it is and gets it as large. */
    private fun shows(p: MediaPlayer) { val t = tex ?: return; val o = p.vlcVout; if (o.areViewsAttached()) return; t.setDefaultBufferSize(1280, 720); o.setVideoSurface(t); o.setWindowSize(1280, 720)
        o.attachViews(IVLCVout.OnNewVideoLayoutListener { v, w, h, sw, sh, num, den -> if (w * h == 0 || sw * sh == 0) return@OnNewVideoLayoutListener; val wide = if (num > 0 && den > 0) sw.toLong() * num / den else sw.toLong(); val k = minOf(1.0, 2560.0 / maxOf(wide.toInt(), sh)); val (x, y) = maxOf(2, (wide * k).toInt()) to maxOf(2, (sh * k).toInt()); t.setDefaultBufferSize(x, y); v.setWindowSize(x, y); shape = x to y; lay() }) }
    @Volatile private var shape = 0 to 0; private var ratio = ""
    /** What somebody wants the picture to be stretched to is done where it is shown. */
    private fun lay() { val (x, y) = shape; if (x == 0) return; val r = ratio.split(":").mapNotNull { it.toDoubleOrNull() }.takeIf { it.size == 2 && it[1] > 0 }?.let { it[0] / it[1] }; glass?.let { g -> g.w = if (r == null) x else (y * r).toInt(); g.h = y } }

    private fun heard(p: MediaPlayer, k: Int) { if (p !== mp) return; when (k) {
        MediaPlayer.Event.Playing -> { pauses = false; tried = 0; heed(true); sound(); equal?.let { p.setEqualizer(it) }; beat() }
        MediaPlayer.Event.Paused, MediaPlayer.Event.Stopped -> { pauses = k == MediaPlayer.Event.Paused; Screen.wake(this, false); wake(false); at(true) }
        MediaPlayer.Event.EndReached, MediaPlayer.Event.EncounteredError -> if (!over) { over = true; Screen.wake(this, false); wake(false); val l = under(); news(if (l.length() > 0) say("list").put("of", path).put("is", l) else say("over").put("wrong", k == MediaPlayer.Event.EncounteredError)) }
        MediaPlayer.Event.Vout, MediaPlayer.Event.ESAdded, MediaPlayer.Event.ESDeleted, MediaPlayer.Event.ESSelected -> { film = film || p.vlcVout.areViewsAttached() && p.videoTracksCount > 0; made() }
        MediaPlayer.Event.LengthChanged, MediaPlayer.Event.Opening, MediaPlayer.Event.Buffering -> at(false)
    } }
    private val again = Runnable { beat() }
    private fun beat() { on.removeCallbacks(again); val p = mp ?: return; if (over) return; val t = p.time / 1000.0; val (x, y) = a to b; if (x != null && y != null && p.isPlaying && (t >= y || t < x - 1)) p.setTime((x * 1000).toLong()); at(false); if (beats++ % 4 == 0) made(); if (p.isPlaying) on.postDelayed(again, 250) }
    private fun state() = when { over -> "ends"; pauses -> "rests"; else -> when (mp?.playerState) { 1 -> "opens"; 2 -> "waits"; 3 -> "plays"; 4 -> "rests"; 5 -> "stops"; 6 -> "ends"; 7 -> "wrong"; else -> "opens" } }
    private fun at(sure: Boolean) { val p = mp ?: return; val o = say("at").put("is", state()).put("t", Math.round(maxOf(0, p.time) / 10.0) / 100.0).put("of", maxOf(0, p.length) / 1000.0); val s = "${o.opt("is")} ${(p.time / 500)} ${p.length} $n"; if (sure || s != said) { said = s; news(o) } }

    private fun of(l: Array<MediaPlayer.TrackDescription>?) = JSONArray().apply { l?.forEach { if (it.id != -1) put(JSONObject().put("id", it.id).put("name", it.name ?: "")) } }
    private fun meta(k: Int) = media?.getMeta(k) ?: ""
    private fun about(): JSONObject { val f = meta(IMedia.Meta.ArtworkURL); return JSONObject().put("title", meta(IMedia.Meta.Title)).put("artist", meta(IMedia.Meta.Artist)).put("album", meta(IMedia.Meta.Album)).put("now", meta(IMedia.Meta.NowPlaying)).put("art", if (f.startsWith("file:")) Uri.parse(f).path ?: "" else if (f.startsWith("http")) f else "") }
    private fun made() { val p = mp ?: return; if (over) return; val s = p.playerState; if (s != 3 && s != 4) return; val v = p.currentVideoTrack; film = p.videoTracksCount > 0
        val ch = JSONArray().apply { runCatching { p.getChapters(-1) }.getOrNull()?.forEach { put(JSONObject().put("name", it.name ?: "").put("long", it.duration / 1000.0).put("at", it.timeOffset / 1000.0)) } }; val ti = JSONArray().apply { runCatching { p.titles }.getOrNull()?.forEach { put(JSONObject().put("name", it.name ?: "").put("long", it.duration / 1000.0).put("menu", it.isMenu)) } }
        val o = say("made").put("sounds", of(p.audioTracks)).put("sound", p.audioTrack).put("subs", of(p.spuTracks)).put("sub", p.spuTrack).put("w", v?.width ?: 0).put("h", v?.height ?: 0).put("titles", ti).put("title", p.title).put("chapters", ch).put("can", p.isSeekable).put("film", film).put("about", about())
        val x = o.toString(); if (x != told) { told = x; news(o) }; if (p.isPlaying) { Screen.wake(this, film); wake(true) } }
    /** What is inside a list, a folder or a disc. */
    private fun under(): JSONArray { val o = JSONArray(); val l = media?.subItems() ?: return o; try { for (i in 0 until minOf(5000, l.count)) { val m = l.getMediaAt(i) ?: continue; val u = m.uri; o.put(JSONObject().put("path", if (u.scheme == "file") u.path ?: "" else "$u").put("name", m.getMeta(IMedia.Meta.Title) ?: "").put("long", maxOf(0, m.duration) / 1000.0)); m.release() } } finally { l.release() }; return o }

    private fun open(w: JSONObject) {
        path = w.getString("path"); n = w.optInt("n", n + 1); val file = path.startsWith("/"); if (file && !File(path).exists()) throw Exception("This file is no longer there"); begin(w.optInt("words", words)); val p = mp ?: throw Exception("The player has stopped")
        over = true; p.stop(); media?.release(); a = null; b = null; told = ""; said = ""; film = false; pauses = false; shape = 0 to 0; ratio = ""; Hands.main.post { glass?.let { it.w = 0; it.h = 0 } }
        val more = w.optJSONArray("more")?.let { l -> List(l.length()) { l.getString(it) } } ?: listOf(); val m = if (file) Media(lib, path) else Media(lib, Uri.parse(path)); media = m; m.setHWDecoderEnabled("avcodec-hw=none" !in more, false); for (x in more) if (x != "avcodec-hw=none") m.addOption(":$x")
        val s = w.optDouble("start", 0.0); if (s > 1) m.addOption(":start-time=%.2f".format(java.util.Locale.ROOT, s)); p.setMedia(m); over = false; p.play(); on.removeCallbacks(again); on.postDelayed(again, 250)
    }
    private fun does(w: JSONObject): Any? {
        val k = w.getString("do"); if (k == "open") { open(w); return n }; if (k == "presets") return presets(); if (k == "discs") return JSONArray(); if (k == "loud") { loud = w.optInt("x", 100).coerceIn(0, 200); sound(); return null }; if (k == "equal") { equalize(w); return null }; if (k == "version") return LibVLC.version()
        val p = mp ?: return null; when (k) {
            "pause" -> { val rest = w.optBoolean("on"); if (rest) { pauses = true; if (p.isPlaying) p.pause(); at(true) } else if (heed(true)) { pauses = false; p.play(); on.removeCallbacks(again); on.postDelayed(again, 120) } }
            "stop" -> { over = true; p.stop(); heed(false); Screen.wake(this, false); wake(false) }
            "seek" -> { p.setTime((maxOf(0.0, w.getDouble("t")) * 1000).toLong()); on.postDelayed({ at(true) }, 80) }
            "speed" -> p.setRate(w.getDouble("x").coerceIn(0.05, 8.0).toFloat()); "mute" -> { mute = w.optBoolean("on"); sound() }
            "sound" -> { p.setAudioTrack(w.getInt("i")); told = ""; made() } "sub" -> { p.setSpuTrack(w.getInt("i")); told = ""; made() }
            "subfile" -> if (!p.addSlave(IMedia.Slave.Type.Subtitle, Uri.fromFile(File(w.getString("path"))), true)) throw Exception("These subtitles cannot be read")
            "late" -> { if (w.has("sub")) p.setSpuDelay((w.getDouble("sub") * 1e6).toLong()); if (w.has("sound")) p.setAudioDelay((w.getDouble("sound") * 1e6).toLong()) }
            "chapter" -> p.setChapter(w.getInt("i")); "title" -> { p.setTitle(w.getInt("i")); told = "" }
            "go" -> { val i = listOf("ok", "up", "down", "left", "right").indexOf(w.optString("way")); if (i >= 0) p.navigate(i) }
            "loop" -> { val (x, y) = w.optDouble("a") to w.optDouble("b"); if (!x.isNaN() && !y.isNaN() && y > x + 0.2) { a = x; b = y } else { a = null; b = null } }
            "ratio" -> { ratio = w.optString("x"); lay() }
            "shot" -> { shot(w.getString("path"), p.time); return w.getString("path") }
            "inside" -> return JSONObject().put("parts", inside()).put("about", about())
            else -> throw Exception("This does not work on a phone")
        }; return null
    }
    private fun inside() = JSONArray().apply { val m = media ?: return@apply; for (i in 0 until m.trackCount) { val t = m.getTrack(i) ?: continue; val o = JSONObject().put("kind", when (t.type) { IMedia.Track.Type.Audio -> "sound"; IMedia.Track.Type.Video -> "picture"; IMedia.Track.Type.Text -> "words"; else -> "" }).put("codec", t.codec ?: "").put("lang", t.language ?: "").put("about", t.description ?: "").put("rate", t.bitrate)
        (t as? IMedia.AudioTrack)?.let { o.put("channels", it.channels).put("hertz", it.rate) }; (t as? IMedia.VideoTrack)?.let { o.put("w", it.width).put("h", it.height).put("frames", if (it.frameRateDen > 0) Math.round(it.frameRateNum * 1000.0 / it.frameRateDen) / 1000.0 else 0.0) }; put(o) } }

    private fun sound() { mp?.setVolume(if (mute) 0 else loud) }
    private fun presets(): JSONObject { val hz = JSONArray(); for (i in 0 until MediaPlayer.Equalizer.getBandCount()) hz.put(Math.round(MediaPlayer.Equalizer.getBandFrequency(i))); val l = JSONArray()
        for (i in 0 until MediaPlayer.Equalizer.getPresetCount()) { val e = MediaPlayer.Equalizer.createFromPreset(i); val r = { x: Float -> Math.round(x * 10) / 10.0 }; l.put(JSONObject().put("name", MediaPlayer.Equalizer.getPresetName(i)).put("pre", r(e.preAmp)).put("bands", JSONArray().apply { for (x in 0 until hz.length()) put(r(e.getAmp(x))) })) }; return JSONObject().put("hz", hz).put("is", l) }
    private fun equalize(w: JSONObject) { equal = if (!w.optBoolean("on")) null else MediaPlayer.Equalizer.create().apply { setPreAmp(w.optDouble("pre", 0.0).toFloat()); w.optJSONArray("bands")?.let { l -> for (i in 0 until minOf(l.length(), MediaPlayer.Equalizer.getBandCount())) setAmp(i, l.getDouble(i).toFloat()) } }; mp?.setEqualizer(equal) }
    private fun shot(to: String, at: Long) { if (!path.startsWith("/")) throw Exception("There is no picture to keep"); val r = MediaMetadataRetriever(); try { r.setDataSource(path); val f = r.getFrameAtTime(at * 1000, MediaMetadataRetriever.OPTION_CLOSEST) ?: throw Exception("There is no picture to keep"); File(to).also { it.parentFile?.mkdirs() }.outputStream().use { f.compress(Bitmap.CompressFormat.PNG, 100, it) } } catch (e: RuntimeException) { throw Exception("There is no picture to keep") } finally { r.release() }; Hands.main.post { Hands.act("gone", to) } }

    // ---- who may be heard, and that the phone stays awake
    private val am = Hands.app.getSystemService(AudioManager::class.java); private var focus: AudioFocusRequest? = null; private var waits = false
    private val plug = object : BroadcastReceiver() { override fun onReceive(c: Context?, i: Intent?) { on.post { rest() } } }; private var hears = false
    private fun rest() { val p = mp ?: return; if (p.isPlaying) { pauses = true; p.pause() } }
    private fun heed(want: Boolean): Boolean {
        if (!want) { focus?.let { am.abandonAudioFocusRequest(it) }; focus = null; waits = false; if (hears) { hears = false; runCatching { Hands.app.unregisterReceiver(plug) } }; return true }
        if (focus != null) return true
        val f = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build()).setOnAudioFocusChangeListener({ k -> when (k) {
            AudioManager.AUDIOFOCUS_LOSS -> { waits = false; focus = null; rest() } AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> { waits = mp?.isPlaying == true; rest() } AudioManager.AUDIOFOCUS_GAIN -> if (waits) { waits = false; pauses = false; mp?.play(); on.postDelayed(again, 120) } } }, on).build()
        if (am.requestAudioFocus(f) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return false; focus = f; if (!hears) { hears = true; Hands.app.registerReceiver(plug, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), Context.RECEIVER_NOT_EXPORTED) }; return true
    }
    private val lock = Hands.app.getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "astra:vlc").apply { setReferenceCounted(false) }
    private fun wake(y: Boolean) { runCatching { if (y) lock.acquire(4 * 3600_000L) else lock.release() }.onFailure { Log.w("Lyra", "wake: $it") } }
}
