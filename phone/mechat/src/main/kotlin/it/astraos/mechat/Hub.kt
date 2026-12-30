package it.astraos.mechat

import android.app.Application
import android.content.*
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.*
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import java.util.concurrent.Executors
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

// ---- JSON, with less to write
fun JSONObject.s(k: String): String = if (isNull(k)) "" else optString(k)
fun JSONObject.l(k: String): List<JSONObject> = optJSONArray(k)?.let { a -> (0 until a.length()).mapNotNull { a.optJSONObject(it) } }.orEmpty()
fun JSONObject.strings(k: String): List<String> = optJSONArray(k)?.let { a -> (0 until a.length()).map { a.optString(it) } }.orEmpty()
fun JSONObject.nums(k: String): List<Float> = optJSONArray(k)?.let { a -> (0 until a.length()).map { a.optDouble(it, 0.0).toFloat() } }.orEmpty()
fun JSONObject.map(k: String): Map<String, Any> = optJSONObject(k)?.let { o -> o.keys().asSequence().associateWith { o.get(it) } }.orEmpty()
fun obj(vararg p: Pair<String, Any?>) = JSONObject().apply { for ((k, v) in p) if (v != null) put(k, if (v is List<*>) JSONArray(v) else v) }

/** What was said, as the engine gives it. It never changes: another one takes its place. */
class Msg(val v: JSONObject, val born: Long = 0) {
    val id = v.s("id"); val who = v.s("who"); val mine = v.optBoolean("mine"); val t = v.s("t"); val kind = v.s("kind"); val time = v.optLong("time"); val seq = v.optLong("seq"); val text = v.s("text"); val state = v.s("state"); val effect = v.s("effect"); val re = v.s("re"); val edited = v.optLong("edited") > 0
    val files = v.l("files").map { Thing(it) }; val reacts: Map<String, String> = v.map("reacts").mapValues { it.value.toString() }; val link: JSONObject? = v.optJSONObject("link")
    val votes: Map<String, List<Int>> = v.map("votes").mapValues { (_, a) -> (a as? JSONArray)?.let { l -> (0 until l.length()).map { l.optInt(it) } }.orEmpty() }; val moves = v.l("moves")
    val quiet get() = t == "sys" || t == "named" || t == "gone"; val real get() = !quiet && t != "lost"
    val young get() = mine && seq > 0 && now() - time < 3500; val change get() = young && t == "text"
}
class Thing(val v: JSONObject) { val name = v.s("name"); val kind = v.s("kind"); val size = v.optLong("size"); val path = v.s("path"); val thumb = v.s("thumb"); val w = v.optInt("w"); val h = v.optInt("h"); val secs = v.optDouble("secs", 0.0); val film get() = kind.startsWith("video/") }
class Seat(val id: String, val admin: Boolean, val seen: Long, val got: Long)
class Person(val v: JSONObject) { val id = v.s("id"); val name = v.s("name"); val face = v.s("face"); val mail = v.s("mail"); val sure = v.optBoolean("sure"); val changed = v.optBoolean("changed") }
class Room(val v: JSONObject) {
    val id = v.s("id"); val group = v.optBoolean("group"); val state = v.s("state"); val title = v.s("title"); val pic = v.s("pic"); val by = v.s("by"); val admin = v.optBoolean("admin"); val made = v.optLong("made"); val unread = v.optInt("unread"); val own: JSONObject = v.optJSONObject("own") ?: JSONObject(); val last = v.optJSONObject("last")?.let { Msg(it) }
    val people = v.l("people").map { Seat(it.s("id"), it.optBoolean("admin"), it.optLong("seen"), it.optLong("got")) }
    val pin get() = own.optBoolean("pin"); val mute get() = own.optBoolean("mute"); val away get() = own.optBoolean("away"); val time get() = last?.time ?: made
    /** by the phone's own number */ val sms get() = Sms.its(id); /** everything can be done here that MeChat can */ val full get() = state == "in" && !sms
    val others get() = people.map { it.id }.filter { it != Hub.mine }; val other get() = if (group) "" else others.firstOrNull() ?: ""
}
/** The conversation on the screen. */
class Talk(val id: String, room: Room) {
    var room by mutableStateOf(room); var msgs by mutableStateOf<List<Msg>>(emptyList()); var more by mutableStateOf(false); var later by mutableStateOf<List<Msg>>(emptyList())
    /** the first one that is new, and how many there are */ var mark by mutableStateOf(""); var marks by mutableIntStateOf(0)
    /** one is somewhere further up, and the end is not there */ var cut by mutableStateOf(false); var fresh by mutableIntStateOf(0); var lit by mutableStateOf(""); var busy = false
    var reply by mutableStateOf<Msg?>(null); var edit by mutableStateOf<Msg?>(null); var held by mutableStateOf<Held?>(null); var party by mutableStateOf<Party?>(null); var about by mutableStateOf(false); var tray by mutableStateOf("")
    val clips = mutableStateListOf<Clip>(); val list = LazyListState(); val below get() = list.firstVisibleItemIndex == 0 && list.firstVisibleItemScrollOffset < 80
    val writer = androidx.compose.foundation.text.input.TextFieldState(); /** what was written before something was changed */ var before = ""
    fun find(id: String) = msgs.find { it.id == id }
}
class Held(val m: Msg, val box: androidx.compose.ui.geometry.Rect)
class Party(val what: String, val words: String, val at: Long = System.nanoTime())
/** Something that goes along with the next message. */
class Clip(val path: String, val kind: String, val still: String = "", val secs: Double = 0.0) { val pic get() = kind.startsWith("image/") || kind.startsWith("video/"); val name get() = File(path).name; fun json() = obj("path" to path, "still" to still.ifEmpty { null }, "secs" to if (secs > 0) secs else null) }
class Oops(s: String) : Exception(s)

