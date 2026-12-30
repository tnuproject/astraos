package it.astraos.mechat

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.media.*
import android.net.Uri
import android.os.Build
import android.provider.ContactsContract
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.util.LruCache
import androidx.compose.runtime.*
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import kotlin.math.*

fun may(what: String) = ContextCompat.checkSelfPermission(Hub.app, what) == android.content.pm.PackageManager.PERMISSION_GRANTED

// ---- pictures
private val shown = object : LruCache<String, ImageBitmap>((Runtime.getRuntime().maxMemory() / 6 / 1024).toInt()) { override fun sizeOf(k: String, v: ImageBitmap) = v.width * v.height / 256 }
/** Not larger than it is needed, and the right way up. */
fun decode(p: String, most: Int): Bitmap? = runCatching { val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }; BitmapFactory.decodeFile(p, o); if (o.outWidth < 1) return null; var k = 1; while (max(o.outWidth, o.outHeight) / (k * 2) >= most) k *= 2; val b = BitmapFactory.decodeFile(p, BitmapFactory.Options().apply { inSampleSize = k }) ?: return null
    val r = when (ExifInterface(p).getAttributeInt(ExifInterface.TAG_ORIENTATION, 1)) { 3 -> 180f; 6 -> 90f; 8 -> 270f; else -> 0f }; if (r == 0f) b else Bitmap.createBitmap(b, 0, 0, b.width, b.height, Matrix().apply { postRotate(r) }, true) }.getOrNull()
@Composable fun picture(p: String, most: Int): ImageBitmap? { val k = "$p $most"; var b by remember(k) { mutableStateOf(shown.get(k)) }; if (b == null && p.isNotEmpty()) LaunchedEffect(k) { b = withContext(Dispatchers.IO) { decode(p, most)?.asImageBitmap()?.also { shown.put(k, it) } } }; return b }

