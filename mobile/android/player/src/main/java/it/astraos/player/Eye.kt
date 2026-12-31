package it.astraos.player

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.ImageFormat
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureFailure
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.params.OutputConfiguration
import android.hardware.camera2.params.SessionConfiguration
import android.media.ImageReader
import android.media.MediaRecorder
import android.media.MediaScannerConnection
import android.util.Log
import android.util.Size
import android.view.OrientationEventListener
import android.view.Surface
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/** What a camera sees, its photos and its films. Everything happens on the main thread, but the writing of a photo. */
class Eye(private val which: String, private val pane: Surface, private val tex: SurfaceTexture, private val glass: Glass, private val prop: (String, Any?) -> Unit, private val wrong: (Any?) -> Unit) {
    private val c = Hands.app; private val cm = c.getSystemService(CameraManager::class.java); private val h = Hands.main; private val look = cm.getCameraCharacteristics(which)
    private var dev: CameraDevice? = null; private var ses: CameraCaptureSession? = null; private var over = false; private var lamp = false; private var zoom = 1f; private var turned = 0
    private val front = look[CameraCharacteristics.LENS_FACING] == CameraMetadata.LENS_FACING_FRONT; private val sits = look[CameraCharacteristics.SENSOR_ORIENTATION] ?: 90
    private val sizes = look[CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP]!!
    private fun wide(s: Size) = s.width.toFloat() / s.height
    private val still: Size = (sizes.getOutputSizes(ImageFormat.JPEG).filter { wide(it) in 1.30f..1.36f }.ifEmpty { sizes.getOutputSizes(ImageFormat.JPEG).toList() }).maxBy { it.width.toLong() * it.height }
    private val seen: Size = sizes.getOutputSizes(SurfaceTexture::class.java).filter { it.width <= 1920 && it.height <= 1440 && kotlin.math.abs(wide(it) - wide(still)) < 0.03f }.maxByOrNull { it.width * it.height } ?: Size(1280, 960)
    private val moves: Size = sizes.getOutputSizes(MediaRecorder::class.java).filter { it.width <= 1920 && kotlin.math.abs(wide(it) - 16f / 9) < 0.03f }.maxByOrNull { it.width * it.height } ?: Size(1280, 720)
    /** Not every camera does everything at once: 0 all, 1 without the small grey picture, 2 with a small photo too. */
    private var plain = 0; private var photo = ImageReader.newInstance(still.width, still.height, ImageFormat.JPEG, 2); private var to = ""
    private fun less(why: Any?): Boolean { Log.w("Lyra", "camera $which: $why (${plain})"); if (plain >= 2 || over) return false; plain++; if (plain == 2) { photo.close(); val s = sizes.getOutputSizes(ImageFormat.JPEG).filter { it.width <= 1920 && kotlin.math.abs(wide(it) - wide(seen)) < 0.03f }.maxByOrNull { it.width } ?: still; photo = ImageReader.newInstance(s.width, s.height, ImageFormat.JPEG, 2) }; return true }
    /** It runs, but nothing comes: it is opened once more, for less. */
    private var had = 0; private val watch = Runnable { if (over || dev == null || ses == null || glass.n != had) return@Runnable; if (less("no picture for three seconds")) { val d = dev; dev = null; ses = null; d?.close(); h.postDelayed({ if (!over) begin() }, 400) } else wrong("no picture comes") }
    /** A small grey picture several times a second, for the codes that may be in it (only behind: in front stands who holds the phone). */
    private val small: Size = sizes.getOutputSizes(ImageFormat.YUV_420_888)?.filter { it.width in 480..1100 && kotlin.math.abs(wide(it) - wide(still)) < 0.03f }?.maxByOrNull { it.width } ?: Size(640, 480)
    private val grey = if (front) null else ImageReader.newInstance(small.width, small.height, ImageFormat.YUV_420_888, 2).apply { setOnImageAvailableListener({ r -> r.acquireLatestImage()?.use(::read) }, h) }
    @Volatile private var reads = false; private var last = 0L; private var says = ""; private var empty = 0; private var bars = ""; private var none = 0; private var looked = 0
    private fun read(i: android.media.Image) {
        val t = android.os.SystemClock.uptimeMillis(); if (reads || t - last < 300 || over) return; last = t; reads = true; val p = i.planes[0]; val (w, k) = i.width to i.height; val a = ByteArray(w * k); val b = p.buffer; for (y in 0 until k) { b.position(y * p.rowStride); b.get(a, y * w, w) }
        if (looked++ % 40 == 0) { var sum = 0L; for (q in a.indices step 97) sum += a[q].toInt() and 255; Log.i("Lyra", "camera $which: how bright it is: ${sum * 97 / a.size} of 255") }
        Hands.slow.execute { val s = runCatching { Engine.code(a, w, k) }.getOrDefault(""); val l = if (s.isEmpty()) runCatching { Engine.bars(a, w, k) }.getOrDefault("") else ""; h.post { reads = false; if (l.isEmpty()) none++ else none = 0; if (l != bars && (l.isNotEmpty() || none > 5)) { bars = l; prop("bars", l) }; if (s.isEmpty()) empty++ else empty = 0; if (s != says && (s.isNotEmpty() || empty > 5)) { says = s; prop("code", s) } } }
    }
    private var rec: MediaRecorder? = null; private var film = ""
    private val level = object : OrientationEventListener(c) { override fun onOrientationChanged(a: Int) { if (a != ORIENTATION_UNKNOWN) turned = (a + 45) / 90 * 90 % 360 } }
    /** How the picture has to be turned to stand as it was seen. */
    private fun stands() = if (front) (sits - turned + 360) % 360 else (sits + turned) % 360

