package it.astraos.sysboard

import android.app.Activity
import android.content.ContentValues
import android.content.Intent
import android.graphics.Bitmap
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.media.MediaMuxer
import android.media.MediaRecorder
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.net.Uri
import android.os.Bundle
import android.os.IBinder
import android.os.Process
import android.provider.MediaStore
import android.util.Log
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.concurrent.thread
import org.json.JSONArray
import org.json.JSONObject

/** The screen as a film: what is seen, what the phone plays and, where it is wished, the microphone. Three seconds to get ready, the
 *  time in the status bar is red as long as it goes on, and a tap on it ends it. The film lies in Photos and in Videos. */
object Reel {
    private const val RATE = 48000; const val SIGN = "•"
    @Volatile private var goes = false; @Volatile private var ends = false; private var turn = 0
    /** The button of the control centre. */
    fun tap(sh: Shell) { val w = { s: String -> Rom.word(s) }; if (goes) { stop(); return }
        Offers.show(sh, JSONObject().put("title", w("Record the screen")).put("text", w("All that is seen is in the film, and what the phone plays. A tap on the red time ends it.")).put("face", "").put("knobs", JSONArray().put(JSONArray(listOf("mic", w("With the microphone"), false))).put(JSONArray(listOf("yes", w("Start"), true))).put(JSONArray(listOf("no", w("Cancel"), false))))) { x -> if (x == "yes" || x == "mic") ready(sh, x == "mic") } }
    private fun ready(sh: Shell, mic: Boolean) { if (goes) return; goes = true; ends = false; val n = ++turn
        fun at(k: Int) { if (n != turn) return; if (ends) { over(sh); return }; if (k > 0) { sh.sys.say("cast" to "$k"); Sounds.play(sh, "listen"); sh.main.postDelayed({ at(k - 1) }, 1000) } else thread(name = "reel") { runCatching { film(sh, mic) }.onFailure { Log.w(Shell.TAG, "film of the screen: $it"); sh.main.post { Offers.show(sh, JSONObject().put("title", Rom.word("The screen could not be recorded.")).put("text", "").put("face", "").put("knobs", JSONArray().put(JSONArray(listOf("no", "OK", true))))) { } } }; sh.main.post { over(sh) } } }
        sh.main.postDelayed({ at(3) }, 350) }
    private fun over(sh: Shell) { goes = false; ends = false; turn++; sh.sys.say("cast" to "") }
    fun stop() { ends = true }
    val on get() = goes

    private fun sight(): MediaProjection? { val m = Hidden.service("media_projection", "android.media.projection.IMediaProjectionManager"); val sh = Shell.now ?: return null
        val p = Hidden.call(m, "createProjection", Process.myUid(), sh.packageName, 0, false, 0) ?: return null
        val b = Bundle(); b.putBinder("android.media.projection.extra.EXTRA_MEDIA_PROJECTION", Hidden.call(p, "asBinder") as IBinder); return sh.getSystemService(MediaProjectionManager::class.java).getMediaProjection(Activity.RESULT_OK, Intent().putExtras(b)) }
    /** What the encoder of this phone takes: as large as the screen, or less. */
    private fun size(sh: Shell): Pair<Int, Int> { val caps = MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.filter { it.isEncoder && MediaFormat.MIMETYPE_VIDEO_AVC in it.supportedTypes }.map { it.getCapabilitiesForType(MediaFormat.MIMETYPE_VIDEO_AVC).videoCapabilities }
        var k = minOf(1f, 1080f / minOf(sh.w, sh.h)); while (k > 0.2f) { val w = (sh.w * k / 16).toInt() * 16; val h = (sh.h * k / 16).toInt() * 16; if (caps.any { it != null && it.isSizeSupported(w, h) }) return w to h; k *= 0.85f }; return 720 to 1280 }
    private fun ear(c: AudioPlaybackCaptureConfiguration?): AudioRecord? = runCatching {
        val f = AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(RATE).setChannelMask(AudioFormat.CHANNEL_IN_STEREO).build()
        val r = AudioRecord.Builder().setAudioFormat(f).setBufferSizeInBytes(RATE).apply { if (c != null) setAudioPlaybackCaptureConfig(c) else setAudioSource(MediaRecorder.AudioSource.MIC) }.build(); r.startRecording(); r
    }.onFailure { Log.w(Shell.TAG, "sound of the film: $it") }.getOrNull()