// ---- what goes along with a message comes into a folder of our own first
fun fresh(name: String): File { val d = File(Hub.app.cacheDir, "out/" + java.util.UUID.randomUUID().toString().take(8)).apply { mkdirs() }; return File(d, name.replace(Regex("[/\\\\:\\p{Cntrl}]"), "_").trimStart('.').takeLast(80).ifEmpty { "file" }) }
/** What was left there by messages that are gone. */
fun sweep() { File(Hub.app.cacheDir, "out").listFiles()?.forEach { if (System.currentTimeMillis() - it.lastModified() > 3 * 86400_000L) it.deleteRecursively() } }
/** Copies it, and looks at it. Null: it cannot be read, or it is too large. */
fun bring(u: Uri): Clip? = runCatching { val r = Hub.app.contentResolver; var name = ""; r.query(u, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { if (it.moveToFirst()) { name = it.getString(0).orEmpty(); if (!it.isNull(1) && it.getLong(1) > 100L shl 20) throw Oops("This file is too large. 100 MB is the most.") } }
    val type = r.getType(u).orEmpty(); val ext = android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(type).orEmpty(); if (name.isEmpty()) name = "file"; if (!name.contains('.') && ext.isNotEmpty()) name += ".$ext"; val f = fresh(name); (r.openInputStream(u) ?: return null).use { i -> f.outputStream().use { i.copyTo(it) } }; look(f, type) }.onFailure { Hub.oops(it) }.getOrNull()
/** Knows the kind of a file; a picture that not everybody can open becomes one that they can. */
fun look(f: File, type: String = ""): Clip { val k = type.ifEmpty { android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(f.extension.lowercase()) ?: "" }
    if (k.startsWith("image/") && k !in listOf("image/jpeg", "image/png", "image/gif", "image/webp", "image/svg+xml")) { val b = if (Build.VERSION.SDK_INT >= 28) runCatching { android.graphics.ImageDecoder.decodeBitmap(android.graphics.ImageDecoder.createSource(f)) { d, i, _ -> d.allocator = android.graphics.ImageDecoder.ALLOCATOR_SOFTWARE; val m = max(i.size.width, i.size.height); if (m > 3000) d.setTargetSize(i.size.width * 3000 / m, i.size.height * 3000 / m) } }.getOrNull() else decode(f.path, 3000); if (b != null) { val o = File(f.parentFile, f.nameWithoutExtension + ".jpg"); o.outputStream().use { b.compress(Bitmap.CompressFormat.JPEG, 90, it) }; if (o != f) f.delete(); return Clip(o.path, "image/jpeg") } }
    if (k.startsWith("video/")) { val m = MediaMetadataRetriever(); try { m.setDataSource(f.path); val secs = (m.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0) / 1000.0; val b = m.getFrameAtTime(min(500_000L, (secs * 500_000).toLong())) ?: m.frameAtTime; val still = File(f.parentFile, "still.jpg"); if (b != null) still.outputStream().use { b.compress(Bitmap.CompressFormat.JPEG, 82, it) }; return Clip(f.path, k, if (b != null) still.path else "", round(secs * 10) / 10) } catch (e: Exception) { Hub.warn("film", e) } finally { runCatching { m.release() } } }
    return Clip(f.path, k) }

// ---- out of the app
fun uri(f: File): Uri = FileProvider.getUriForFile(Hub.app, Hub.app.packageName + ".files", f)
fun go(c: Context, i: Intent) { try { c.startActivity(i) } catch (e: Exception) { Hub.warn("go", e); Hub.oops(Oops("There is no app for this")) } }
fun web(c: Context, u: String) { if (u.startsWith("https://") || u.startsWith("http://")) go(c, Intent(Intent.ACTION_VIEW, Uri.parse(u))) }
fun openFile(c: Context, f: File, kind: String) = go(c, Intent(Intent.ACTION_VIEW).setDataAndType(uri(f), kind.ifEmpty { "*/*" }).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
fun shareFile(c: Context, f: File, kind: String) = go(c, Intent.createChooser(Intent(Intent.ACTION_SEND).setType(kind.ifEmpty { "*/*" }).putExtra(Intent.EXTRA_STREAM, uri(f)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), null))
fun shareText(c: Context, s: String) = go(c, Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, s), null))
/** Into the gallery, or among the downloads. */
fun save(f: File, kind: String): Boolean = runCatching { val r = Hub.app.contentResolver; val v = android.content.ContentValues().apply { put(MediaStore.MediaColumns.DISPLAY_NAME, f.name); put(MediaStore.MediaColumns.MIME_TYPE, kind.ifEmpty { "application/octet-stream" }) }
    if (Build.VERSION.SDK_INT >= 29) { val (to, d) = when { kind.startsWith("image/") -> MediaStore.Images.Media.EXTERNAL_CONTENT_URI to "Pictures/MeChat"; kind.startsWith("video/") -> MediaStore.Video.Media.EXTERNAL_CONTENT_URI to "Movies/MeChat"; else -> MediaStore.Downloads.EXTERNAL_CONTENT_URI to "Download/MeChat" }; v.put(MediaStore.MediaColumns.RELATIVE_PATH, d); val u = r.insert(to, v) ?: return false; r.openOutputStream(u)!!.use { o -> f.inputStream().use { it.copyTo(o) } } }
    else { val d = File(Hub.app.getExternalFilesDir(null), "MeChat").apply { mkdirs() }; f.copyTo(File(d, f.name), true) }; true }.onFailure { Hub.warn("save", it) }.getOrDefault(false)

