package it.astraos.player

import android.media.MediaMetadataRetriever
import android.util.Log
import android.view.Surface
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.common.text.CueGroup
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/**
 * Plays what comes over the net in pieces (HLS, live or not, with every kind of piece), for the clients that live from it: the flavour
 * "stream" of the player. It is spoken to and answers like Film, which plays with what the kit has. ExoPlayer, Apache-2.0.
 */
@UnstableApi
class Stream(private val id: Int, private val name: String) : Hands.Reel, Player.Listener {
    private var p: ExoPlayer? = null; private var glass: Glass? = null; private var pane: Surface? = null; private var path = ""
    private var start = 0.0; private var paused = false; private var vol = 1f; private var mute = false; private var speed = 1f; private var again = false; private var ready = false; private var waits = false; private var words = listOf<String>(); private var heads = mapOf<String, String>()
    private val tick = object : Runnable { override fun run() { val m = p ?: return; if (!ready) return; Hands.prop(id, "time-pos", m.currentPosition / 1000.0); if (m.isPlaying) Hands.main.postDelayed(this, 250) } }
    private fun beat() { Hands.main.removeCallbacks(tick); Hands.main.post(tick) }

    override fun does(c: JSONArray) { when (c.getString(0)) {
        "loadfile" -> load(c.getString(1)); "stop" -> end(); "quit" -> { end(); glass?.end(); glass = null; pane = null }
        "seek" -> { val m = p; if (m != null && ready) { val at = (c.getDouble(1) * 1000).toLong() + if (c.optString(2).contains("absolute")) 0L else m.currentPosition; m.seekTo(if (m.duration > 0) at.coerceIn(0, m.duration) else at.coerceAtLeast(0)); beat() } }
        "set_property" -> set(c.getString(1), c.opt(2))
        "sub-add" -> { words = words + c.getString(1); val m = p; if (m != null) { m.setMediaItem(item(), m.currentPosition); m.prepare() } }
        "screenshot-to-file" -> shot(c.getString(1))
    } }
    private fun set(k: String, v: Any?) { when (k) {
        "start" -> start = "$v".toDoubleOrNull() ?: 0.0
        "pause" -> { paused = v == true; val m = p; if (m != null) { if (!paused && m.playbackState == Player.STATE_ENDED) m.seekTo(0); m.playWhenReady = !paused }; Hands.prop(id, "pause", paused); lit() }
        "volume" -> { vol = ((v as? Number)?.toFloat() ?: 100f).coerceIn(0f, 100f) / 100; noise(); Hands.prop(id, "volume", vol * 100) } "mute" -> { mute = v == true; noise(); Hands.prop(id, "mute", mute) }
        "speed" -> { speed = ((v as? Number)?.toFloat() ?: 1f).coerceIn(0.25f, 4f); p?.setPlaybackSpeed(speed); Hands.prop(id, "speed", speed) }
        "http-header-fields" -> heads = "$v".split(Regex(",(?=[A-Za-z-]+: )")).filter { ": " in it }.associate { it.substringBefore(": ").trim() to it.substringAfter(": ").trim() }
        // (other colours: seen while it plays, and the same in the film that is made of it, Cut)
        "tint" -> { tint = v as? JSONArray; colours() }
        "sid", "aid" -> pick(k, (v as? Number)?.toInt() ?: 0)
        "loop-file" -> { again = "$v" == "inf" || "$v" == "yes"; p?.repeatMode = if (again) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF }
    } }
    private var tint: JSONArray? = null; private var tinted = false; private var tex: android.graphics.SurfaceTexture? = null
    private fun colours() { val m = p ?: return; val t = tint; if (t == null && !tinted) return; tinted = true; runCatching { m.setVideoEffects(if (t == null) emptyList() else listOf(androidx.media3.effect.Presentation.createForWidthAndHeight(1080, 1920, androidx.media3.effect.Presentation.LAYOUT_SCALE_TO_FIT_WITH_CROP), Tint(t))); tex?.setDefaultBufferSize(1080, 1920)
        for (i in 0 until m.rendererCount) if (m.getRendererType(i) == C.TRACK_TYPE_VIDEO) m.createMessage(m.getRenderer(i)).setType(androidx.media3.exoplayer.Renderer.MSG_SET_VIDEO_OUTPUT_RESOLUTION).setPayload(androidx.media3.common.util.Size(1080, 1920)).send() }.onFailure { android.util.Log.w("Lyra", "tint: $it") } }
    private fun noise() { p?.volume = if (mute) 0f else vol * vol }
    /** The screen stays on for as long as a film is seen. */
    private fun lit() = Screen.wake(this, name.isNotEmpty() && !paused && p != null)

