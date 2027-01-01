package it.astraos.sysboard

import android.content.ContentProvider
import android.content.ContentValues
import android.net.Uri
import android.os.Bundle
import android.os.FileObserver
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import org.json.JSONObject
import java.io.File

/**
 * Between SysBoard and the parts of the system that need the account: the one that keeps the lines to one's computers
 * (phone/app, built as "system") and MeChat. SysBoard has the account; it lends it to apps with our own signature only.
 */
class Mine(private val sh: Shell) {
    companion object {
        const val OURS = "it.astraos.permission.OURS"
        val THERE: Uri = Uri.parse("content://it.astraos.beside")
        val HERE: Uri = Uri.parse("content://it.astraos.sysboard.me/me")
    }
    private val back = HandlerThread("mine").apply { start() }.let { Handler(it.looper) }
    private val dir get() = File(sh.createDeviceProtectedStorageContext().filesDir, "me")
    private val eyes = ArrayList<FileObserver>()

    fun begin() { val d = File(dir, "device").apply { mkdirs() }; for ((f, n) in listOf(dir to "astraid.json", d to "state.json")) eyes += object : FileObserver(f, CLOSE_WRITE or MOVED_TO or DELETE) { override fun onEvent(e: Int, p: String?) { if (p == n) { runCatching { sh.contentResolver.notifyChange(HERE, null) }; if (n == "astraid.json") sh.own.look(true) } } }.apply { startWatching() }; act("push") }
    /** What is wanted of the part that keeps the lines: "send ID", "yes X", "want notes 1"… (Before the phone is opened for the first time it is not there.) */
    fun act(with: String) { back.post { runCatching { sh.contentResolver.call(THERE, with.substringBefore(' '), with.substringAfter(' ', ""), null) }.onFailure { Log.w(Shell.TAG, "beside, ${with.substringBefore(' ')}: $it") } } }

    /** Asked at our server in the name of whoever is signed in: the answer, or {"wrong": why}. Whoever calls it waits. */
    fun asks(how: String, path: String, with: JSONObject? = null): Any = org.json.JSONTokener(Rom.asks(dir.path, how, path, with?.toString().orEmpty())).nextValue()
    fun signed() = File(dir, "astraid.json").length() > 2
    /** Our server: the one where the account is. (A system for trying things out can be told another.) */
    fun base(me: String? = runCatching { File(dir, "astraid.json").readText() }.getOrNull()) = (if (sh.testing) android.provider.Settings.Global.getString(sh.contentResolver, "astra_server").orEmpty() else "").ifEmpty { runCatching { JSONObject(me.orEmpty()).optString("base") }.getOrNull().orEmpty() }.ifEmpty { "https://astraos.it" }
    /** The account as signing in has left it, and the pass of this phone: who asks has them for as long as they are ours. */
    fun lend() = Bundle().apply {
        val me = runCatching { File(dir, "astraid.json").readText() }.getOrNull().orEmpty(); putString("me", me); putString("pass", runCatching { JSONObject(File(dir, "device/state.json").readText()).optString("pass") }.getOrNull().orEmpty())
        putString("base", base(me)); putString("name", sh.first.name()); putBoolean("test", sh.testing)
    }
    /** How it is there, for the pages and the control centre. */
    fun heard(v: JSONObject) { val pcs = v.optString("computer"); v.remove("computer"); sh.sys.say("beside" to v, "computer" to pcs) }
}

/** The door for them. (Android asks at a provider only whether it may be reached at all: each call looks at the permission itself.) */
class MineDoor : ContentProvider() {
    override fun onCreate() = true
    override fun call(what: String, with: String?, more: Bundle?): Bundle? { context!!.enforceCallingOrSelfPermission(Mine.OURS, what); val sh = Shell.now ?: return null
        when (what) { "me" -> return sh.mine.lend(); "beside" -> sh.mine.heard(JSONObject(with ?: "{}")); "page" -> sh.say("page", with.orEmpty()); /* the server does not know this phone any more */ "out" -> sh.tell("leave", "null"); else -> Log.i(Shell.TAG, "mine: $what") }; return null }
    override fun query(u: Uri, a: Array<String>?, s: String?, b: Array<String>?, o: String?) = null
    override fun getType(u: Uri): String? = null
    override fun insert(u: Uri, v: ContentValues?): Uri? = null
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
}