/** Everything that goes on, whether something is on the screen or not. */
object Hub {
    lateinit var app: Context; private set
    val work = Executors.newCachedThreadPool(); private val main = android.os.Handler(android.os.Looper.getMainLooper())
    fun ui(f: () -> Unit) { if (android.os.Looper.myLooper() == main.looper) f() else main.post(f) }
    lateinit var prefs: SharedPreferences; private set

    // ---- what the screen shows
    /** Known at once: is anybody here? The rest comes from the engine. */
    var signed by mutableStateOf(false); private set
    var ready by mutableStateOf(false); private set
    var mine by mutableStateOf(""); private set
    var name by mutableStateOf(""); private set
    var mail by mutableStateOf(""); private set
    /** This person can be written to: their keys are made. */
    var on by mutableStateOf(false); private set
    var found by mutableStateOf(true); private set
    var code by mutableStateOf(""); private set
    var conf by mutableStateOf(JSONObject()); private set
    var line by mutableStateOf(false); private set
    var chats by mutableStateOf<List<Room>>(emptyList()); private set
    var no by mutableStateOf<List<Room>>(emptyList()); private set
    var people by mutableStateOf<Map<String, Person>>(emptyMap()); private set
    var talk by mutableStateOf<Talk?>(null); private set
    var page by mutableStateOf(""); /** who writes: conversation → who → until when */ var typers by mutableStateOf<Map<String, Map<String, Long>>>(emptyMap()); private set
    val parts = mutableStateMapOf<String, Float>()
    var remark by mutableStateOf<Pair<String, Boolean>?>(null)
    var news by mutableStateOf<Update?>(null); /** what another app gave us, to be passed on */ var given by mutableStateOf<Given?>(null)
    var large by mutableStateOf<Pair<Msg, Int>?>(null)
    var open = false; private set