// ---- the contacts of the phone, when we may see them: names and faces by their address. They stay here
object Book {
    class Card(val name: String, val face: String); var all by mutableStateOf<Map<String, Card>>(emptyMap()); private set
    fun name(mail: String) = if (mail.isEmpty()) "" else all[mail.lowercase()]?.name ?: ""
    fun face(mail: String) = if (mail.isEmpty()) null else all[mail.lowercase()]?.face?.ifEmpty { null }
    fun look() { Sms.forget(); if (!may(android.Manifest.permission.READ_CONTACTS)) return; runCatching { val o = HashMap<String, Card>(); val d = File(Hub.app.cacheDir, "faces").apply { mkdirs() }; Hub.app.contentResolver.query(ContactsContract.CommonDataKinds.Email.CONTENT_URI, arrayOf(ContactsContract.CommonDataKinds.Email.ADDRESS, ContactsContract.Contacts.DISPLAY_NAME_PRIMARY, ContactsContract.Contacts.PHOTO_THUMBNAIL_URI), null, null, null)?.use { c -> while (c.moveToNext()) { val a = c.getString(0)?.trim()?.lowercase() ?: continue; val p = c.getString(2); var f = ""; if (p != null) { val x = File(d, Integer.toHexString(p.hashCode())); if (!x.exists()) runCatching { Hub.app.contentResolver.openInputStream(Uri.parse(p))?.use { i -> x.outputStream().use { i.copyTo(it) } } }; if (x.length() > 0) f = x.path }; o[a] = Card(c.getString(1).orEmpty(), f) } }; Hub.ui { all = o } }.onFailure { Hub.warn("book", it) } }
}

// ---- sounds: made here, not recorded, as on the computer
object Sounds {
    private val pool by lazy { SoundPool.Builder().setMaxStreams(3).setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()).build() }; private val ids = HashMap<String, Int>()
    private val NOTES = mapOf("sent" to listOf(floatArrayOf(0f, 783.99f, .26f), floatArrayOf(.045f, 1174.7f, .26f), floatArrayOf(.09f, 1568f, .2f)), "came" to listOf(floatArrayOf(0f, 1174.7f, .32f), floatArrayOf(.08f, 880f, .3f)))
    fun play(what: String) { if (!Hub.prefs.getBoolean("sound", true) || Hub.app.getSystemService(AudioManager::class.java).ringerMode != AudioManager.RINGER_MODE_NORMAL) return
        Hub.work.execute { runCatching { val i = synchronized(ids) { ids[what] }; if (i != null) { pool.play(i, .5f, .5f, 1, 0, 1f) } else { val f = File(Hub.app.cacheDir, "$what.wav"); if (!f.exists()) f.writeBytes(make(NOTES.getValue(what), if (what == "sent") .4f else .5f)); pool.setOnLoadCompleteListener { p, n, _ -> p.play(n, .5f, .5f, 1, 0, 1f) }; synchronized(ids) { ids[what] = pool.load(f.path, 1) } } }.onFailure { Hub.warn("sound", it) } } }
    private fun make(l: List<FloatArray>, len: Float): ByteArray { val rate = 48000; val n = (len * rate).toInt(); val s = FloatArray(n); for ((at, hz, vol) in l) { val a = (at * rate).toInt(); for (i in a until n) { val t = (i - a) / rate.toFloat(); val e = (1 - exp(-t * 400)) * exp(-t * 7); val w = 2 * PI.toFloat() * hz * t; s[i] += vol * e * (sin(w) + .35f * sin(2 * w) * exp(-t * 9) + .12f * sin(3.01f * w) * exp(-t * 16)) } }
        val b = java.nio.ByteBuffer.allocate(44 + n * 2).order(java.nio.ByteOrder.LITTLE_ENDIAN); b.put("RIFF".toByteArray()).putInt(36 + n * 2).put("WAVEfmt ".toByteArray()).putInt(16).putShort(1).putShort(1).putInt(rate).putInt(rate * 2).putShort(2).putShort(16).put("data".toByteArray()).putInt(n * 2); for (v in s) b.putShort((tanh(v * .5f) * 30000).toInt().toShort()); return b.array() }
}

