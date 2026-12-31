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
    fun who(a: App): Bundle? { val m = me() ?: return null; val k = kept(a); if (k == null && !a.ours) return null; return Bundle().apply { putString("me", known(m, a.ours || k!!.mail)) } }
    private fun known(m: JSONObject, mail: Boolean) = JSONObject().put("name", m.optString("name")).apply { if (mail) put("mail", m.optString("mail")) }.toString()

    /** Asks the person if it must. `more`: "client" with "proof" and "nonce" (a server wants a code), "mail" (it would like the address). */
    fun ask(a: App, uid: Int, more: Bundle, ear: ResultReceiver) {
        fun no(why: String) = ear.send(0, Bundle().apply { putString("wrong", why) })
        val client = more.getString("client").orEmpty(); val mail = more.getBoolean("mail"); val m = me(); val k = kept(a)
        if (m != null && (a.ours || k != null && k.client == client && (k.mail || !mail))) return give(a, m, client, mail, more, ear)
        // (only who is looked at may put a question in front of somebody, and after a no not again at once)
        synchronized(turn) { if (!seen(uid)) return no("The app is not in front"); if (open) return no("Something else is being asked"); if (SystemClock.elapsedRealtime() < (later[a.pack] ?: 0)) return no("They have said no"); open = true }
        val (n, f) = runCatching { face(a.pack) }.getOrElse { a.pack to "" }; fun done() = synchronized(turn) { open = false }
        val w = { s: String, x: Array<String> -> x.fold(Rom.word(s)) { o, v -> o.replaceFirst("{}", v) } }; fun knob(id: String, word: String, strong: Boolean = false) = JSONArray(listOf(id, word, strong))
        val o = JSONObject().put("face", f)
        if (m == null) o.put("title", w("Sign in to {} with astraID?", arrayOf(n))).put("text", "You are not signed in on this phone yet. You do it once, for every app that asks.").put("knobs", JSONArray(listOf(knob("no", "Not now"), knob("in", "Sign in", true))))
        else o.put("title", w("Sign in to {} with astraID?", arrayOf(n))).put("text", if (mail) w("The app gets your name, {}, and your email address if you like. It never sees your password.", arrayOf(m.optString("name"))) else w("The app gets your name, {}. It never sees your password.", arrayOf(m.optString("name"))))
            .put("knobs", JSONArray(if (mail) listOf(knob("mail", "Continue", true), knob("yes", "Continue without the address"), knob("no", "Not now")) else listOf(knob("no", "Not now"), knob("yes", "Continue", true))))
        sh.main.post { Offers.show(sh, o) { x -> done(); when (x) {
            "in" -> { sh.say("page", "astraid"); no("Nobody is signed in") }
            "yes", "mail" -> Thread { runCatching { sh.store().edit().putString("enter ${a.pack}", JSONObject().put("sign", a.sign).put("who", m!!.optString("id")).put("client", client).put("mail", x == "mail").put("since", System.currentTimeMillis()).toString()).apply(); give(a, m, client, x == "mail", more, ear) }.onFailure { Log.w(Shell.TAG, "enter: $it"); no("Something went wrong") } }.start()
            else -> { synchronized(turn) { later[a.pack] = SystemClock.elapsedRealtime() + 20_000 }; no("They have said no") } } } }
    }
    private fun give(a: App, m: JSONObject, client: String, mail: Boolean, more: Bundle, ear: ResultReceiver) {
        val b = Bundle().apply { putString("me", known(m, mail)) }; if (client.isEmpty()) return ear.send(1, b)
        val r = JSONObject(Rom.asks(dir.path, "POST", "/api/enter/yes", JSONObject().put("client", client).put("to", a.at).put("proof", more.getString("proof").orEmpty()).put("nonce", more.getString("nonce").orEmpty()).put("mail", mail).toString()))
        if (r.has("code")) ear.send(1, b.apply { putString("code", r.getString("code")); putString("to", a.at) }) else { sh.store().edit().remove("enter ${a.pack}").apply(); ear.send(0, Bundle().apply { putString("wrong", r.optString("wrong", "Something went wrong")) }) }
    }
    private fun seen(uid: Int) = runCatching { (Hidden.call(sh.getSystemService(ActivityManager::class.java), "getUidImportance", uid) as Int) <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND }.getOrDefault(false)
    private fun face(p: String): Pair<String, String> { sh.apps.known(p)?.let { return it.first to it.second }; val pm = sh.packageManager; val i = pm.getApplicationInfo(p, 0); runCatching { sh.picture("app.$p", sh.apps.face(i.loadIcon(pm))) }; return i.loadLabel(pm).toString().filter { !it.isISOControl() }.take(40) to "plate:app.$p" }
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
