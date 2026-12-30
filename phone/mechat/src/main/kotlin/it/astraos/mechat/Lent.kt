package it.astraos.mechat

import android.content.pm.ApplicationInfo
import android.database.ContentObserver
import android.net.Uri
import android.os.Bundle
import org.json.JSONObject

/**
 * On a phone with astraOS the system has the account (SysBoard, Mine.kt), and lends it: nobody signs in here, and signing out is
 * done in the settings. On all other phones there is no such door, and nothing of this happens.
 */
object Lent {
    private val door: Uri = Uri.parse("content://it.astraos.sysboard.me/me")
    /** Is it there, and a part of the system? (Another app could give itself this name, and an account that is not ours.) */
    val here: Boolean by lazy { val c = Hub.app; runCatching { c.packageManager.resolveContentProvider(door.authority!!, 0)?.applicationInfo?.let { it.packageName == "it.astraos.sysboard" && it.flags and ApplicationInfo.FLAG_SYSTEM != 0 } == true && c.checkSelfPermission("it.astraos.permission.OURS") == android.content.pm.PackageManager.PERMISSION_GRANTED }.getOrDefault(false) }
    private fun ask(what: String, with: String? = null): Bundle? = runCatching { Hub.app.contentResolver.call(door, what, with, null) }.onFailure { Hub.warn("lent, $what", it) }.getOrNull()
    val base: String get() = (if (here) ask("me")?.getString("base") else null)?.trimEnd('/')?.ifEmpty { null } ?: BuildConfig.BASE
    /** The account, as the engine wants it: with the pass of this phone, and as the second line of it. */
    fun me(): JSONObject? { val b = ask("me") ?: return null; return runCatching { JSONObject(b.getString("me").orEmpty()) }.getOrNull()?.takeIf { it.s("token").isNotEmpty() }?.put("pass", b.getString("pass").orEmpty())?.put("lent", true) }
    fun watch(f: () -> Unit) { Hub.app.contentResolver.registerContentObserver(door, false, object : ContentObserver(null) { override fun onChange(self: Boolean) = f() }) }
    /** The page of the settings where one signs in. */
    fun settings() { Hub.work.execute { ask("page", "astraid") } }
    fun out() { ask("out") }
}
