package it.astraos.my

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.OutputStream
import java.net.ServerSocket
import java.net.Socket
import java.nio.ByteBuffer
import java.util.concurrent.ConcurrentHashMap

/** Another device: on the same network, or one of one's own. */
data class Peer(val id: String, val name: String, val kind: String, val key: String, val own: Boolean)
data class Thing(val name: String, val size: Long, val type: String, val uri: Uri? = null)
enum class Go { RING, ASKED, MOVING, DONE, NO, STOP, AWAY, BAD; val over get() = this >= DONE }

/** What the app shows of a drop; each change makes a new one. */
data class Seen(val x: String, val who: Peer, val mine: Boolean, val go: Go, val things: List<Thing>, val text: String, val digits: String, val part: Float, val got: List<Uri>, val rate: Long)

private const val PIECE = 65536
private const val WAY = 4L shl 20

/** docs/petal.md, on one line. */
class Petal(private val own: Boolean, private val pair: () -> Pair2, private val line: () -> Line, private val seen: (Seen) -> Unit) {
    @Volatile var all: List<Peer> = emptyList(); private set
    private val drops = ConcurrentHashMap<String, Drop>()
    private fun tell(to: String, v: JSONObject) = line().say(v.put("to", to))

    fun who(l: JSONArray): List<Peer> { all = (0 until l.length()).map { l.getJSONObject(it) }.map { Peer(it.optString("id"), it.optString("name").ifEmpty { t("A device") }, it.optString("kind"), it.optString("key"), own) }
        drops.values.forEach { d -> if (all.none { it.id == d.who.id }) d.end(Go.AWAY) }; return all }
    fun gone() { all = emptyList(); drops.values.forEach { it.end(Go.AWAY) } }
    fun has(x: String) = drops.containsKey(x)

    /** The key for one drop, from A to B. */
    private fun key(x: String, a: String, b: String, other: String) = Keys.hkdf(Keys.shared(pair().secret, Keys.unb64(other)), "petal $x $a $b")

    /** Closed with the key of the account, which the server does not have. */
    private fun sign(x: String, a: String, b: String) = if (own) Hub.me?.let { Keys.b64(Keys.hmac(it.petal, "$x $a $b".toByteArray())) } else null

    fun hear(v: JSONObject) {
        val from = v.optString("from")
        when (v.optString("t")) {
            "away" -> drops.values.forEach { if (it.who.id == v.optString("who")) it.end(Go.AWAY) }
            "offer" -> { val x = v.getString("x"); val who = all.find { it.id == from } ?: return; if (!x.matches(Regex("[0-9a-f]{16}")) || has(x) || drops.values.count { !it.go.over && it.who.id == from } > 3) return
                val me = pair().public_; val k = key(x, who.key, me, who.key); val b = Keys.unb64(v.getString("what")); val w = JSONObject(String(Keys.unseal(k, b.copyOf(12), "what", b, 12)))
                val f = w.optJSONArray("files") ?: JSONArray(); val things = (0 until minOf(f.length(), 2000)).map { f.getJSONObject(it) }.map { Thing(tidy(it.optString("name")), it.optLong("size").coerceAtLeast(0), kind(it.optString("type"))) }
                val d = Drop(x, who, false, k, things, w.optString("text").take(200_000)); d.trust = v.optString("sign").let { it.isNotEmpty() && it == sign(x, who.key, me) }; d.hide = v.getString("hide"); d.b = Keys.random(16); drops[x] = d; tell(from, JSONObject().put("t", "ring").put("x", x).put("n", Keys.b64(d.b!!))) }
            else -> drops[v.optString("x")]?.takeIf { it.who.id == from }?.hear(v)
        }
    }
    /** x, file, piece, sealed: after the 16 bytes that say who it is from. */
    fun take(b: ByteArray): Boolean { if (b.size < 52) return false; val d = drops[Keys.hex(b.copyOfRange(16, 24))] ?: return false; if (String(b, 0, 16) == d.who.id) d.take(b, 24); return true }

