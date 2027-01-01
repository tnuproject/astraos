package it.astraos.my

import android.os.Build
import okhttp3.*
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody.Companion.toRequestBody
import okio.ByteString
import okio.ByteString.Companion.toByteString
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import java.io.File
import java.io.IOException
import java.net.InetAddress
import java.util.concurrent.TimeUnit

/** The server said no, and why. */
class Refused(val code: Int, say: String) : Exception(say)

object Net {
    val http: OkHttpClient = OkHttpClient.Builder().connectTimeout(12, TimeUnit.SECONDS).readTimeout(60, TimeUnit.SECONDS).pingInterval(25, TimeUnit.SECONDS).apply {
        if (BuildConfig.DEBUG) dns(object : Dns { override fun lookup(hostname: String) = listOf(InetAddress.getByName("127.0.0.1")) })
        // (a server for trying out, on the computer that the phone hangs on)
        else if (BuildConfig.SYSTEM) dns(object : Dns { override fun lookup(hostname: String) = if (hostname.endsWith(".localhost")) listOf(InetAddress.getByName("127.0.0.1")) else Dns.SYSTEM.lookup(hostname) })
    }.addNetworkInterceptor { it.proceed(it.request().newBuilder().header("User-Agent", "MyAstra/${BuildConfig.VERSION_NAME} (Android ${Build.VERSION.RELEASE})").header("X-Lang", java.util.Locale.getDefault().language).apply { if (BuildConfig.SYSTEM) Board.sign(this) }.build()) }.build()
    private val base get() = if (BuildConfig.SYSTEM) Board.base else BuildConfig.BASE

    fun url(path: String) = (base + path).toHttpUrl()
    /** For a line that stays open. (What is added to every other question does not reach it.) */
    fun line(u: HttpUrl): Request.Builder = Request.Builder().url(u).apply { if (BuildConfig.SYSTEM) Board.sign(this) }
    /** The page of one of our sites, for the browser. */
    fun site(n: String) = base.replace("://", "://$n.")
    private fun ask(path: String, token: String?) = Request.Builder().url(url(path)).apply { if (token != null) header("Authorization", "Bearer $token") }
    private fun <T> run(q: Request, f: (Response) -> T): T = try { http.newCall(q).execute().use { r ->
        if (!r.isSuccessful) throw Refused(r.code, runCatching { JSONObject(r.body!!.string()).getString("error") }.getOrDefault("").ifEmpty { t("The server answers {}", r.code) }); f(r)
    } } catch (e: IOException) { throw IOException(t("Cannot reach the server. Check your connection."), e) }

    /** What comes back is an object or a list. */
    fun call(how: String, path: String, token: String? = null, body: JSONObject? = null): Any? = run(ask(path, token).method(how, body?.toString()?.toRequestBody("application/json".toMediaType()) ?: if (how == "GET") null else ByteArray(0).toRequestBody()).build()) { r -> r.body!!.string().let { if (it.isEmpty()) null else JSONTokener(it).nextValue() } }
    fun post(path: String, body: JSONObject, token: String? = null) = call("POST", path, token, body) as JSONObject
    fun list(path: String, token: String? = null) = call("GET", path, token) as JSONArray
    /** What is too large to be held: whoever reads it says what becomes of it. */
    fun <T> read(path: String, token: String?, f: (java.io.InputStream) -> T): T = run(ask(path, token).build()) { r -> f(r.body!!.byteStream()) }
    /** Into a file, which is there only when it is whole. */
    fun save(path: String, to: File, far: (Long, Long) -> Unit) = run(ask(path, null).build()) { r -> val all = r.body!!.contentLength(); val part = File(to.path + ".part"); var n = 0L
        r.body!!.byteStream().use { i -> part.outputStream().use { o -> val b = ByteArray(1 shl 16); while (true) { val k = i.read(b); if (k < 0) break; o.write(b, 0, k); n += k; far(n, all) } } }
        if (all >= 0 && n != all) throw IOException(t("The transfer was incomplete.")); part.renameTo(to) }

    // ---- astraID
    private fun device(p: Pair2) = JSONObject().put("name", model()).put("kind", "phone").put("key", p.public_)
    fun model(): String { val n = Build.MODEL; val m = Build.MANUFACTURER.replaceFirstChar { it.uppercase() }; return (if (n.startsWith(m, true)) n else "$m $n").take(60) }
    /** Refused(428, "code" or "mail"): the number of the second step is wanted. */
    fun enter(mail: String, word: String, code: String): Me {
        val s = post("/api/id/salt", JSONObject().put("mail", mail)); val (auth, lid) = Keys.fromWord(word, Keys.unb64(s.getString("salt")), s.getInt("rounds")); val p = Pair2.new()
        val v = post("/api/id/in", JSONObject().put("mail", mail).put("auth", auth).put("code", code).put("device", device(p)))
        val key = runCatching { Keys.open(lid, "keys", v.getString("keys")) }.getOrElse { throw IOException(t("The keys of this account cannot be opened")) }
        return Me(v.getString("id"), v.getString("name"), v.getString("mail"), v.getString("device"), v.getString("token"), key, p)
    }
    fun leave(me: Me) { runCatching { post("/api/id/out", JSONObject(), me.token) } }
}

/** A line that stays open, and comes back by itself. */
class Line(private val where: () -> Request, private val text: (JSONObject) -> Unit, private val bytes: (ByteArray) -> Unit, private val state: (Boolean) -> Unit, private val refused: (Int) -> Unit = {}) {
    private var w: WebSocket? = null; private var turn = 0; private var wait = 1L; @Volatile var on = false; private set
    private val clock = java.util.concurrent.Executors.newSingleThreadScheduledExecutor()
    @Synchronized fun open() { val mine = ++turn; w?.cancel(); w = Net.http.newWebSocket(where(), object : WebSocketListener() {
        override fun onOpen(webSocket: WebSocket, response: Response) { if (mine == turn) { wait = 1; on = true; state(true) } else webSocket.cancel() }
        override fun onMessage(webSocket: WebSocket, text: String) { if (mine == turn) runCatching { text(JSONObject(text)) }.onFailure { Log.w("line", it) } }
        override fun onMessage(webSocket: WebSocket, bytes: ByteString) { if (mine == turn) runCatching { bytes(bytes.toByteArray()) }.onFailure { Log.w("line", it) } }
        override fun onClosing(webSocket: WebSocket, code: Int, reason: String) { webSocket.close(1000, null); gone(mine, null) }
        override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) = gone(mine, response?.code)
    }) }
    private fun gone(mine: Int, code: Int?) { synchronized(this) { if (mine != turn) return; turn++; on = false; val again = turn; if (code == 401) { state(false); refused(401); return }; clock.schedule({ if (again == turn) open() }, wait, TimeUnit.SECONDS); wait = (wait * 2).coerceAtMost(60) }; state(false) }
    /** The network has changed: at once, not when the time has come. */
    fun now() { if (!on) { wait = 1; open() } }
    @Synchronized fun shut() { turn++; w?.close(1000, null); w = null; on = false }
    fun say(v: JSONObject) = w?.send(v.toString()) ?: false
    fun send(b: ByteArray) = w?.send(b.toByteString()) ?: false
    /** Bytes that have not left yet. */
    val waiting get() = w?.queueSize() ?: 0
}
object Log { fun w(what: String, e: Throwable) { android.util.Log.w("myastra", what, e) } fun i(s: String) { android.util.Log.i("myastra", s) } }