    /** Who is not on the screen gives the camera back by itself: Android would take it five seconds later, and what is taken away does not
     *  come again. Back on the screen it opens anew; so it does when another app had it in between. */
    private var rests = false; private var lost_ = 0
    private fun rest() { if (over || rests) return; rests = true; if (rec != null) endFilm(); h.removeCallbacks(watch); h.removeCallbacks(anew); level.disable(); if (to.isNotEmpty()) lost("the app was left"); runCatching { ses?.close() }; ses = null; dev?.close(); dev = null; Log.i("Lyra", "camera $which: rests") }
    private fun wakes() { if (over || !rests) return; rests = false; lost_ = 0; begin() }
    private val anew = Runnable { if (!over && !rests && dev == null) begin() }
    private fun gone(why: Any?) { dev = null; ses = null; if (over || rests) return; Log.w("Lyra", "camera $which: $why"); if (lost_++ < 8) { h.removeCallbacks(anew); h.postDelayed(anew, 300L * lost_) } else wrong(why) }
    // (after all that it needs: what stands below this line is not there yet when it begins)
    init { open.add(this); begin() }
    @SuppressLint("MissingPermission")
    private fun begin() {
        if (aside) { rests = true; return }; if (level.canDetectOrientation()) level.enable(); val z = look[CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE]; prop("zooms", JSONArray().put(z?.lower ?: 1f).put(z?.upper ?: 1f)); prop("lamps", look[CameraCharacteristics.FLASH_INFO_AVAILABLE] == true); prop("tints", JSONArray((look[CameraCharacteristics.CONTROL_AVAILABLE_EFFECTS] ?: intArrayOf()).toList()))
        Log.i("Lyra", "camera $which: opens, photo $still, seen $seen, grey $small, film $moves, sits $sits, level ${look[CameraCharacteristics.INFO_SUPPORTED_HARDWARE_LEVEL]}")
        try { cm.openCamera(which, object : CameraDevice.StateCallback() {
            override fun onOpened(d: CameraDevice) { if (over || rests) return d.close(); dev = d; show() }
            override fun onDisconnected(d: CameraDevice) { d.close(); if (dev == null || dev == d) gone("taken by another app") }
            override fun onError(d: CameraDevice, e: Int) { d.close(); if (dev == null || dev == d) gone("camera $e") }
        }, h) } catch (e: Exception) { gone(e) }
    }
    private fun show(on: Surface? = null, then: () -> Unit = {}) {
        val d = dev ?: return; ses = null; h.removeCallbacks(watch); val s = if (on != null) moves else seen; tex.setDefaultBufferSize(s.width, s.height); if (sits % 180 != 0) { glass.w = s.height; glass.h = s.width } else { glass.w = s.width; glass.h = s.height }; prop("dwidth", glass.w); prop("dheight", glass.h)
        val l = listOfNotNull(pane, on ?: photo.surface, if (on == null && plain == 0) grey?.surface else null).map(::OutputConfiguration)
        try { d.createCaptureSession(SessionConfiguration(SessionConfiguration.SESSION_REGULAR, l, c.mainExecutor, object : CameraCaptureSession.StateCallback() { override fun onConfigured(x: CameraCaptureSession) { if (over || dev != d) return; ses = x; Log.i("Lyra", "camera $which: ready, ${l.size} streams"); lost_ = 0; had = glass.n; go(); then(); if (on == null) h.postDelayed(watch, 3000) }; override fun onConfigureFailed(x: CameraCaptureSession) { if (dev == null || over) return; if (on == null && less("these streams are refused")) show() else wrong("not in this size") } })) } catch (e: Exception) { if (on == null && dev != null && less(e)) show() else wrong(e) }
    }
    private fun ask(kind: Int) = dev!!.createCaptureRequest(kind).apply {
        set(CaptureRequest.CONTROL_MODE, CameraMetadata.CONTROL_MODE_AUTO); val af = look[CameraCharacteristics.CONTROL_AF_AVAILABLE_MODES] ?: intArrayOf(); val w = if (rec != null) CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_VIDEO else CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_PICTURE; if (w in af) set(CaptureRequest.CONTROL_AF_MODE, w)
        look[CameraCharacteristics.CONTROL_ZOOM_RATIO_RANGE]?.let { set(CaptureRequest.CONTROL_ZOOM_RATIO, zoom.coerceIn(it.lower, it.upper)) }; if (lamp && (rec != null || shining || shines)) set(CaptureRequest.FLASH_MODE, CameraMetadata.FLASH_MODE_TORCH)
        if (tint > 0 && tint in (look[CameraCharacteristics.CONTROL_AVAILABLE_EFFECTS] ?: intArrayOf())) set(CaptureRequest.CONTROL_EFFECT_MODE, tint)
        val steady = look[CameraCharacteristics.CONTROL_AVAILABLE_VIDEO_STABILIZATION_MODES] ?: intArrayOf(); if (rec != null && CameraMetadata.CONTROL_VIDEO_STABILIZATION_MODE_ON in steady) set(CaptureRequest.CONTROL_VIDEO_STABILIZATION_MODE, CameraMetadata.CONTROL_VIDEO_STABILIZATION_MODE_ON)
    }
    private fun go() { val s = ses ?: return; runCatching { s.setRepeatingRequest(ask(if (rec != null) CameraDevice.TEMPLATE_RECORD else CameraDevice.TEMPLATE_PREVIEW).apply { addTarget(pane); val r = rec; if (r != null) addTarget(r.surface) else if (plain == 0) grey?.let { addTarget(it.surface) } }.build(), null, h) }.onFailure { Log.w("Lyra", "camera: $it") } }
    fun lamp(on: Boolean, always: Boolean = false) { lamp = on; val was = shines; shines = on && always; if (rec != null || was != shines) go() }
    /** The light stays on, also when nothing is being taken (a magnifying glass). */
    private var shines = false
    /** The picture stands still, or goes on. */
    fun still(on: Boolean) { if (on) runCatching { ses?.stopRepeating() } else go() }
    /** 1: without colours, 2: turned round, as far as the camera knows how. */
    private var tint = 0
    fun tint(n: Int) { tint = n; go() }
    fun zoom(x: Float) { zoom = x; go() }

