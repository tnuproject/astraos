package it.astraos.sysboard

import android.app.Notification
import android.app.NotificationManager
import android.content.ComponentName
import android.provider.Settings
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONArray
import org.json.JSONObject

/** The notices of all apps. Android gives them to us, SysBoard shows them. */
class Notices : NotificationListenerService() {
    companion object { var now: Notices? = null; const val SHY = "lock_screen_allow_private_notifications" }
    private val keys = HashMap<Int, String>(); private var count = 1
    /** What the parts below say to each other's users: a network without internet, a cable, a keyboard, a computer. SysBoard shows all
     *  that where it belongs, or in the settings; as a notice it would only be the voice of somebody nobody knows. */
    private val below = listOf("android", "com.android.systemui", "com.android.settings", "com.android.shell", "com.android.networkstack", "com.android.wifi", "com.android.permissioncontroller", "com.android.traceur", "com.android.bluetooth", "com.android.nfc", "com.android.cellbroadcast", "com.android.vpndialogs", "com.android.providers", "com.android.inputmethod", "com.android.rkpd", "com.android.safetycenter")
    private fun quiet(p: String) = p != "com.android.providers.downloads" && !p.startsWith("com.android.cellbroadcastreceiver") && below.any { p == it || p.startsWith("$it.") }
    /** Under which app it stands: calls that were missed belong to the telephone, what was fetched to the files. */
    private fun of(sh: Shell, p: String) = sh.apps.idOf(p) ?: when (p) { "com.android.server.telecom", "com.android.phone" -> "phone"; "com.android.providers.downloads" -> "files"; sh.packageName -> "settings"; else -> p }
    override fun onListenerConnected() { now = this; Shell.now?.sys?.listen(ComponentName(this, Notices::class.java)); all() }
    override fun onListenerDisconnected() { now = null }
    override fun onNotificationPosted(s: StatusBarNotification) = all()
    override fun onNotificationRemoved(s: StatusBarNotification) = all()
    private fun number(k: String) = keys.entries.firstOrNull { it.value == k }?.key ?: (count++).also { keys[it] = k }
    private fun age(ms: Long): String { val m = (System.currentTimeMillis() - ms) / 60000; return when { m < 1 -> ""; m < 60 -> "$m min"; m < 1440 -> "${m / 60} h"; else -> "${m / 1440} d" } }
    fun all() {
        val sh = Shell.now ?: return; val rank = currentRanking; val a = JSONArray(); val r = Ranking(); val shy = Settings.Secure.getInt(sh.contentResolver, SHY, 1) == 0
        for (s in runCatching { activeNotifications }.getOrNull().orEmpty()) { val n = s.notification; val x = n.extras; val title = x.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty(); val text = (x.getCharSequence(Notification.EXTRA_TEXT) ?: x.getCharSequence(Notification.EXTRA_BIG_TEXT))?.toString().orEmpty()
            if (title.isEmpty() && text.isEmpty() || n.flags and Notification.FLAG_GROUP_SUMMARY != 0 || n.category == Notification.CATEGORY_TRANSPORT || rank.getRanking(s.key, r) && r.importance < 2 || quiet(s.packageName)) continue
            val fresh = s.key !in keys.values
            a.put(JSONObject().put("id", number(s.key)).put("app", if (n.channelId == "apps" && s.packageName == sh.packageName) "market" else of(sh, s.packageName)).put("title", title.ifEmpty { text }).put("text", if (title.isEmpty()) "" else text.replace('\n', ' ')).put("rings", n.category == Notification.CATEGORY_CALL || n.category == Notification.CATEGORY_ALARM).put("when", age(s.postTime)).put("hide", if (n.visibility == Notification.VISIBILITY_SECRET) 2 else if (shy && n.visibility != Notification.VISIBILITY_PUBLIC) 1 else 0).put("pop", if (r.key == s.key && r.importance >= 3 && r.suppressedVisualEffects and NotificationManager.Policy.SUPPRESSED_EFFECT_PEEK == 0 && n.flags and (Notification.FLAG_ONGOING_EVENT or Notification.FLAG_LOCAL_ONLY) == 0 && System.currentTimeMillis() - s.postTime < 20000 && !(n.flags and Notification.FLAG_ONLY_ALERT_ONCE != 0 && !fresh)) s.postTime else 0)) }
        sh.tell("notes", a.toString())
    }
    fun drop(id: Int) { keys[id]?.let(::cancelNotification) }
    fun open(id: Int) { val s = activeNotifications.firstOrNull { it.key == keys[id] } ?: return; runCatching { s.notification.contentIntent?.send() }; if (s.notification.flags and Notification.FLAG_AUTO_CANCEL != 0) cancelNotification(s.key) }
}