/** A voice message that is being spoken. */
class Tape { val file = fresh("voice.m4a"); private val begun = System.currentTimeMillis(); private val levels = ArrayList<Float>(); val shown = mutableStateListOf<Float>(); val secs get() = (System.currentTimeMillis() - begun) / 1000.0
    @Suppress("DEPRECATION") private val r: MediaRecorder = (if (Build.VERSION.SDK_INT >= 31) MediaRecorder(Hub.app) else MediaRecorder()).apply { setAudioSource(MediaRecorder.AudioSource.MIC); setOutputFormat(MediaRecorder.OutputFormat.MPEG_4); setAudioEncoder(MediaRecorder.AudioEncoder.AAC); setAudioChannels(1); setAudioSamplingRate(44100); setAudioEncodingBitRate(64000); setOutputFile(file.path); prepare(); start() }
    fun look() { val v = runCatching { (r.maxAmplitude / 32768f).coerceIn(0f, 1f).pow(.6f) }.getOrDefault(0f); levels.add(v); shown.add(v); if (shown.size > 70) shown.removeAt(0) }
    /** Null when it was too short to be meant. */
    fun end(): JSONObject? { val s = secs; val ok = runCatching { r.stop() }.isSuccess; r.release(); if (!ok || s < .7) { file.delete(); return null }; val n = 48; val top = max(.05f, levels.maxOrNull() ?: 1f); val w = List(n) { i -> val a = i * levels.size / n; val b = max(a + 1, (i + 1) * levels.size / n); (levels.subList(min(a, levels.size), min(b, levels.size)).maxOrNull() ?: 0f) / top }.map { (it * 100).roundToInt() / 100.0 }; return obj("t" to "voice", "secs" to (s * 10).roundToInt() / 10.0, "wave" to w) }
    fun drop() { runCatching { r.stop() }; r.release(); file.delete() }
}
/** The voice message that one hears; when it is over the next one of the same person follows. */
object Player {
    var id by mutableStateOf(""); private set
    var on by mutableStateOf(false); private set
    var pos by mutableFloatStateOf(0f); private set
    var speed by mutableFloatStateOf(1f); private set
    private var p: MediaPlayer? = null; private val main = android.os.Handler(android.os.Looper.getMainLooper())
    private val tick = object : Runnable { override fun run() { val x = p ?: return; if (on) { pos = x.currentPosition / x.duration.coerceAtLeast(1).toFloat(); main.postDelayed(this, 60) } } }
    fun press(m: Msg) { if (id == m.id && p != null) { if (on) hold() else begin() } else { val c = Hub.talk?.id ?: return; Hub.work.execute { val f = Hub.file(c, m) ?: return@execute; Hub.ui { load(m, f) } } } }
    private fun load(m: Msg, f: File) { stop(); runCatching { p = MediaPlayer().apply { setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()); setDataSource(f.path); setOnCompletionListener { over() }; prepare() }; id = m.id; begin() }.onFailure { Hub.warn("voice", it); Hub.oops(Oops("This file cannot be opened")) } }
    private fun begin() { val x = p ?: return; x.start(); if (speed != 1f) x.playbackParams = x.playbackParams.setSpeed(speed); on = true; main.removeCallbacks(tick); main.post(tick) }
    fun hold() { p?.takeIf { on }?.pause(); on = false }
    fun seek(k: Float) { p?.let { it.seekTo((k.coerceIn(0f, 1f) * it.duration).toInt()); pos = k.coerceIn(0f, 1f) } }
    fun faster() { speed = when (speed) { 1f -> 1.5f; 1.5f -> 2f; else -> 1f }; p?.takeIf { on }?.let { it.playbackParams = it.playbackParams.setSpeed(speed) } }
    private fun over() { val l = Hub.talk?.msgs.orEmpty(); val i = l.indexOfFirst { it.id == id }; val n = if (i < 0) null else l.getOrNull(i + 1); if (n != null && n.t == "voice" && n.who == l[i].who) press(n) else stop() }
    fun stop() { on = false; pos = 0f; id = ""; p?.release(); p = null }
}