    fun start(c: Context) { if (::app.isInitialized) return; app = c.applicationContext; prefs = app.getSharedPreferences("chat", Context.MODE_PRIVATE); speak(app); Sms.look(); signed = prefs.contains("me") || Lent.here && prefs.getBoolean("lent", false); Notes.channels()
        work.execute { Engine.begin(app.filesDir.path, Lent.base, java.util.Locale.getDefault().language, "MeChat/${BuildConfig.VERSION_NAME} (Android ${Build.VERSION.RELEASE})"); Thread({ while (true) runCatching { hear(JSONObject(Engine.next())) }.onFailure { warn("hear", it) } }, "hear").start()
            if (Lent.here) { lent(); there.countDown(); if (Sms.on) refresh(); Lent.watch { work.execute { lent() } }; return@execute }
            val m = load(); if (m == null) ui { signed = false; ready = true } else { runCatching { ask("load", m) }.onFailure { warn("load", it) }; Book.look(); me() }; there.countDown(); if (Sms.on) refresh() } }
    private val there = java.util.concurrent.CountDownLatch(1)
    /** The system has the account: it is taken as it is there, now and whenever it changes. */
    @Synchronized private fun lent() { val m = Lent.me(); if (m == null) { if (prefs.getBoolean("lent", false)) leave(); ui { signed = false; ready = true } } else { prefs.edit().putBoolean("lent", true).apply(); runCatching { ask("load", m) }.onFailure { warn("load", it) }; ui { signed = true }; Book.look(); me() } }
    /** Until the account is loaded, when the app was started only a moment ago. */
    fun settle() { there.await(20, java.util.concurrent.TimeUnit.SECONDS) }
    fun warn(what: String, e: Throwable) { android.util.Log.w("mechat", what, e) }

