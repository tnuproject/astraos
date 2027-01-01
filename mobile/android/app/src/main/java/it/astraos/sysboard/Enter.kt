package it.astraos.sysboard

import android.app.ActivityManager
import android.content.ContentProvider
import android.content.ContentValues
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.ResultReceiver
import android.os.SystemClock
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

/**
 * astraID services: who is signed in on this phone need not sign in once more in every app. An app asks at the door
 * (`content://it.astraos.sysboard.id`), the person says yes once, and it gets a name - never the password, nor the account itself.
 * With a server of its own it gets a code for it, as "Enter with astraID" on a page does (docs/astraid.md).
 */
class Enter(private val sh: Shell) {
    /** Who asks, as Android knows it: the package and the sum of the certificate that it is signed with. */
    class App(val pack: String, val sign: String, val ours: Boolean) { val at get() = "app://$pack/$sign" }
    class Kept(val pack: String, val client: String, val mail: Boolean, val since: Long)
    private companion object { const val NO = "They have said no" }
    private val turn = Any(); private var open = false; private val later = HashMap<String, Long>()
    private val dir get() = File(sh.createDeviceProtectedStorageContext().filesDir, "me")
    private fun me(): JSONObject? = runCatching { JSONObject(File(dir, "astraid.json").readText()) }.getOrNull()?.takeIf { it.optString("token").isNotEmpty() }

    fun app(uid: Int): App? { val pm = sh.packageManager; val p = pm.getPackagesForUid(uid)?.singleOrNull() ?: return null; val i = pm.getPackageInfo(p, PackageManager.PackageInfoFlags.of(PackageManager.GET_SIGNING_CERTIFICATES.toLong())); val s = i.signingInfo?.apkContentsSigners?.singleOrNull() ?: return null
        return App(p, MessageDigest.getInstance("SHA-256").digest(s.toByteArray()).joinToString("") { "%02x".format(it) }, p.startsWith("it.astraos.") && (i.applicationInfo?.flags ?: 0) and ApplicationInfo.FLAG_SYSTEM != 0) }
    /** What the person has said yes to. (A package with the same name from somebody else has another certificate, and nothing of it.) */
    private fun kept(a: App): Kept? = sh.store().getString("enter ${a.pack}", null)?.let(::JSONObject)?.takeIf { it.optString("sign") == a.sign && it.optString("who") == me()?.optString("id") }?.let { Kept(a.pack, it.optString("client"), it.optBoolean("mail"), it.optLong("since")) }
    fun all(): List<Kept> = sh.store().all.keys.filter { it.startsWith("enter ") }.mapNotNull { k -> runCatching { JSONObject(sh.store().getString(k, "{}")!!).takeIf { it.optString("who") == me()?.optString("id") }?.let { Kept(k.removePrefix("enter "), it.optString("client"), it.optBoolean("mail"), it.optLong("since")) } }.getOrNull() }
    /** No more: here at once, and at our server too if it has a code from there. */
    fun drop(p: String) { val k = all().firstOrNull { it.pack == p }; sh.store().edit().remove("enter $p").apply(); if (k != null && k.client.isNotEmpty()) Rom.asks(dir.path, "DELETE", "/api/enter/mine/${k.client}", "") }

    /** What it may know without a question; nothing, if it has to ask. */
    fun who(a: App): Bundle? { val m = me() ?: return null; val k = kept(a); if (k == null && !a.ours) return null; return told(m, a.ours || k!!.mail) }
    /** Their name, their address if they have agreed to that, and their picture (a small JPEG). */
    private fun told(m: JSONObject, mail: Boolean) = Bundle().apply { putString("me", JSONObject().put("name", m.optString("name")).apply { if (mail) put("mail", m.optString("mail")) }.toString()); sh.own.file()?.let { f -> runCatching { putByteArray("face", f.readBytes()) } } }