/** What a page says about itself. Only the one who sends a link opens the page; the others get what was found. */
object Page {
    fun address(s: String): String = s.split(' ', '\n').firstOrNull { (it.startsWith("https://") || it.startsWith("http://") || it.startsWith("www.")) && it.contains('.') && it.length > 8 }?.let { if (it.startsWith("www.")) "https://$it" else it } ?: ""
    private fun get(u: String, most: Int): ByteArray? { val c = URL(u).openConnection() as HttpURLConnection; c.connectTimeout = 6000; c.readTimeout = 8000; c.setRequestProperty("User-Agent", "Mozilla/5.0 (compatible; MeChat; link preview)"); return try { if (c.responseCode !in 200..299) null else c.inputStream.use { i -> val o = java.io.ByteArrayOutputStream(); val b = ByteArray(16384); while (o.size() < most) { val n = i.read(b); if (n < 0) break; o.write(b, 0, n) }; o.toByteArray() } } finally { c.disconnect() } }
    private fun clean(s: String) = android.text.Html.fromHtml(s, 0).toString().replace(Regex("\\s+"), " ").trim()
    fun look(u: String): JSONObject? = runCatching { val s = String(get(u.replace("http://", "https://"), 400_000) ?: return null)
        val meta = { k: String -> Regex("<meta[^>]+(?:property|name)\\s*=\\s*[\"']$k[\"'][^>]*>", RegexOption.IGNORE_CASE).find(s)?.value?.let { Regex("content\\s*=\\s*(\"([^\"]*)\"|'([^']*)')", RegexOption.IGNORE_CASE).find(it) }?.let { it.groupValues[2] + it.groupValues[3] }.orEmpty() }
        val title = clean(meta("og:title").ifEmpty { Regex("<title[^>]*>([^<]*)", RegexOption.IGNORE_CASE).find(s)?.groupValues?.get(1).orEmpty() }).take(200); if (title.isEmpty()) return null; val o = obj("url" to u, "title" to title, "text" to clean(meta("og:description")).take(300))
        val p = clean(meta("og:image")); if (p.isNotEmpty()) runCatching { val b = get(URL(URL(u), p).toString().replace("http://", "https://"), 6 shl 20); if (b != null) { val f = fresh("link.img"); f.writeBytes(b); if (decode(f.path, 64) != null) o.put("pic", f.path) } }; o }.onFailure { Hub.warn("page", it) }.getOrNull()
}

/** Where one is, asked for once. */
@SuppressLint("MissingPermission") fun where(then: (Double, Double) -> Unit) { val m = Hub.app.getSystemService(android.location.LocationManager::class.java); val l = m.getProviders(true); var done = false; val take = { x: android.location.Location? -> if (!done && x != null) { done = true; then(x.latitude, x.longitude) } }
    val main = android.os.Handler(android.os.Looper.getMainLooper()); val best = l.mapNotNull { runCatching { m.getLastKnownLocation(it) }.getOrNull() }.maxByOrNull { it.time }; if (best != null && System.currentTimeMillis() - best.time < 60_000) { take(best); return }
    for (p in listOf("fused", "gps", "network").filter { it in l }) runCatching { @Suppress("DEPRECATION") m.requestSingleUpdate(p, object : android.location.LocationListener { override fun onLocationChanged(x: android.location.Location) = take(x); @Deprecated("") override fun onStatusChanged(p: String?, s: Int, b: android.os.Bundle?) {}; override fun onProviderEnabled(p: String) {}; override fun onProviderDisabled(p: String) {} }, android.os.Looper.getMainLooper()) }
    main.postDelayed({ if (!done) { if (best != null) take(best) else { done = true; Hub.oops(Oops("Your location cannot be found right now")) } } }, 15_000) }