    fun send(who: Peer, things: List<Thing>, text: String): String {
        val x = Keys.hex(Keys.random(8)); val me = pair().public_; val d = Drop(x, who, true, key(x, me, who.key, who.key), things, text); d.a = Keys.random(16); drops[x] = d
        val w = JSONObject().put("text", text).put("files", JSONArray(things.map { JSONObject().put("name", it.name).put("size", it.size).put("type", it.type) })); d.show()
        tell(who.id, JSONObject().put("t", "offer").put("x", x).put("hide", Keys.b64(Keys.sha(d.a!!))).put("what", Keys.close(d.k, "what", w.toString().toByteArray())).put("sign", sign(x, me, who.key))); return x
    }
    fun yes(x: String) { drops[x]?.yes() }
    fun no(x: String) { drops[x]?.let { tell(it.who.id, JSONObject().put("t", "no").put("x", x)); it.end(Go.NO) } }
    fun stop(x: String) { drops[x]?.let { if (!it.go.over) { tell(it.who.id, JSONObject().put("t", "stop").put("x", x)); it.end(Go.STOP) } } }

    private inner class Drop(val x: String, val who: Peer, val mine: Boolean, val k: ByteArray, val things: List<Thing>, val text: String) {
        @Volatile var go = Go.RING; var a: ByteArray? = null; var b: ByteArray? = null; var hide = ""; var trust = false; private var near: JSONObject? = null; var digits = ""; val size = things.sumOf { it.size }; @Volatile var n = 0L; @Volatile var sure = 0L; var began = 0L; val got = ArrayList<Uri>()
        private var f = 0; private var i = 0L; private var here = 0L; private var to: Into? = null; private var shown = 0L; private val gate = Object()
        fun show() { val s = maxOf(1, System.currentTimeMillis() - began); val far = if (mine) sure else n; seen(Seen(x, who, mine, go, things, text, digits, if (size == 0L) (if (go == Go.DONE) 1f else 0f) else far.toFloat() / size, got.toList(), if (began == 0L) 0 else far * 1000 / s)) }
        private fun set(g: Go) { go = g; show() }
        fun end(g: Go) { synchronized(this) { if (go.over) return; go = g }; to?.undo(); to = null; synchronized(gate) { gate.notifyAll() }; show(); drops.remove(x) }
        private fun say(what: String, v: JSONObject = JSONObject()) { tell(who.id, v.put("t", what).put("x", x)) }
        private fun number() { val me = pair().public_; val (p, q) = if (mine) me to who.key else who.key to me; val h = Keys.sha("petal number".toByteArray(), p.toByteArray(), q.toByteArray(), a!!, b!!); digits = "%04d".format((ByteBuffer.wrap(h).int.toLong() and 0xffffffffL) % 10000) }
        fun hear(v: JSONObject) { if (go.over) return; when (v.optString("t")) {
            "stop" -> end(Go.STOP)
            "ring" -> if (mine && b == null) { b = Keys.unb64(v.getString("n")); number(); say("say", JSONObject().put("n", Keys.b64(a!!))); set(Go.ASKED) }
            "no" -> if (mine) end(Go.NO)
            "yes" -> if (mine && go == Go.ASKED) { near = v.optString("near").ifEmpty { null }?.let { runCatching { JSONObject(String(Keys.open(k, "near", it))) }.getOrNull() }; began = System.currentTimeMillis(); set(Go.MOVING); Thread(::push, "petal").start() }
            "got" -> if (mine) { sure = maxOf(sure, v.optLong("n")); synchronized(gate) { gate.notifyAll() }; if (System.currentTimeMillis() - shown > 80) { shown = System.currentTimeMillis(); show() } }
            "done" -> if (mine) { sure = size; end(Go.DONE) }
            "say" -> if (!mine && a == null) { a = Keys.unb64(v.getString("n")); if (Keys.b64(Keys.sha(a!!)) != hide) { end(Go.BAD); return }; number(); if (trust) { go = Go.ASKED; yes() } else set(Go.ASKED) }
        } }
        /** (The first piece may come before the file is open: it waits for this to end.) */
        @Synchronized fun yes() { if (mine || go != Go.ASKED) return; began = System.currentTimeMillis(); set(Go.MOVING); val v = JSONObject(); if (size > 0) runCatching { ServerSocket(0, 2) }.getOrNull()?.let { s -> v.put("near", Keys.close(k, "near", JSONObject().put("addrs", JSONArray(Phone.addrs())).put("port", s.localPort).toString().toByteArray())); Thread({ door(s) }, "petal").start() }; say("yes", v); next() }
        /** In the same house the other one comes by itself, and nothing goes over the server. */
        private fun door(s: ServerSocket) { try { s.soTimeout = 15_000; val hello = Keys.unhex(x) + Keys.hmac(k, "here".toByteArray()); while (!go.over) { val c = s.accept(); c.soTimeout = 3000; val i = java.io.DataInputStream(c.getInputStream().buffered(1 shl 18)); val h = ByteArray(40); if (runCatching { i.readFully(h) }.isFailure || !java.security.MessageDigest.isEqual(h, hello)) { c.close(); continue }
            c.soTimeout = 30_000; c.use { while (!go.over) { val n = i.readInt(); if (n !in 28..PIECE + 28) break; val b = ByteArray(n); i.readFully(b); take(b, 0) } }; if (!go.over) { say("stop"); end(Go.BAD) }; break } } catch (e: java.io.EOFException) { if (!go.over) { say("stop"); end(Go.BAD) } } catch (e: Exception) { Log.i("petal door: $e") } finally { runCatching { s.close() } } }
        // (only the line that is kept says who it is: the other side takes the first that does)
        private fun direct(): Socket? = near?.let { Phone.reach(it) }?.also { it.getOutputStream().write(Keys.unhex(x) + Keys.hmac(k, "here".toByteArray())) }
        // -- coming in: the pieces come in order
        private fun next() { while (f < things.size) { val t = things[f]; val o = to ?: runCatching { Into(t) }.getOrElse { Log.w("petal", it); say("stop"); end(Go.BAD); return }.also { to = it }; if (here < t.size) return; o.done()?.let { got += it }; to = null; here = 0; f++; i = 0 }; say("done"); end(Go.DONE) }
        @Synchronized fun take(b: ByteArray, o: Int) { if (mine || go != Go.MOVING) return; val v = ByteBuffer.wrap(b, o, 12); if (v.int != f || v.long != i) { end(Go.BAD); return }
            val m = runCatching { Keys.unseal(k, Keys.spot(f, i), "file", b, o + 12) }.getOrElse { say("stop"); end(Go.BAD); return }; i++; here += m.size; n += m.size; if (here > things[f].size) { say("stop"); end(Go.BAD); return }
            try { to!!.o.write(m) } catch (e: Exception) { Log.w("petal", e); say("stop"); end(Go.BAD); return }
            if (n - sure >= 1 shl 20) { sure = n; say("got", JSONObject().put("n", n)); show() }; next() }
        // -- going out: straight there, or over the line
        private fun push() = Awake.during { go_() }
        private fun go_() { val near = direct(); val out = near?.let { java.io.DataOutputStream(it.getOutputStream().buffered(1 shl 17)) }; try { val head = who.id.toByteArray() + Keys.unhex(x)
            for ((f, t) in things.withIndex()) Hub.app.contentResolver.openInputStream(t.uri!!)!!.use { s -> val b = ByteArray(PIECE); var at = 0L; var i = 0L
                while (at < t.size) { while (out == null && !go.over && (n - sure > WAY || line().waiting > WAY)) synchronized(gate) { gate.wait(200) }; if (go.over) return
                    val want = minOf(PIECE.toLong(), t.size - at).toInt(); var k = 0; while (k < want) { val r = s.read(b, k, want - k); if (r < 0) throw java.io.EOFException(t.name); k += r }
                    val p = Keys.spot(f, i); val m = p + Keys.seal(this.k, p, "file", b, 0, want); if (out != null) { out.writeInt(m.size); out.write(m) } else if (!line().send(head + m)) throw java.io.IOException("the line is gone"); at += want; n += want; i++ } }
            // (it is closed only when the other side has it all)
            if (out != null) { out.flush(); val e = System.currentTimeMillis() + 60_000; while (!go.over && System.currentTimeMillis() < e) synchronized(gate) { gate.wait(200) } }
        } catch (e: Exception) { Log.w("petal", e); say("stop"); end(Go.STOP) } finally { runCatching { near?.close() } } }
    }
}