    private var shining = false
    /** (with the light: first it goes on, then the camera needs a moment to get used to it) */
    fun shoot(f: String) { Log.i("Lyra", "photo: asked for"); if (ses == null || to.isNotEmpty() || rec != null) { prop("lost", "busy"); return }; to = f; h.postDelayed({ if (to == f) lost("none came") }, 6000); if (lamp && look[CameraCharacteristics.FLASH_INFO_AVAILABLE] == true) { shining = true; go(); h.postDelayed(::take, 700) } else take() }
    /** A photo that did not come, or could not be kept: whoever pressed is told. */
    private fun lost(why: Any?) { Log.w("Lyra", "photo: $why"); to = ""; if (shining) { shining = false; go() }; prop("lost", "$why") }
    private fun take() {
        val s = ses; val f = to; if (s == null || over) { to = ""; return }
        photo.setOnImageAvailableListener({ r -> r.acquireLatestImage()?.use { i -> val b = i.planes[0].buffer; val a = ByteArray(b.remaining()); b.get(a); Hands.slow.execute { runCatching { File(f).parentFile?.mkdirs(); val t = File("$f.part"); t.writeBytes(a); if (!t.renameTo(File(f))) error("it cannot be kept"); MediaScannerConnection.scanFile(c, arrayOf(f), null, null); Log.i("Lyra", "photo: kept, ${a.size / 1024} KB"); prop("shot", f) }.onFailure { h.post { lost(it) } } } }; to = ""; if (shining) { shining = false; go() } }, h)
        runCatching { s.capture(ask(CameraDevice.TEMPLATE_STILL_CAPTURE).apply { addTarget(photo.surface); set(CaptureRequest.JPEG_ORIENTATION, stands()); set(CaptureRequest.JPEG_QUALITY, 95) }.build(), object : CameraCaptureSession.CaptureCallback() { override fun onCaptureFailed(x: CameraCaptureSession, q: CaptureRequest, e: CaptureFailure) { if (to == f) lost("the camera refused: ${e.reason}") } }, h) }.onFailure { lost(it) }
    }
    fun film(f: String) {
        if (rec != null || dev == null) return; film = f; File(f).parentFile?.mkdirs(); val sound = c.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) == android.content.pm.PackageManager.PERMISSION_GRANTED
        val r = MediaRecorder(c); try {
            if (sound) r.setAudioSource(MediaRecorder.AudioSource.CAMCORDER); r.setVideoSource(MediaRecorder.VideoSource.SURFACE); r.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4); r.setOutputFile(f); r.setVideoEncodingBitRate(moves.width * moves.height * 8); r.setVideoFrameRate(30); r.setVideoSize(moves.width, moves.height); r.setVideoEncoder(MediaRecorder.VideoEncoder.H264)
            if (sound) { r.setAudioEncoder(MediaRecorder.AudioEncoder.AAC); r.setAudioEncodingBitRate(192000); r.setAudioSamplingRate(48000) }; r.setOrientationHint(stands()); r.prepare(); rec = r; show(r.surface) { runCatching { r.start(); prop("filming", true) }.onFailure { wrong(it) } }
        } catch (e: Exception) { r.release(); rec = null; Log.w("Lyra", "film: $e"); prop("filmed", "") }
    }
    fun endFilm() { val r = rec ?: return; rec = null; val good = runCatching { ses?.stopRepeating(); r.stop() }.isSuccess; r.release(); if (good) MediaScannerConnection.scanFile(c, arrayOf(film), null, null) else File(film).delete(); prop("filmed", if (good) film else ""); if (!over && !rests) show() }
    fun end() { if (over) return; open.remove(this); endFilm(); over = true; h.removeCallbacks(anew); h.removeCallbacks(watch); level.disable(); runCatching { ses?.close() }; dev?.close(); dev = null; photo.close(); grey?.close() }

    companion object {
        private val open = ArrayList<Eye>(); private var aside = false
        /** The app left the screen, or is there again. */
        fun aside(on: Boolean) { aside = on; for (e in open.toList()) if (on) e.rest() else e.wakes() }
        /** The cameras there are: the first one behind and the first one in front are the ones that show everything the phone can do. */
        fun all(c: Context): JSONArray { val cm = c.getSystemService(CameraManager::class.java); val o = JSONArray(); val had = HashSet<Int>(); for (i in cm.cameraIdList) { val f = cm.getCameraCharacteristics(i)[CameraCharacteristics.LENS_FACING] ?: continue; if (!had.add(f)) continue; o.put(JSONObject().put("path", "camera:$i").put("name", when (f) { CameraMetadata.LENS_FACING_FRONT -> "Front"; CameraMetadata.LENS_FACING_BACK -> "Back"; else -> "Camera" }).put("front", f == CameraMetadata.LENS_FACING_FRONT)) }; return o }
    }
}