    /**
     * Asks the person if it must. `more`: "client" with "proof" and "nonce" (a server wants a code), "mail" (it would like the address).
     * Our browser asks for sites: "to" is where the site wants people to come back to. Our server knows which addresses are the site's,
     * and what it is called; where the person has said yes before, nothing is asked again.
     */
    fun ask(a: App, uid: Int, more: Bundle, ear: ResultReceiver) {
        fun no(why: String) = ear.send(0, Bundle().apply { putString("wrong", why) })
        val client = more.getString("client").orEmpty(); val to = more.getString("to").orEmpty(); val mail = more.getBoolean("mail"); val m = me(); val k = kept(a); var site = ""; var host = ""
        if (to.isNotEmpty()) {
            if (!a.ours) return no("Only the browser asks for sites"); if (m == null) return no("Nobody is signed in"); val was = sites().firstOrNull { it.optString("client") == client }
            val c = JSONObject(Rom.asks(dir.path, "GET", "/api/enter/site?id=${Uri.encode(client)}&to=${Uri.encode(to)}", "")); site = c.optString("name"); host = Uri.parse(to).host.orEmpty(); if (site.isEmpty()) return no(c.optString("wrong", "This site is not known"))
            if (c.optBoolean("known") && was != null && (was.optBoolean("mail") || !mail)) return give(a, m, client, mail, more, ear)
        } else if (m != null && (a.ours || k != null && k.client == client && (k.mail || !mail))) return give(a, m, client, mail, more, ear)
        // (only who is looked at may put a question in front of somebody, and after a no not again at once)
        synchronized(turn) { if (!seen(uid)) return no("The app is not in front"); if (open) return no("Something else is being asked"); if (SystemClock.elapsedRealtime() < (later[a.pack + client] ?: 0)) return no(NO); open = true }
        val (n, f) = runCatching { face(a.pack) }.getOrElse { a.pack to "" }; var on = true; fun done() = synchronized(turn) { open = false }
        fun w(s: String, x: String) = Rom.word(s).replaceFirst("{}", x)
        fun knob(id: String, word: String, strong: Boolean = false) = JSONArray(listOf(id, word, strong))
        fun sheet() = JSONObject().put("face", f).apply {
            if (m == null) put("title", w("Sign in to {} with astraID?", n)).put("text", "You are not signed in on this phone yet. You do it once, for every app that asks.").put("knobs", JSONArray(listOf(knob("no", "Not now"), knob("in", "Sign in", true))))
            else { put("title", w("Continue to {} with astraID?", site.ifEmpty { n })).put("text", if (host.isEmpty()) "It gets to know:" else w("{} gets to know:", host)).put("who", JSONArray(listOf(m.optString("name"), m.optString("mail"), sh.own.file()?.path.orEmpty()))); if (mail) put("mail", on)
                put("knobs", JSONArray(if (site.isEmpty()) listOf(knob("no", "Not now"), knob("yes", "Continue", true)) else listOf(knob("yes", "Continue", true), knob("other", "Use another astraID"), knob("no", "Not now")))) } }
        sh.main.post { Offers.show(sh, sheet()) { x -> if (x == "=mail") { on = !on; Offers.again(sh, sheet()) } else { done(); when (x) {
            "in" -> { sh.say("page", "astraid"); no("Nobody is signed in") }
            "other" -> no("Somebody else")
            "yes" -> Thread { runCatching { val o = JSONObject().put("who", m!!.optString("id")).put("client", client).put("mail", mail && on).put("since", System.currentTimeMillis()); if (site.isEmpty()) sh.store().edit().putString("enter ${a.pack}", o.put("sign", a.sign).toString()).apply() else sh.store().edit().putString("site $client", o.put("name", site).put("host", host).toString()).apply(); give(a, m, client, mail && on, more, ear) }.onFailure { Log.w(Shell.TAG, "enter: $it"); no("Something went wrong") } }.start()
            else -> { synchronized(turn) { later[a.pack + client] = SystemClock.elapsedRealtime() + 20_000 }; no(NO) } } } } }
    }
    /** The sites where this person has gone on with their astraID on this phone. */
    fun sites(): List<JSONObject> = sh.store().all.keys.filter { it.startsWith("site ") }.mapNotNull { k -> runCatching { JSONObject(sh.store().getString(k, "{}")!!) }.getOrNull()?.takeIf { it.optString("who") == me()?.optString("id") } }.sortedBy { it.optString("name").lowercase() }
    fun leave(client: String) { sh.store().edit().remove("site $client").apply(); Rom.asks(dir.path, "DELETE", "/api/enter/mine/$client", "") }
    private fun give(a: App, m: JSONObject, client: String, mail: Boolean, more: Bundle, ear: ResultReceiver) {
        val b = told(m, mail); if (client.isEmpty()) return ear.send(1, b); val to = more.getString("to").orEmpty().ifEmpty { a.at }
        val r = JSONObject(Rom.asks(dir.path, "POST", "/api/enter/yes", JSONObject().put("client", client).put("to", to).put("proof", more.getString("proof").orEmpty()).put("nonce", more.getString("nonce").orEmpty()).put("mail", mail).toString()))
        if (r.has("code")) ear.send(1, b.apply { putString("code", r.getString("code")); putString("to", to) }) else { sh.store().edit().remove(if (to == a.at) "enter ${a.pack}" else "site $client").apply(); ear.send(0, Bundle().apply { putString("wrong", r.optString("wrong", "Something went wrong")) }) }
    }
    private fun seen(uid: Int) = runCatching { (Hidden.call(sh.getSystemService(ActivityManager::class.java), "getUidImportance", uid) as Int) <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND }.getOrDefault(false)
    private fun face(p: String): Pair<String, String> { sh.apps.known(p)?.let { return it.first to it.second }; val pm = sh.packageManager; val i = pm.getApplicationInfo(p, 0); runCatching { sh.picture("app.$p", sh.apps.face(i.loadIcon(pm))) }; return i.loadLabel(pm).toString().filter { !it.isISOControl() }.take(40) to "shape:app.$p" }
}

/** The door: everybody may knock. "who": what it knows already, or nothing. "ask": with "ear", a ResultReceiver that hears the answer. */
class EnterDoor : ContentProvider() {
    override fun onCreate() = true
    override fun call(what: String, with: String?, more: Bundle?): Bundle? {
        val sh = Shell.now ?: return null; val uid = Binder.getCallingUid(); val pass = Binder.clearCallingIdentity()
        try { val a = sh.enter.app(uid) ?: return null; when (what) { "who" -> return sh.enter.who(a); "ask" -> { val b = more ?: return null; val ear = b.getParcelable("ear", ResultReceiver::class.java) ?: return null; Thread { runCatching { sh.enter.ask(a, uid, b, ear) }.onFailure { Log.w(Shell.TAG, "enter: $it"); ear.send(0, Bundle.EMPTY) } }.start(); return Bundle.EMPTY } }; return null } finally { Binder.restoreCallingIdentity(pass) }
    }
    override fun query(u: Uri, a: Array<String>?, s: String?, b: Array<String>?, o: String?) = null
    override fun getType(u: Uri): String? = null
    override fun insert(u: Uri, v: ContentValues?): Uri? = null
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
}
