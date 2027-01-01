package it.astraos.sysboard

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.provider.MediaStore
import android.util.Base64
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.security.MessageDigest

/**
 * The person's picture: that of their astraID, the same on all their devices (on the computer: crates/link/src/face.rs). It lies beside
 * the account under a name that says whose it is and what is in it: another person never sees the one of who was here before.
 */
class Own(private val sh: Shell) {
    private val dir get() = File(sh.createDeviceProtectedStorageContext().filesDir, "me")
    private val back = HandlerThread("own").apply { start() }.let { Handler(it.looper) }
    private var last = 0L
    private fun me() = runCatching { JSONObject(File(dir, "astraid.json").readText()) }.getOrNull()?.takeIf { it.optString("token").isNotEmpty() }
    private fun sum(b: ByteArray, n: Int) = MessageDigest.getInstance("SHA-256").digest(b).take(n).joinToString("") { "%02x".format(it) }
    private fun whose(m: JSONObject) = "face-${sum(m.optString("id").toByteArray(), 4)}-"

    fun file(): File? { val m = me() ?: return null; val w = whose(m); return dir.listFiles()?.firstOrNull { it.name.startsWith(w) } }
    private fun show() = sh.sys.say("pic" to (file()?.path ?: ""))
    /** What our server has. Without `now` it is asked at most every ten minutes. */
    fun look(now: Boolean = false) { back.post { runCatching {
        val m = me(); if (m == null) { clear(null); last = 0; show(); return@runCatching }; show()
        val t = SystemClock.elapsedRealtime(); if (!now && last != 0L && t - last < 600_000) return@runCatching
        val v = JSONObject(Rom.asks(dir.path, "GET", "/api/id/me", "")); if (!v.has("id")) return@runCatching; last = t; keep(m, v.optString("face"))
    }.onFailure { Log.w(Shell.TAG, "picture: $it") } } }
    private fun clear(but: File?) { dir.listFiles()?.forEach { if ((it.name.startsWith("face-") || it.name == "face.new") && it != but) it.delete() } }
    private fun keep(m: JSONObject, data: String) {
        val b = data.substringAfter(";base64,", "").ifEmpty { null }?.let { small(Base64.decode(it, Base64.DEFAULT)) }; var f: File? = null
        if (b != null) { f = File(dir, "${whose(m)}${sum(b, 6)}.jpg"); if (!f.exists()) { val n = File(dir, "face.new"); n.writeBytes(b); n.renameTo(f) } }; clear(f); show()
    }
    /** Square, small, and written by us, whatever it was. */
    fun small(b: ByteArray): ByteArray? {
        val z = BitmapFactory.Options().apply { inJustDecodeBounds = true }; BitmapFactory.decodeByteArray(b, 0, b.size, z); val m = minOf(z.outWidth, z.outHeight); if (m <= 0) return null
        val i = android.graphics.ImageDecoder.decodeBitmap(android.graphics.ImageDecoder.createSource(java.nio.ByteBuffer.wrap(b))) { d, _, _ -> d.allocator = android.graphics.ImageDecoder.ALLOCATOR_SOFTWARE; d.setTargetSampleSize(maxOf(1, m / SIDE)) }
        val s = minOf(i.width, i.height); val q = Bitmap.createBitmap(i, (i.width - s) / 2, (i.height - s) / 2, s, s); val o = if (s > SIDE) Bitmap.createScaledBitmap(q, SIDE, SIDE, true) else q
        return ByteArrayOutputStream().also { o.compress(Bitmap.CompressFormat.JPEG, 88, it) }.toByteArray()
    }
    /** The person has chosen another one, or none: it goes to the astraID, and from there to their other devices. */
    fun set(b: ByteArray?) { back.post { runCatching {
        val m = me() ?: return@runCatching; val d = if (b == null) "" else "data:image/jpeg;base64," + Base64.encodeToString(b, Base64.NO_WRAP)
        val r = JSONObject(Rom.asks(dir.path, "PUT", "/api/id/me", JSONObject().put("face", d).toString())); if (r.has("wrong")) return@runCatching bad(r.optString("wrong")); keep(m, d)
    }.onFailure { Log.w(Shell.TAG, "picture: $it"); bad("") } } }
    private fun bad(why: String) { sh.main.post { Offers.show(sh, JSONObject().put("title", "Something went wrong").put("text", why).put("knobs", JSONArray().put(JSONArray(listOf("ok", "OK", true))))) { } } }

    fun ask() { sh.main.post { if (me() == null) return@post; if (file() == null) return@post pick(); Offers.show(sh, JSONObject().put("title", "Picture of your astraID").put("text", "It is the same on all your devices.").put("more", JSONArray().put(Offers.row("new", "Choose a picture", "image")).put(Offers.row("none", "Remove the picture", "trash")))) { x -> if (x == "new") pick() else if (x == "none") set(null) } } }
    private fun pick() { sh.startActivity(Intent(sh, Mug::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    private companion object { const val SIDE = 480 }
}

/** Which of the photos it is to be. */
class Mug : Activity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); if (Shell.now == null) { finish(); return }; if (b == null) startActivityForResult(Intent(this, Choose::class.java).setAction(MediaStore.ACTION_PICK_IMAGES).setType("image/*"), 1) }
    @Deprecated("Deprecated in Java") override fun onActivityResult(n: Int, r: Int, d: Intent?) {
        val u = d?.data; val s = Shell.now; if (r != RESULT_OK || u == null || s == null) { finish(); return }
        Thread { runCatching { contentResolver.openInputStream(u)!!.use { i -> val o = ByteArrayOutputStream(); val a = ByteArray(65536); while (true) { val k = i.read(a); if (k < 0) break; if (o.size() > 60_000_000) throw Exception("too large"); o.write(a, 0, k) }; s.own.small(o.toByteArray())?.let(s.own::set) } }.onFailure { Log.w(Shell.TAG, "picture: $it") }; runOnUiThread { finish() } }.start()
    }
}