    // ---- the account. The box is closed with a key that never leaves the phone's safe
    private fun safe(): SecretKey { val s = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }; (s.getKey("mechat", null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(KeyGenParameterSpec.Builder("mechat", KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build()) }.generateKey() }
    private fun load(): JSONObject? = runCatching { val b = Base64.decode(prefs.getString("me", null) ?: return null, Base64.NO_WRAP); val c = Cipher.getInstance("AES/GCM/NoPadding"); c.init(Cipher.DECRYPT_MODE, safe(), GCMParameterSpec(128, b, 0, 12)); JSONObject(String(c.doFinal(b, 12, b.size - 12))) }.onFailure { warn("me", it) }.getOrNull()
    private fun keep(m: JSONObject?) { if (m == null) { prefs.edit().remove("me").apply(); return }; val c = Cipher.getInstance("AES/GCM/NoPadding"); c.init(Cipher.ENCRYPT_MODE, safe()); prefs.edit().putString("me", Base64.encodeToString(c.iv + c.doFinal(m.toString().toByteArray()), Base64.NO_WRAP)).apply() }
    fun device(): String { val n = Build.MODEL; val m = Build.MANUFACTURER.replaceFirstChar { it.uppercase() }; return "MeChat (" + (if (n.startsWith(m, true)) n else "$m $n").take(48) + ")" }
    /** Oops("code") or Oops("mail"): the number of the second step is wanted. */
    fun enter(mail: String, word: String, code: String) { keep(ask("enter", obj("mail" to mail, "word" to word, "code" to code, "name" to device())) as JSONObject); me(); ui { signed = true } }
    /** The keys are made, and others can write. */
    fun begin(found: Boolean) { ask("chat.start", obj("found" to found)); me(); Stay.go() }
    private fun me() { runCatching { val v = ask("chat.me") as JSONObject; val m = v.getJSONObject("me"); ui { mine = m.s("id"); name = m.s("name"); mail = m.s("mail"); on = v.optBoolean("on"); found = v.optBoolean("found", true); code = v.s("code"); conf = v.optJSONObject("conf") ?: JSONObject(); ready = true; if (on) { refresh(); Stay.go() } } }.onFailure { warn("me", it); ui { ready = true } } }
    fun leave(tell: Boolean = true) { keep(null); prefs.edit().clear().apply(); Notes.clear(); Again.stop(); app.stopService(Intent(app, Stay::class.java)); if (tell) work.execute { runCatching { ask("leave") } }; File(app.filesDir, "stickers").deleteRecursively(); ui { signed = false; on = false; mine = ""; talk = null; page = ""; chats = emptyList(); no = emptyList(); people = emptyMap(); line = false; if (Sms.on) refresh() } }

    // ---- the engine
    /** Not on the thread of the screen. */
    fun ask(what: String, with: JSONObject = JSONObject()): Any? { if (Sms.takes(what, with)) { if (what == "chat.seen" && !with.optBoolean("only") && on) runCatching { engine(what, obj("chat" to "")) }; return Sms.act(what, with) }
        if (what == "chat.search" && Sms.on && with.s("chat").isEmpty()) { val a = if (on) engine(what, with) as JSONArray else JSONArray(); val b = Sms.search(with.s("q")); for (i in 0 until b.length()) a.put(b.get(i)); return a }; return engine(what, with) }
    fun engine(what: String, with: JSONObject): Any? { val v = JSONObject(Engine.act(what, with.toString())); if (!v.optBoolean("ok")) throw Oops(v.s("with")); return if (v.isNull("with")) null else v.get("with") }
    fun order(what: String, with: JSONObject = JSONObject(), then: (Any?) -> Unit = {}) { work.execute { runCatching { val r = ask(what, with); ui { then(r) } }.onFailure { oops(it) } } }
    fun oops(e: Throwable) { warn("oops", e); val s = e.message.orEmpty(); if (s == "out" || s == "busy") return; ui { remark = t(s.ifEmpty { "Something went wrong here" }) to true } }
    fun hint(s: String) = ui { remark = s to false }
    fun set(k: String, v: Boolean) = order("chat.set", obj(k to v)) { me2() }
    fun renew() = order("chat.set", obj("renew" to true)) { me2() }
    private fun me2() = work.execute { me() }
    fun flag(k: String, d: Boolean = true) = conf.optBoolean(k, d)

    @Volatile private var due = false
    /** The list once more. What comes in one go is asked for only once. */
    fun refresh() { if (due) return; due = true; work.execute { Thread.sleep(40); due = false; runCatching { val v = if (on) engine("chat.list", JSONObject()) as JSONObject else JSONObject(); val (x, y) = Sms.list(); val s = x.map { Room(it) }; val l = (v.l("chats").map { Room(it) } + s.filter { it.state == "in" }).sortedByDescending { it.time }; val n = v.l("no").map { Room(it) } + s.filter { it.state == "no" }; val p = v.map("people").mapValues { Person(it.value as JSONObject) } + y
        ui { people = p; chats = l; no = n; talk?.let { k -> val r = l.find { it.id == k.id }; if (r != null) k.room = r else talk = null }; Notes.people(l) } }.onFailure { oops(it) } } }

    fun met(p: Person) { people = people + (p.id to p) }
    fun hear(e: JSONObject) { when (e.s("ev")) {
        "line" -> ui { line = e.optBoolean("on") }
        "out" -> { if (Lent.here) Lent.out(); leave(false); Notes.word(t("Sign in again"), t("This phone is no longer signed in to your astraID.")) }
        "chat" -> chat(e)
    } }
    private fun chat(e: JSONObject) { val c = e.s("chat"); when (e.s("do")) {
        "word" -> { val m = Msg(e.getJSONObject("msg"), System.currentTimeMillis()); ui { if (m.seq > 0) m.files.indices.forEach { parts.remove(m.id + it) }; take(c, m) }; refresh() }
        "list" -> { if (!on) me2() else refresh() }
        "read" -> { ui { Notes.gone(c) }; refresh() }
        "mark" -> refresh()
        "typing" -> ui { val l = typers[c].orEmpty().toMutableMap(); if (e.optBoolean("on")) l[e.s("who")] = now() + 7 else l.remove(e.s("who")); typers = typers + (c to l); main.postDelayed({ tidy() }, 7500) }
        "up", "down" -> { val k = e.s("id") + e.optInt("n"); val p = e.optDouble("part").toFloat(); ui { parts[k] = p } }
        "file" -> ui { val i = e.optInt("n"); val id = e.s("id"); parts.remove(id + i); val k = talk ?: return@ui; val m = k.find(id) ?: return@ui; if (k.id != c || m.files.size <= i) return@ui; val v = JSONObject(m.v.toString()); v.getJSONArray("files").getJSONObject(i).put("path", e.s("path")); put(k, Msg(v, m.born)) }
        "failed" -> { ui { val k = talk ?: return@ui; val m = k.find(e.s("id")) ?: return@ui; if (k.id == c) put(k, Msg(JSONObject(m.v.toString()).put("state", "failed").put("why", e.s("why")), m.born)) }; refresh() }
        "lost" -> { ui { talk?.takeIf { it.id == c }?.let { k -> k.msgs = k.msgs.filter { it.id != e.s("id") } } }; refresh() }
        "note" -> Notes.show(e)
        "count" -> {}
    } }
    private fun tidy() { val n = now(); typers = typers.mapValues { (_, l) -> l.filter { it.value > n } }.filter { it.value.isNotEmpty() } }
    fun writing(c: String) = typers[c].orEmpty().keys.filter { it != mine }
    private fun put(k: Talk, m: Msg) { k.msgs = k.msgs.map { if (it.id == m.id) m else it } }

    // ---- the conversation that is open
    fun go(id: String, near: String = "", then: (Talk) -> Unit = {}) { work.execute { settle(); runCatching {
        val c = chats.find { it.id == id }; val n = c?.unread ?: 0; val v = ask("chat.open", obj("chat" to id, "most" to if (near.isEmpty()) (n + 30).coerceIn(80, 300) else 100, "to" to near.ifEmpty { null })) as JSONObject; val l = v.l("list").map { Msg(it) }
        ui { val old = talk; val k = if (old?.id == id) old else Talk(id, Room(v.getJSONObject("room"))); if (k !== old) { if (old != null) draft(old); prefs.getString("draft $id", "")?.takeIf { it.isNotEmpty() }?.let { d -> k.writer.edit { replace(0, length, d) } } }
            k.room = Room(v.getJSONObject("room")); k.msgs = l; k.more = v.optBoolean("more"); k.later = v.l("later").map { Msg(it) }; k.cut = near.isNotEmpty(); k.fresh = 0; k.lit = near
            if (n > 0 && near.isEmpty()) { val x = l.filter { !it.mine && it.t != "sys" && it.t != "gone" }; if (x.isNotEmpty()) { k.mark = x[(x.size - n).coerceAtLeast(0)].id; k.marks = n } }
            val at = if (near.isEmpty()) 0 else l.size - 1 - l.indexOfFirst { it.id == near }.coerceAtLeast(0); k.list.requestScrollToItem((at - if (near.isEmpty()) 0 else 2).coerceAtLeast(0)); page = ""; talk = k; seen(); then(k)
            if (n > 0 && near.isEmpty()) l.lastOrNull { !it.mine && it.effect in FULL }?.takeIf { x -> l.indexOf(x) >= l.size - n }?.let { fete(k, it) } }
    }.onFailure { oops(it) } } }
    fun jump(id: String) { val k = talk ?: return; val i = k.msgs.indexOfFirst { it.id == id }; if (i < 0 || k.cut) { go(k.id, id); return }; k.lit = id; ui { scroll?.invoke((k.msgs.size - 1 - i - 1).coerceAtLeast(0)) } }
    /** Set by the page: it glides there. */ var scroll: ((Int) -> Unit)? = null
    fun older() { val k = talk ?: return; if (k.busy || !k.more || k.msgs.isEmpty()) return; k.busy = true; val from = k.msgs[0].id; work.execute { runCatching { val v = ask("chat.open", obj("chat" to k.id, "before" to from, "most" to 60)) as JSONObject; val l = v.l("list").map { Msg(it) }; ui { val had = k.msgs.map { it.id }.toSet(); k.msgs = l.filter { it.id !in had } + k.msgs; k.more = v.optBoolean("more"); k.busy = false } }.onFailure { k.busy = false; oops(it) } } }
    fun bottom() { val k = talk ?: return; k.fresh = 0; if (k.cut) go(k.id) else scroll?.invoke(0) }
    fun shut() { talk?.let { draft(it) }; talk = null; seen() }
    fun draft(k: Talk) { val s = if (k.edit != null) k.before else k.writer.text.toString(); prefs.edit().apply { if (s.isBlank()) remove("draft ${k.id}") else putString("draft ${k.id}", s) }.apply() }
    /** What one has before the eyes counts as read, and nothing is told of it. */
    fun seen() { val c = talk?.id?.takeIf { open && page.isEmpty() } ?: ""; if (on || Sms.its(c)) work.execute { runCatching { ask("chat.seen", obj("chat" to c)) } } }
    fun look(yes: Boolean) { open = yes; if (yes) { Sms.look(); if (Sms.on) refresh(); if (signed) work.execute { runCatching { ask("wake"); if (on) Stay.go() } } } else talk?.let { draft(it) }; seen() }
    /** The network is another one. */
    fun wake() { work.execute { runCatching { ask("wake", obj("sure" to true)) } } }

    /** A message came, or one changed. */
    private fun take(c: String, m: Msg) { typers[c]?.let { l -> if (m.who in l) typers = typers + (c to l - m.who) }; val k = talk ?: return; if (k.id != c) return
        val o = k.find(m.id); if (o != null) { val x = Msg(m.v, o.born); put(k, x); if (m.t == "game" && m.moves.size > o.moves.size) { val g = Game.of(x); if (g.over && g.won.isNotEmpty()) k.party = Party("confetti", "") }; return }
        if (m.t == "gone" || k.cut && !m.mine) return; if (k.cut) { go(c); return }
        val end = k.below; k.msgs = k.msgs + m; k.later = k.later.filter { it.id != m.id }; if (m.mine) k.mark = "" else if (!end && !m.quiet) k.fresh++; if (end || m.mine) k.list.requestScrollToItem(0)
        if (open || m.mine) { if (!m.quiet) Sounds.play(if (m.mine) "sent" else "came"); fete(k, m) }; if (open) seen()
        if (k.msgs.size > 500 && end) { k.msgs = k.msgs.takeLast(250); k.more = true } }
    val FULL = listOf("balloons", "confetti", "fireworks", "hearts", "snow", "echo")
    fun fete(k: Talk, m: Msg) { if (!flag("effects") || m.effect !in FULL) return; k.party = Party(m.effect, if (m.effect == "echo") m.text.take(60) else "") }

    // ---- what goes out
    fun send(c: String, body: JSONObject, files: List<Any> = emptyList(), at: Long = 0, then: (Any?) -> Unit = {}) = order("chat.send", obj("chat" to c, "body" to body, "files" to files, "at" to at), then)
    /** Anything but words: it may answer something. */
    fun give(body: JSONObject, files: List<Any> = emptyList()) { val k = talk ?: return; k.reply?.let { body.put("re", it.id) }; k.reply = null; k.tray = ""; if (k.cut) bottom(); send(k.id, body, files) }
    fun react(m: Msg, s: String) { val k = talk ?: return; send(k.id, obj("t" to "react", "of" to m.id, "emoji" to if (m.reacts[mine] == s) "" else s)) }
    fun own(c: String, vararg p: Pair<String, Any?>) = order("chat.own", obj("chat" to c, "with" to obj(*p)))
    fun turn(c: String, to: String) { if (to != "in" && talk?.id == c) shut(); order("chat.turn", obj("chat" to c, "to" to to)) { refresh() } }
    /** A file of a message, fetched if need be. Not on the thread of the screen. */
    fun file(c: String, m: Msg, i: Int = 0): File? { val f = m.files.getOrNull(i) ?: return null; if (f.path.isNotEmpty()) return File(f.path); return runCatching { File(ask("chat.fetch", obj("chat" to c, "id" to m.id, "n" to i)) as String) }.onFailure { if (it.message != "busy") oops(it) }.getOrNull() }
    fun fetch(c: String, m: Msg, i: Int = 0) { val k = m.id + i; if (parts[k] != null) return; parts[k] = 0f; work.execute { if (file(c, m, i) == null) ui { parts.remove(k) } } }

    class Update(val version: String, val file: String, val size: Long)
    class Given(val files: List<Clip>, val text: String, val msg: Msg? = null, val from: String = "")
    /** Is there a newer one? It does not come from a store, so it looks itself. */
    fun update() { if (Lent.here) return; work.execute { runCatching { val l = ask("tools") as JSONArray; val x = (0 until l.length()).map { l.getJSONObject(it) }.find { it.s("system") == "android-mechat" } ?: return@runCatching; if (newer(BuildConfig.VERSION_NAME, x.s("version"))) ui { news = Update(x.s("version"), x.s("file"), x.optLong("size")) } }.onFailure { warn("update", it) } } }
    fun newer(old: String, new: String): Boolean { val f = { s: String -> s.split('.', '-').map { it.toIntOrNull() ?: 0 } }; val (a, b) = f(old) to f(new); for (i in 0 until maxOf(a.size, b.size)) { val d = (b.getOrNull(i) ?: 0) - (a.getOrNull(i) ?: 0); if (d != 0) return d > 0 }; return false }
}
class App : Application() { override fun onCreate() { super.onCreate(); Hub.start(this) } }