    private fun end() { Hands.main.removeCallbacks(tick); val m = p; p = null; ready = false; waits = false; m?.release(); lit() }
    private fun load(what: String) {
        end(); path = what; words = listOf(); if (name.isEmpty() || pane != null) return open()
        if (glass == null) glass = Glass(name) { s, x -> pane = s; tex = x; if (path.isNotEmpty() && p == null) open() }
    }
    private fun item() = MediaItem.Builder().setUri(if (path.startsWith("/")) android.net.Uri.fromFile(File(path)) else android.net.Uri.parse(path)).setSubtitleConfigurations(words.map { f ->
        MediaItem.SubtitleConfiguration.Builder(if (f.startsWith("/")) android.net.Uri.fromFile(File(f)) else android.net.Uri.parse(f)).setMimeType(when (f.substringBefore('?').substringAfterLast('.').lowercase()) { "vtt" -> MimeTypes.TEXT_VTT; "ass", "ssa" -> MimeTypes.TEXT_SSA; else -> MimeTypes.APPLICATION_SUBRIP }).setSelectionFlags(C.SELECTION_FLAG_DEFAULT).build() }).build()
    private fun open() {
        val net = DefaultHttpDataSource.Factory().setAllowCrossProtocolRedirects(true).setUserAgent("astraOS/27 (Lyra)").setDefaultRequestProperties(if (heads.isEmpty() && path.startsWith("http")) Web.memory(path) else heads); val m = ExoPlayer.Builder(Hands.app).setMediaSourceFactory(DefaultMediaSourceFactory(DefaultDataSource.Factory(Hands.app, net))).build(); p = m
        m.setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(if (name.isEmpty()) C.AUDIO_CONTENT_TYPE_MUSIC else C.AUDIO_CONTENT_TYPE_MOVIE).build(), true); m.setHandleAudioBecomingNoisy(true); m.setWakeMode(C.WAKE_MODE_NETWORK)
        pane?.let { m.setVideoSurface(it) }; m.addListener(this); m.repeatMode = if (again) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF; m.setPlaybackSpeed(speed); noise()
        if (start > 0) m.setMediaItem(item(), (start * 1000).toLong()) else m.setMediaItem(item()); start = 0.0; m.playWhenReady = !paused; if (tint != null) colours(); m.prepare(); lit()
    }

    override fun onPlaybackStateChanged(state: Int) { val m = p ?: return
        val w = state == Player.STATE_BUFFERING; if (w != waits) { waits = w; Hands.prop(id, "paused-for-cache", w && ready) }
        if (state == Player.STATE_READY) { val long = if (m.duration == C.TIME_UNSET || m.isCurrentMediaItemLive) 0L else m.duration; Hands.prop(id, "duration", long / 1000.0); if (!ready) { ready = true; Hands.say(id, JSONObject().put("event", "file-loaded")); Hands.prop(id, "pause", paused) }; beat() }
        if (state == Player.STATE_ENDED) { paused = true; m.playWhenReady = false; lit(); Hands.prop(id, "time-pos", maxOf(0, m.duration) / 1000.0); Hands.prop(id, "pause", true); Hands.prop(id, "eof-reached", true) }
    }
    override fun onIsPlayingChanged(playing: Boolean) { if (playing) beat() }
    /** Somebody else is heard (a call), or the headphones went: it waits, and says so. */
    override fun onPlayWhenReadyChanged(on: Boolean, why: Int) { if (why == Player.PLAY_WHEN_READY_CHANGE_REASON_AUDIO_FOCUS_LOSS || why == Player.PLAY_WHEN_READY_CHANGE_REASON_AUDIO_BECOMING_NOISY) { paused = !on; Hands.prop(id, "pause", paused); lit() } }
    override fun onPlaybackSuppressionReasonChanged(why: Int) { Hands.prop(id, "pause", paused || why != Player.PLAYBACK_SUPPRESSION_REASON_NONE) }
    override fun onVideoSizeChanged(v: VideoSize) { if (v.width == 0) return; glass?.let { it.w = v.width; it.h = v.height }; Hands.prop(id, "dwidth", v.width); Hands.prop(id, "dheight", v.height) }
    override fun onPlayerError(e: PlaybackException) { val m = p ?: return
        // (a live one that was left behind goes on where it is now)
        if (e.errorCode == PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW) { m.seekToDefaultPosition(); m.prepare(); return }
        ready = false; Log.w("Lyra", "${path.substringBefore('?')}: ${e.errorCodeName} ${e.cause?.message ?: ""}"); Hands.say(id, JSONObject().put("event", "end-file").put("reason", "error"))
    }
    override fun onCues(c: CueGroup) { Hands.prop(id, "sub-text", c.cues.mapNotNull { it.text?.toString()?.trim() }.filter { it.isNotEmpty() }.joinToString("\n")) }

    // The tracks are told in one row, as the computer does: each has a number, counted from 1
    private class Track(val group: Tracks.Group, val at: Int, val kind: String)
    private fun all(): List<Track> { val m = p ?: return listOf(); val o = ArrayList<Track>(); for (g in m.currentTracks.groups) { val k = when (g.type) { C.TRACK_TYPE_VIDEO -> "video"; C.TRACK_TYPE_AUDIO -> "audio"; C.TRACK_TYPE_TEXT -> "sub"; else -> "" }; if (k.isEmpty()) continue; for (i in 0 until (if (k == "sub") g.length else 1)) o.add(Track(g, i, k)) }; return o }
    override fun onTracksChanged(t: Tracks) { val l = all(); val a = JSONArray(); l.forEachIndexed { i, x -> val f = x.group.getTrackFormat(x.at); a.put(JSONObject().put("id", i + 1).put("type", x.kind).put("lang", f.language?.takeIf { it != "und" } ?: "").put("title", f.label ?: "").put("selected", x.group.isTrackSelected(x.at) || x.kind != "sub" && x.group.isSelected)) }
        Hands.prop(id, "track-list", a); for ((k, n) in listOf("aid" to "audio", "sid" to "sub")) Hands.prop(id, k, l.indexOfFirst { it.kind == n && (it.group.isTrackSelected(it.at) || n != "sub" && it.group.isSelected) } + 1) }
    private fun pick(k: String, n: Int) { val m = p ?: return; val sort = if (k == "sid") C.TRACK_TYPE_TEXT else C.TRACK_TYPE_AUDIO; val b = m.trackSelectionParameters.buildUpon().clearOverridesOfType(sort); val t = all().getOrNull(n - 1)
        if (t == null || (t.kind == "sub") != (k == "sid")) b.setTrackTypeDisabled(sort, k == "sid") else b.setTrackTypeDisabled(sort, false).setOverrideForType(TrackSelectionOverride(t.group.mediaTrackGroup, t.at)); m.trackSelectionParameters = b.build(); if (n == 0 && k == "sid") Hands.prop(id, "sub-text", "") }

    private fun shot(to: String) { val at = p?.takeIf { ready }?.currentPosition ?: return; val f = path
        Hands.slow.execute { runCatching { val r = MediaMetadataRetriever(); try { if (f.startsWith("http")) r.setDataSource(f, heads) else r.setDataSource(f); r.getFrameAtTime(at * 1000L, MediaMetadataRetriever.OPTION_CLOSEST)?.let { b -> File(to).outputStream().use { o -> b.compress(if (to.endsWith(".png")) android.graphics.Bitmap.CompressFormat.PNG else android.graphics.Bitmap.CompressFormat.JPEG, 94, o) } } } finally { r.release() } }.onFailure { Log.w("Lyra", "picture: $it") } } }
}
