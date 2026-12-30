package it.astraos.my

import android.app.Activity
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Point
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.os.IBinder
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import org.json.JSONObject

/** The picture of the screen, on the computer. Android asks each time whether that is wanted. */
object Screen {
    private const val NOTE = 6
    @Volatile var asked: Pair<String, JSONObject>? = null
    fun want(from: String, v: JSONObject) { asked = from to v; val c = Hub.app; val go = Intent(c, Ask::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val p = PendingIntent.getActivity(c, NOTE, go, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        runCatching { NotificationManagerCompat.from(c).notify(NOTE, NotificationCompat.Builder(c, "say").setSmallIcon(R.drawable.mark).setColor(0xffff0084.toInt()).setContentTitle(if (v.optString("do") == "sound") t("Hear this phone on your computer?") else t("Show this screen on your computer?")).setContentText(t("Tap to continue.")).setAutoCancel(true).setTimeoutAfter(60_000).setPriority(NotificationCompat.PRIORITY_HIGH).setContentIntent(p).build()) }
        // (Android lets us come forward if we are open, or may touch the screen)
        if (Hub.open || BuildConfig.SYSTEM || Touch.here != null) Hub.ui { runCatching { c.startActivity(go) } } }
    fun seen() = runCatching { NotificationManagerCompat.from(Hub.app).cancel(NOTE) }
    fun refused() { asked?.let { (to, v) -> Hub.work.execute { Phone.say(to, "no", JSONObject().put("re", v.optInt("re")).put("why", t("It was not allowed on the phone."))) } }; asked = null }
    @Suppress("DEPRECATION") fun size(c: Context): Point = Point().also { c.getSystemService(WindowManager::class.java).defaultDisplay.getRealSize(it) }
}

class Ask : ComponentActivity() {
    private val ask = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r -> val d = r.data; if (r.resultCode == Activity.RESULT_OK && d != null && Screen.asked != null) androidx.core.content.ContextCompat.startForegroundService(this, Intent(this, Film::class.java).putExtra("code", r.resultCode).putExtra("data", d)) else Screen.refused(); finish() }
    // (the sound needs a yes of its own, once: Android calls it "microphone", which is not listened to)
    private val hear = registerForActivityResult(ActivityResultContracts.RequestPermission()) { yes -> if (!yes && Screen.asked?.second?.optString("do") == "sound") { Screen.refused(); finish() } else film() }
    override fun onCreate(b: Bundle?) { super.onCreate(b); Screen.seen(); if (b != null) return; if (Tape.can && Hub.flag("sound") && Screen.asked?.second?.let { it.optString("do") == "sound" || it.optBoolean("sound") } == true && !may(android.Manifest.permission.RECORD_AUDIO)) hear.launch(android.Manifest.permission.RECORD_AUDIO) else film() }
    private fun film() { ask.launch(getSystemService(MediaProjectionManager::class.java).run { if (Build.VERSION.SDK_INT >= 34) createScreenCaptureIntent(android.media.projection.MediaProjectionConfig.createConfigForDefaultDisplay()) else createScreenCaptureIntent() }) }
}

/** Makes the film while it is watched. */
class Film : Service() {
    private var p: MediaProjection? = null; private var d: VirtualDisplay? = null; @Volatile private var codec: MediaCodec? = null; @Volatile private var turned = false; @Volatile private var over = false; @Volatile private var begun = false; private var stream: Phone.Stream? = null
    override fun onBind(i: Intent?): IBinder? = null
    override fun onConfigurationChanged(c: Configuration) { turned = true }
    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
        if (i?.action == "stop") { end(); return START_NOT_STICKY }
        val stop = PendingIntent.getService(this, 7, Intent(this, Film::class.java).setAction("stop"), PendingIntent.FLAG_IMMUTABLE)
        val n = NotificationCompat.Builder(this, "far").setSmallIcon(R.drawable.mark).setColor(0xffff0084.toInt()).setContentTitle(if (Screen.asked?.second?.optString("do") == "sound") t("Your computer plays the sound of this phone") else t("Your computer shows this screen")).setOngoing(true).addAction(0, t("Stop"), stop).build()
        if (Build.VERSION.SDK_INT >= 29) startForeground(7, n, android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION) else startForeground(7, n)
        @Suppress("DEPRECATION") val data = i?.getParcelableExtra<Intent>("data"); val (to, v) = Screen.asked ?: run { end(); return START_NOT_STICKY }; Screen.asked = null; if (data == null || over || p != null) { if (p == null) end(); return START_NOT_STICKY }
        p = getSystemService(MediaProjectionManager::class.java).getMediaProjection(i.getIntExtra("code", 0), data)!!.apply { registerCallback(object : MediaProjection.Callback() { override fun onStop() = end() }, android.os.Handler(mainLooper)) }
        val tape = if (Tape.can && Hub.flag("sound") && may(android.Manifest.permission.RECORD_AUDIO) && (v.optString("do") == "sound" || v.optBoolean("sound"))) runCatching { Tape(p!!) }.onFailure { Log.w("tape", it) }.getOrNull() else null
        if (v.optString("do") == "sound") { if (tape == null) { Hub.work.execute { Phone.say(to, "no", JSONObject().put("re", v.optInt("re")).put("why", t("The sound of this phone cannot be recorded."))) }; end(); return START_NOT_STICKY }
            stream = Phone.give(to, v, "sound", 0, JSONObject(), true) { put -> begun = true; try { tape.run({ over || stream?.over == true }, { stream?.full == true }, put) } finally { Hub.ui { end() } } }
            Hub.work.execute { Thread.sleep(16_000); if (!begun) Hub.ui { end() } }; return START_NOT_STICKY }
        val most = v.optInt("most", 1600).coerceIn(480, 2560); val fps = v.optInt("fps", 60).coerceIn(10, 120)
        val (w, h) = measure(most); stream = Phone.give(to, v, "screen", 0, JSONObject().put("w", w).put("h", h).put("touch", Touch.here != null).put("sound", tape != null), true) { put -> begun = true; if (tape != null) Hub.work.execute { runCatching { tape.run({ over || stream?.over == true }, { stream?.full == true }, put) }.onFailure { Log.w("tape", it) } }; try { film(most, fps, put) } finally { Hub.ui { end() } } }
        // (nobody came to watch)
        Hub.work.execute { Thread.sleep(16_000); if (!begun) Hub.ui { end() } }; return START_NOT_STICKY
    }
    private fun measure(most: Int): Pair<Int, Int> { val s = Screen.size(this); val k = minOf(1f, most.toFloat() / maxOf(s.x, s.y)); return ((s.x * k).toInt() / 16 * 16).coerceAtLeast(16) to ((s.y * k).toInt() / 16 * 16).coerceAtLeast(16) }
    private fun film(most: Int, fps: Int, put: (Int, ByteArray, Int) -> Unit) { val s = stream; val info = MediaCodec.BufferInfo()
        while (!over) { val (w, h) = measure(most); turned = false; val rate = (w.toLong() * h * 6).coerceIn(2_000_000, 24_000_000).toInt()
            val m = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, w, h).apply { setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface); setInteger(MediaFormat.KEY_BIT_RATE, rate); setInteger(MediaFormat.KEY_FRAME_RATE, fps); setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 4); setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, 100_000); setInteger(MediaFormat.KEY_PRIORITY, 0); if (Build.VERSION.SDK_INT >= 30) setInteger(MediaFormat.KEY_LOW_LATENCY, 1); if (Build.VERSION.SDK_INT >= 29) setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0) }
            val c = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC); try { c.configure(m, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE); val face = c.createInputSurface(); c.start(); codec = c
                JSONObject().put("w", w).put("h", h).toString().toByteArray().let { put(4, it, it.size) }
                val old = d; if (old == null) d = p!!.createVirtualDisplay("astra", w, h, resources.displayMetrics.densityDpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, face, null, null) else { old.resize(w, h, resources.displayMetrics.densityDpi); old.surface = face }
                var skip = false; var b = ByteArray(1 shl 18); while (!over && !turned) { val i = c.dequeueOutputBuffer(info, 200_000); if (i < 0) { if (s?.over == true) return; continue }; val o = c.getOutputBuffer(i)!!; if (b.size < info.size) b = ByteArray(info.size * 2); o.position(info.offset); o.get(b, 0, info.size); val f = info.flags; c.releaseOutputBuffer(i, false); if (info.size == 0) continue
                    val whole = f and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0; if (f and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) { put(1, b, info.size); continue }
                    // the way is slower than the film: old pictures are left out, and one that needs no other is made
                    if (s?.full == true) { if (s.over) return; if (!skip) { skip = true }; continue }; if (skip && !whole) { runCatching { c.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) }) }; continue }; skip = false; put(if (whole) 3 else 2, b, info.size) }
                d?.surface = null } finally { runCatching { c.stop() }; c.release() } }
    }
    private fun end() { if (over) return; over = true; stream?.stop(); runCatching { d?.release() }; runCatching { p?.stop() }; stopForeground(STOP_FOREGROUND_REMOVE); stopSelf() }
    override fun onDestroy() { end(); super.onDestroy() }
}