    private fun film(sh: Shell, mic: Boolean) {
        val (w, h) = size(sh); val p = sight() ?: throw Exception("no sight of the screen"); val cr = sh.contentResolver
        val name = Rom.word("Screen recording") + SimpleDateFormat(" yyyy-MM-dd HH.mm.ss", Locale.ROOT).format(Date()) + ".mp4"
        val u = cr.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, ContentValues().apply { put(MediaStore.Video.Media.DISPLAY_NAME, name); put(MediaStore.Video.Media.MIME_TYPE, "video/mp4"); put(MediaStore.Video.Media.RELATIVE_PATH, "DCIM/Screen recordings"); put(MediaStore.Video.Media.IS_PENDING, 1) }) ?: throw Exception("no place for the film")
        var eye: VirtualDisplay? = null; var plays: AudioRecord? = null; var speaks: AudioRecord? = null; var good = false
        val v = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC); val a = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_AUDIO_AAC)
        try { cr.openFileDescriptor(u, "rw")!!.use { fd ->
            p.registerCallback(object : MediaProjection.Callback() { override fun onStop() { ends = true } }, sh.main)
            v.configure(MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, w, h).apply { setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface); setInteger(MediaFormat.KEY_BIT_RATE, (w * h * 5.2).toInt()); setInteger(MediaFormat.KEY_FRAME_RATE, 60); setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1); setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, 100_000) }, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            val into = v.createInputSurface(); v.start()
            a.configure(MediaFormat.createAudioFormat(MediaFormat.MIMETYPE_AUDIO_AAC, RATE, 2).apply { setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC); setInteger(MediaFormat.KEY_BIT_RATE, 192_000); setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 16384) }, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE); a.start()
            eye = p.createVirtualDisplay("astra film", w, h, sh.resources.displayMetrics.densityDpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, into, null, null)
            plays = ear(AudioPlaybackCaptureConfiguration.Builder(p).addMatchingUsage(AudioAttributes.USAGE_MEDIA).addMatchingUsage(AudioAttributes.USAGE_GAME).addMatchingUsage(AudioAttributes.USAGE_UNKNOWN).build()); if (mic) speaks = ear(null)
            sh.main.post { sh.sys.say("cast" to SIGN) }
            val out = MediaMuxer(fd.fileDescriptor, MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4); val from = System.nanoTime() / 1000; val i = MediaCodec.BufferInfo(); var vt = -1; var at = -1; var open = false; var last = -1L; var heard = -1L; var next = 0L; var shut = false; var done = 0; var pushed = false
            val one = ShortArray(4096); val two = ShortArray(4096); var still = 0
            /** What has been heard since: both together, in `one`. */
            fun hear(): Int { val n = plays?.read(one, 0, one.size, AudioRecord.READ_NON_BLOCKING)?.coerceAtLeast(0) ?: 0; still = if (n > 0) 0 else still + 1; val m = if (n == 0 && plays != null && still < 40) 0 else speaks?.read(two, 0, if (n == 0) two.size else n, AudioRecord.READ_NON_BLOCKING)?.coerceAtLeast(0) ?: 0; for (k in 0 until m) one[k] = ((if (k < n) one[k].toInt() else 0) + two[k]).coerceIn(-32768, 32767).toShort(); return maxOf(n, m) }
            fun feed(n: Int, end: Boolean) { val b = a.dequeueInputBuffer(if (end) 200_000 else 0); if (b < 0) return; val now = System.nanoTime() / 1000 - from; val long = n / 2 * 1_000_000L / RATE; if (now - long - next > 120_000) next = now - long
                val q = a.getInputBuffer(b)!!; q.clear(); q.order(java.nio.ByteOrder.nativeOrder()).asShortBuffer().put(one, 0, n); a.queueInputBuffer(b, 0, n * 2, next, if (end) MediaCodec.BUFFER_FLAG_END_OF_STREAM else 0); next += long; if (end) shut = true }
            fun drain(c: MediaCodec, sees: Boolean) { while (true) {
                if (!open && (if (sees) vt else at) >= 0) return
                val b = c.dequeueOutputBuffer(i, 0); if (b == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) { val t = out.addTrack(c.outputFormat); if (sees) vt = t else at = t; if (vt >= 0 && at >= 0) { out.start(); open = true }; continue }; if (b < 0) return
                if (i.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0 && i.size > 0 && open) { val d = c.getOutputBuffer(b)!!; d.position(i.offset); d.limit(i.offset + i.size); if (sees) { i.presentationTimeUs = maxOf(i.presentationTimeUs - from, last + 1, 0); last = i.presentationTimeUs } else { i.presentationTimeUs = maxOf(i.presentationTimeUs, heard + 1); heard = i.presentationTimeUs }; out.writeSampleData(if (sees) vt else at, d, i) }
                c.releaseOutputBuffer(b, false); if (i.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) { done++; return } } }
            // (a moment of silence first: with it the encoder says what its sound is like, and the film can begin)
            feed(2048, false); var left = 0L
            while (done < 2) {
                if (ends && !pushed) { pushed = true; left = System.nanoTime(); v.signalEndOfInputStream(); eye?.surface = null }
                if (!shut) { if (pushed) { one.fill(0); feed(0, true) } else { val n = hear(); if (n > 0) feed(n, false) } }
                drain(v, true); drain(a, false); if (pushed && System.nanoTime() - left > 3_000_000_000L) break; Thread.sleep(6)
            }
            if (open) { out.stop(); good = last > 0 }; out.release(); into.release()
        } } finally { for (r in listOf(plays, speaks)) runCatching { r?.stop(); r?.release() }; runCatching { eye?.release() }; runCatching { p.stop() }; for (c in listOf(v, a)) { runCatching { c.stop() }; runCatching { c.release() } }; if (!good) runCatching { cr.delete(u, null, null) } }
        if (!good) throw Exception("nothing came of it")
        cr.update(u, ContentValues().apply { put(MediaStore.Video.Media.IS_PENDING, 0) }, null, null); Sounds.play(sh, "done"); val f: Bitmap? = runCatching { cr.loadThumbnail(u, android.util.Size(540, 540 * h / w), null) }.getOrNull(); Shot.gave(sh, u, "video/mp4", f)
    }
}
