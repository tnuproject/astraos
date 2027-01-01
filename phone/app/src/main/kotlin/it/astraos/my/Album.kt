package it.astraos.my

import android.content.ContentValues
import android.media.MediaScannerConnection
import android.net.ConnectivityManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.StatFs
import android.provider.MediaStore
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.OutputStream
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors

/**
 * The pictures of one's computers, in the gallery of the phone (crates/link/src/photos.rs is the other side). They come straight from a
 * computer that is there and can give them, and from the space of the account, where a computer puts as many as fit. Only over a network
 * that costs nothing, the newest first, and never into the last free room of the phone.
 *
 * What is deleted on the computer goes to the bin here. What is deleted here is not brought again, and the computer keeps it.
 */
object Album {
    const val DIR = "Pictures/Computer"
    private const val SPARE = 6L shl 30; private const val PIECE = (1 shl 20) + 28
    private val one = Executors.newSingleThreadExecutor(); @Volatile private var waits = false; @Volatile private var stop = false
    private val file get() = File(Hub.app.filesDir, "album.json"); private val r get() = Hub.app.contentResolver
    /** Computers that give them, as they have said. */
    private val pcs = ConcurrentHashMap.newKeySet<String>()
    /** (Before Android 10 an app could not put something into the gallery that stays its own.) */
    fun on() = BuildConfig.SYSTEM && Build.VERSION.SDK_INT >= 29 && Hub.me != null && Photos.may() && Hub.flag("album")

    fun there(pc: String) { pcs += pc; sync() }
    fun only(l: Set<String>) { pcs.retainAll(l) }
    fun sync() { if (!on() || waits) return; waits = true; one.execute { waits = false; stop = false; val me = Hub.me ?: return@execute; runCatching { both(me) }.onFailure { Log.w("album", it) } } }
    /** Signed out: what has come stays, it is the person's. */
    fun forget() { stop = true; pcs.clear(); one.execute { file.delete() } }

    private fun load(me: Me) = runCatching { JSONObject(file.readText()) }.getOrNull()?.takeIf { it.optString("who") == me.id } ?: JSONObject().put("who", me.id).put("since", 0L).put("items", JSONObject())
    private fun keep(st: JSONObject) { val t = File(file.path + ".new"); t.writeText(st.toString()); t.renameTo(file) }
    private fun names(o: JSONObject) = o.keys().asSequence().toList()

    /** For each picture, by the name of what is in it: `path` on the computer, `time`, `size`, `kind`, `space` (it is in the account's space), `pc` (who has it), `uri` (here it is), `tries`. */
    private fun both(me: Me) {
        val st = load(me); val items = st.getJSONObject("items"); val gone = ArrayList<String>()
        fun know(id: String, w: JSONObject) = (items.optJSONObject(id) ?: JSONObject().also { items.put(id, it) }).apply { put("path", w.optString("path")).put("time", w.optLong("time")).put("size", w.optLong("size")).put("kind", w.optString("kind")) }
        // what the account's space knows
        runCatching { Net.post("/api/sync", JSONObject().put("kind", "photos").put("since", st.optLong("since")).put("put", JSONArray()), me.token) }.onSuccess { a -> val l = a.optJSONArray("items") ?: JSONArray()
            for (i in 0 until l.length()) { val x = l.getJSONObject(i); val id = x.optString("id"); if (x.optBoolean("gone")) { items.optJSONObject(id)?.let { it.remove("space"); if (!it.has("pc")) gone += id } } else me.open("photos", id, x.optString("data"))?.let { know(id, it).put("space", true) } }
            st.put("since", a.optLong("at", st.optLong("since"))) }.onFailure { Log.i("album: $it") }
        // what the computers that are there have
        for (pc in pcs) runCatching { val all = HashSet<String>(); var more = true
            while (more && all.size < 50_000) { val a = Phone.ask(pc, "pics", JSONObject().put("skip", all.size), 600); val l = a.getJSONArray("list"); for (i in 0 until l.length()) { val x = l.getJSONObject(i); val id = x.getString("id"); all += id; know(id, x).put("pc", pc) }; more = a.optBoolean("more") && l.length() > 0 }
            for (id in names(items)) { val x = items.getJSONObject(id); if (x.optString("pc") == pc && id !in all) { x.remove("pc"); if (!x.has("space")) gone += id } } }.onFailure { Log.i("album, $pc: $it") }
        // (a lot at once is not believed: then they stay)
        val many = gone.size > 10 && gone.size * 2 > items.length(); for (id in gone.distinct()) { val x = items.getJSONObject(id); if (x.has("pc") || x.has("space")) continue; if (!many) bin(x); items.remove(id) }; keep(st)
        var n = 0; val want = names(items).filter { val x = items.getJSONObject(it); !x.has("uri") && x.optInt("tries") < 5 && (x.has("space") || x.optString("pc") in pcs) }.sortedByDescending { items.getJSONObject(it).optLong("time") }
        for (id in want) { if (stop || Hub.me?.id != me.id || !on()) return; val x = items.getJSONObject(id); val size = x.optLong("size"); val had = here(x); if (had != null) { x.put("uri", "$had"); continue }
            if (free() < size + SPARE) continue; if (dear()) break
            runCatching { put(x) { o -> val pc = x.optString("pc"); if (pc in pcs) runCatching { Phone.take(pc, id, size, o) }.getOrElse { e -> if (x.has("space") && e is Phone.None) blob(me, id, o) else throw e } else blob(me, id, o) } }.onSuccess { x.put("uri", "$it"); n++ }.onFailure { Log.w("album, one", it); if (it !is Phone.Later && (x.has("space") || x.optString("pc") in pcs)) x.put("tries", x.optInt("tries") + 1) }; if (n % 10 == 0) keep(st) }
        keep(st); if (n > 0) Log.i("album: $n came")
    }
    private fun free() = runCatching { StatFs(Environment.getExternalStorageDirectory().path).availableBytes }.getOrDefault(0L)
    /** Does what comes over this network cost something? */
    private fun dear() = Hub.app.getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered

    /** From the account's space: piece by piece, the last one is closed differently. */
    private fun blob(me: Me, id: String, o: OutputStream): Long = Net.read("/api/blob/$id", me.token) { s -> val key = Keys.hkdf(me.key, "astra files"); fun piece(): ByteArray { val b = ByteArray(PIECE); var k = 0; while (k < PIECE) { val r = s.read(b, k, PIECE - k); if (r < 0) break; k += r }; return if (k == PIECE) b else b.copyOf(k) }
        var a = piece(); var n = 0L; var all = 0L; while (true) { val b = if (a.size == PIECE) piece() else ByteArray(0); val last = b.isEmpty(); val m = Keys.unseal(key, a.copyOf(12), "$id/$n" + if (last) "/end" else "", a, 12); o.write(m); all += m.size; n++; if (last) break; a = b }; all }

    // ---- the gallery
    private fun clean(s: String) = s.map { if (it in "/\\:*?\"<>|" || it.isISOControl()) '_' else it }.joinToString("").trim().trimStart('.').take(120).ifEmpty { "_" }
    private fun place(x: JSONObject): Pair<String, String> { val p = x.optString("path").split('/').filter { it.isNotEmpty() && it != ".." }.map(::clean); return (listOf(DIR) + p.dropLast(1)).joinToString("/") + "/" to (p.lastOrNull() ?: "_") }
    private fun all(x: JSONObject): Uri = if (x.optString("kind").startsWith("video/")) MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY) else MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    /** It came before, and only the list of what came is new. */
    private fun here(x: JSONObject): Uri? { val (d, n) = place(x); return r.query(all(x), arrayOf(MediaStore.MediaColumns._ID), "${MediaStore.MediaColumns.RELATIVE_PATH}=? AND ${MediaStore.MediaColumns.DISPLAY_NAME}=? AND ${MediaStore.MediaColumns.SIZE}=?", arrayOf(d, n, "${x.optLong("size")}"), null)?.use { if (it.moveToFirst()) android.content.ContentUris.withAppendedId(all(x), it.getLong(0)) else null } }
    private fun put(x: JSONObject, fill: (OutputStream) -> Long): Uri { val (d, n) = place(x); val t = x.optLong("time"); val v = ContentValues().apply { put(MediaStore.MediaColumns.DISPLAY_NAME, n); put(MediaStore.MediaColumns.MIME_TYPE, x.optString("kind").ifEmpty { "image/jpeg" }); put(MediaStore.MediaColumns.RELATIVE_PATH, d); put(MediaStore.MediaColumns.IS_PENDING, 1); if (t > 0) put(MediaStore.MediaColumns.DATE_TAKEN, t * 1000) }
        val u = r.insert(all(x), v) ?: throw java.io.IOException("no place for $n"); try { val k = r.openOutputStream(u)!!.buffered(1 shl 18).use { fill(it) }; if (k != x.optLong("size")) throw java.io.IOException("$k of ${x.optLong("size")} bytes") } catch (e: Exception) { runCatching { r.delete(u, null, null) }; throw e }
        r.update(u, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
        // (the gallery goes by when it was taken, and a picture without that by the time of its file)
        if (t > 0) runCatching { r.query(u, arrayOf(MediaStore.MediaColumns.DATA), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }?.let { p -> if (File(p).setLastModified(t * 1000)) MediaScannerConnection.scanFile(Hub.app, arrayOf(p), null, null) } }; return u }
    private fun bin(x: JSONObject) { val u = x.optString("uri").ifEmpty { return }; runCatching { if (Build.VERSION.SDK_INT >= 30) r.update(Uri.parse(u), ContentValues().apply { put(MediaStore.MediaColumns.IS_TRASHED, 1) }, null, null) }.onFailure { Log.i("album, bin: $it") } }
}