private fun tidy(n: String) = n.replace(Regex("[/\\\\\\x00-\\x1f]"), "_").trimStart('.').takeLast(200).ifEmpty { "File" }
private fun kind(t: String) = if (t.matches(Regex("[\\w.+-]+/[\\w.+-]+"))) t else "application/octet-stream"

/** A file that is coming in: into the Downloads of the phone. */
class Into(t: Thing) {
    private val c: Context = Hub.app; private val uri: Uri?; private val file: File?; val o: OutputStream
    init {
        if (Build.VERSION.SDK_INT >= 29) { val v = ContentValues().apply { put(MediaStore.Downloads.DISPLAY_NAME, t.name); put(MediaStore.Downloads.MIME_TYPE, t.type); put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/PetalDrop"); put(MediaStore.Downloads.IS_PENDING, 1) }
            val u = c.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v)!!; uri = u; file = null; o = c.contentResolver.openOutputStream(u)!!.buffered(1 shl 18)
        } else { val d = File(c.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), "PetalDrop").apply { mkdirs() }; val s = t.name.substringBeforeLast('.', t.name); val e = t.name.substringAfterLast('.', ""); val f = generateSequence(1) { it + 1 }.map { if (it == 1) File(d, t.name) else File(d, "$s $it" + if (e.isEmpty()) "" else ".$e") }.first { !it.exists() }; file = f; uri = null; o = f.outputStream().buffered(1 shl 18) }
    }
    fun done(): Uri? { o.close(); if (uri != null) { c.contentResolver.update(uri, ContentValues().apply { put(MediaStore.Downloads.IS_PENDING, 0) }, null, null); return uri }; return androidx.core.content.FileProvider.getUriForFile(c, c.packageName + ".files", file!!) }
    fun undo() { runCatching { o.close() }; val u = uri; if (u != null) runCatching { c.contentResolver.delete(u, null, null) } else file?.delete() }
}

/** What was chosen or shared, with its name and size. */
fun thing(c: Context, u: Uri): Thing? = runCatching {
    var n = ""; var z = -1L; c.contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { if (it.moveToFirst()) { n = it.getString(0) ?: ""; if (!it.isNull(1)) z = it.getLong(1) } }
    if (z < 0) z = c.contentResolver.openAssetFileDescriptor(u, "r")?.use { it.length } ?: -1; if (z < 0) z = c.contentResolver.openInputStream(u)!!.use { s -> val b = ByteArray(1 shl 16); var k = 0L; while (true) { val r = s.read(b); if (r < 0) break; k += r }; k }
    val type = c.contentResolver.getType(u) ?: "application/octet-stream"; if (n.isEmpty()) n = (u.lastPathSegment ?: "File").substringAfterLast('/'); if (!n.contains('.')) MimeTypeMap.getSingleton().getExtensionFromMimeType(type)?.let { n += ".$it" }; Thing(n, z, type, u)
}.onFailure { Log.w("thing", it) }.getOrNull()
