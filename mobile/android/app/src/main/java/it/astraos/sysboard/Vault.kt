package it.astraos.sysboard

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.os.PersistableBundle
import android.os.SystemClock
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Names and passwords that are kept on this phone. The keyboard offers them where they belong and asks whether a new one is to be
 *  kept; the page behind the settings shows them once the code of the phone was typed. They lie in a file of SysBoard's own, closed
 *  with a key that the phone does not give away, and go nowhere else. */
class Vault(private val sh: Shell) {
    /** `at`: where it belongs, "app:PACKAGE" or "web:HOST". */
    class Item(val id: String, val name: String, val user: String, val word: String, val time: Long, val at: List<String>)

    private val file get() = File(sh.filesDir, "vault")
    private fun key(): SecretKey { val s = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }; (s.getKey("vault", null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(KeyGenParameterSpec.Builder("vault", KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build()) }.generateKey() }
    private fun list(a: JSONArray) = (0 until a.length()).map { a.getString(it) }
    private fun read(): JSONObject { val f = file; if (!f.exists()) return JSONObject(); val b = f.readBytes(); val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, b, 0, 12)) }; return JSONObject(String(c.doFinal(b, 12, b.size - 12), Charsets.UTF_8)) }
    private fun write(o: JSONObject) { val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key()) }; val t = File(file.path + ".new"); t.writeBytes(c.iv + c.doFinal(o.toString().toByteArray())); t.renameTo(file) }
    /** All of them. What cannot be read is not overwritten: then nothing is kept, and that is said in the log, without any of it. */
    @Synchronized fun all(): List<Item> = runCatching { val a = read().optJSONArray("all") ?: JSONArray(); (0 until a.length()).map { n -> a.getJSONObject(n).let { Item(it.getString("id"), it.optString("name"), it.optString("user"), it.getString("word"), it.optLong("time"), list(it.getJSONArray("at"))) } } }.onFailure { Log.w(Shell.TAG, "passwords: ${it.javaClass.simpleName}") }.getOrDefault(emptyList())
    @Synchronized private fun change(f: (JSONObject, MutableList<Item>) -> Unit) { runCatching { val o = read(); val l = ArrayList<Item>(); o.optJSONArray("all")?.let { a -> for (n in 0 until a.length()) a.getJSONObject(n).let { l += Item(it.getString("id"), it.optString("name"), it.optString("user"), it.getString("word"), it.optLong("time"), list(it.getJSONArray("at"))) } }; f(o, l)
        write(o.put("all", JSONArray(l.map { JSONObject().put("id", it.id).put("name", it.name).put("user", it.user).put("word", it.word).put("time", it.time).put("at", JSONArray(it.at)) }))) }.onFailure { Log.w(Shell.TAG, "passwords, to be kept: ${it.javaClass.simpleName}") } }
    fun keep(at: String, name: String, user: String, word: String) = change { _, l -> val old = l.indexOfFirst { i -> i.user == user && i.at.any { same(it, at) } }; val now = System.currentTimeMillis(); if (old >= 0) l[old] = l[old].let { Item(it.id, it.name, it.user, word, now, (it.at + at).distinct()) } else l += Item(java.util.UUID.randomUUID().toString().take(8), name, user, word, now, listOf(at).filter { it.isNotEmpty() }) }
    fun drop(id: String) = change { _, l -> l.removeAll { it.id == id } }
    /** Not for this one, and never again. */
    fun never(at: String) = change { o, _ -> o.put("never", JSONArray((list(o.optJSONArray("never") ?: JSONArray()) + at).distinct())) }
    @Synchronized private fun nevers(at: String) = runCatching { list(read().optJSONArray("never") ?: JSONArray()).any { same(it, at) } }.getOrDefault(true)

    fun find(at: String): List<Item> = if (at.isEmpty()) emptyList() else all().filter { i -> i.at.any { same(it, at) } }.sortedByDescending { it.time }

    /** A new one: twenty signs in four groups, easy to read and to type once on another device. */
    fun fresh(): String { val r = SecureRandom(); val small = "abcdefghjkmnpqrstuvwxyz"; val great = "ABCDEFGHJKMNPQRSTUVWXYZ"; val digits = "23456789"; val s = CharArray(20) { small[r.nextInt(small.length)] }; val p = (0 until 20).shuffled(r); s[p[0]] = great[r.nextInt(great.length)]; s[p[1]] = great[r.nextInt(great.length)]; s[p[2]] = digits[r.nextInt(digits.length)]; s[p[3]] = digits[r.nextInt(digits.length)]; return String(s).chunked(5).joinToString("-") }

    /** What was just written into a field for a password is worth a question. */
    fun offer(at: String, user: String, word: String) { Thread {
        val had = find(at); if (word.length < 4 || had.any { it.word == word && (user.isEmpty() || it.user == user) } || nevers(at)) return@Thread
        val old = had.firstOrNull { it.user == user } ?: had.singleOrNull()?.takeIf { user.isEmpty() }; val (name, face) = called(at); val who = old?.user ?: user
        val text = if (who.isEmpty()) name else "$who · $name"
        val o = JSONObject().put("title", Rom.word(if (old == null) "Keep this password?" else "Change the password that is kept?")).put("text", text).put("face", face).put("knobs", JSONArray().put(JSONArray(listOf("yes", Rom.word(if (old == null) "Keep" else "Change"), true))).put(JSONArray(listOf("no", Rom.word("Not now"), false))).put(JSONArray(listOf("never", Rom.word("Never for this one"), false))))
        sh.main.post { Offers.show(sh, o) { x -> Thread { when (x) { "yes" -> keep(at, name, who, word); "never" -> never(at) } }.start() } }
    }.start() }
    /** What the place is called, and its picture. */
    fun called(at: String): Pair<String, String> { if (!at.startsWith("app:")) return at.substringAfter(':') to ""; val p = at.substring(4); return sh.apps.shown().firstOrNull { it[3] == p }?.let { (if (it[2].startsWith("shape:")) it[1] else Rom.word(it[1])) to it[2] } ?: (runCatching { sh.packageManager.getApplicationInfo(p, 0).loadLabel(sh.packageManager).toString() }.getOrDefault(p) to "") }

    // ---- the page behind the settings: open for two minutes after the code was typed
    private var open = 0L; private var shown = ""; private var wrong = false; private var seek = ""
    private fun opened() = !sh.getSystemService(android.app.KeyguardManager::class.java).isDeviceSecure || SystemClock.elapsedRealtime() - open < 120_000 && open > 0
    internal fun free() = opened()
    internal fun ask(l: Leaf) = door(l)
    fun shut() { open = 0; shown = "" }
    private fun door(l: Leaf): Leaf { l.group("", if (wrong) "That code is not right." else "The passwords are shown once the code of this phone was typed.") { line("word", "open", "Passcode", "v" to 4f) }; return l }
    internal fun leaf(): Leaf { val l = Leaf("Passwords"); if (!opened()) return door(l); val v = all().sortedBy { it.name.lowercase() }
        l.group("", "They are kept on this phone alone, closed with a key that never leaves it. The keyboard offers them where they belong.") { go("keynew", "Add a password", "sym" to "plus.bold", "col" to 0x32c75a); if (v.size > 9) line("text", "seek", "Search", "now" to seek) }
        val s = seek.lowercase(); l.group { for (i in v.filter { s.isEmpty() || s in it.name.lowercase() || s in it.user.lowercase() }) { val face = i.at.firstOrNull { it.startsWith("app:") }?.let { called(it).second }.orEmpty(); if (face.isNotEmpty()) go("keyone ${i.id}", i.name, "raw" to true, "icon" to face, "note" to i.user.ifEmpty { null }) else go("keyone ${i.id}", i.name, "raw" to true, "sym" to "globe.bold", "col" to 0x2f8bf0, "note" to i.user.ifEmpty { null }) } }
        return l }
    internal fun one(id: String): Leaf { val i = if (opened()) all().firstOrNull { it.id == id } else null; val l = Leaf(i?.name ?: "Passwords"); if (!opened()) return door(l); i ?: return l
        val face = i.at.firstOrNull { it.startsWith("app:") }?.let { called(it).second }.orEmpty(); l.group { if (face.isNotEmpty()) line("hero", "", i.name, "raw" to true, "icon" to face) else line("hero", "", i.name, "raw" to true, "sym" to "globe.bold", "col" to 0x2f8bf0) }
        l.group { if (i.user.isNotEmpty()) act("user", "Name", "now" to i.user); act("word", "Password", "now" to if (shown == id) i.word else "••••••••") ; if (shown != id) act("show", "Show it") }
        l.group("", "What is copied is forgotten after a minute.") { if (i.user.isNotEmpty()) act("user", "Copy the name"); act("word", "Copy the password") }
        l.group("Belongs to") { for (a in i.at) info(called(a).first, if (a.startsWith("app:")) "App" else "Site", "raw" to true) }
        l.group { line("ask", "drop", "Delete this password", "red" to true, "now" to "Delete", "note" to "It is gone from this phone, and nobody else has it.") }; return l }
    private var site = ""; private var user = ""
    internal fun new(): Leaf { val l = Leaf("Add a password"); if (!opened()) return door(l); l.group("", if (site.isEmpty()) "The address of the site, like example.org." else "") { line("text", "site", "Site", "now" to site) }; if (site.isNotEmpty()) l.group { line("text", "user", "Name", "now" to user) }; if (user.isNotEmpty()) l.group("", "With this it is kept.") { line("word", "word", "Password", "v" to 1f) }; return l }
    fun did(p: String, id: String, x: String) { val a = p.substringAfter(' ', ""); when (id) {
        "open" -> { wrong = !sh.sys.right(x); if (!wrong) open = SystemClock.elapsedRealtime() }
        "seek" -> seek = x.trim()
        else -> if (opened()) { open = SystemClock.elapsedRealtime(); when (id) {
            "show" -> shown = a; "user" -> if (p.startsWith("keyone")) all().firstOrNull { it.id == a }?.let { copy(it.user, false) } else user = x.trim(); "site" -> site = host(x.trim())
            "word" -> if (p.startsWith("keyone")) all().firstOrNull { it.id == a }?.let { copy(it.word, true) } else if (site.isNotEmpty() && x.isNotEmpty()) { keep("web:$site", site, user, x); site = ""; user = ""; sh.tell("page", "\"x>keys\"") }
            "drop" -> { drop(a); sh.tell("page", "\"x>keys\"") } } } } }
    private fun copy(s: String, secret: Boolean) { val c = sh.getSystemService(ClipboardManager::class.java); val d = ClipData.newPlainText("", s); if (secret) d.description.extras = PersistableBundle().apply { putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true) }; sh.main.post { c.setPrimaryClip(d); Sounds.play(sh, "done"); if (secret) sh.main.postDelayed({ if (c.primaryClip?.getItemAt(0)?.text?.toString() == s) c.clearPrimaryClip() }, 60_000) } }

    companion object {
        /** Ends under which everybody can have a place of their own: two of those have nothing to do with each other. */
        private val shared = setOf("github.io", "gitlab.io", "pages.dev", "workers.dev", "web.app", "firebaseapp.com", "vercel.app", "netlify.app", "herokuapp.com", "blogspot.com", "wordpress.com", "weebly.com", "wixsite.com", "altervista.org", "myshopify.com", "azurewebsites.net", "cloudfront.net", "amazonaws.com", "appspot.com", "onrender.com", "fly.dev", "glitch.me", "neocities.org", "tumblr.com", "duckdns.org", "ngrok.io", "ngrok-free.app", "surge.sh", "webflow.io", "framer.website", "notion.site", "ddns.net", "home.arpa")
        private val second = setOf("co", "com", "org", "net", "gov", "gob", "gouv", "edu", "ac", "or", "ne", "go", "nom", "ltd", "plc", "me", "sch", "in", "firm", "gen", "ind", "id", "web", "info")
        fun host(s: String) = s.substringAfter("://").substringBefore('/').substringBefore('?').substringAfterLast('@').substringBefore(':').lowercase().removePrefix("www.").trim('.')
        /** The part of an address that belongs to one owner; numbers and names at home stand for themselves. */
        fun owner(h: String): String { val p = h.split('.'); if (p.size < 3 || p.last().all { it.isDigit() } || ':' in h) return h; val two = p.takeLast(2).joinToString("."); return if (two in shared || p.last().length == 2 && p[p.size - 2] in second) p.takeLast(3).joinToString(".") else two }
        fun same(a: String, b: String) = a == b || a.startsWith("web:") && b.startsWith("web:") && owner(host(a.substring(4))) == owner(host(b.substring(4)))
    }
}
