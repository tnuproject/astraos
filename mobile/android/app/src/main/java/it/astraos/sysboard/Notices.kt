package it.astraos.sysboard

import android.app.Notification
import android.content.ComponentName
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import org.json.JSONArray
import org.json.JSONObject

/** The notices of all apps. Android gives them to us, SysBoard shows them. */
class Notices : NotificationListenerService() {
    companion object { var now: Notices? = null }
    private val keys = HashMap<Int, String>(); private var count = 1
    override fun onListenerConnected() { now = this; Shell.now?.sys?.listen(ComponentName(this, Notices::class.java)); all() }
    override fun onListenerDisconnected() { now = null }
    override fun onNotificationPosted(s: StatusBarNotification) = all()
    override fun onNotificationRemoved(s: StatusBarNotification) = all()
    private fun number(k: String) = keys.entries.firstOrNull { it.value == k }?.key ?: (count++).also { keys[it] = k }
    private fun age(ms: Long): String { val m = (System.currentTimeMillis() - ms) / 60000; return when { m < 1 -> ""; m < 60 -> "$m min"; m < 1440 -> "${m / 60} h"; else -> "${m / 1440} d" } }
    private fun all() {
        val sh = Shell.now ?: return; val rank = currentRanking; val a = JSONArray(); val r = Ranking()
        for (s in runCatching { activeNotifications }.getOrNull().orEmpty()) { val n = s.notification; val x = n.extras; val title = x.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty(); val text = (x.getCharSequence(Notification.EXTRA_TEXT) ?: x.getCharSequence(Notification.EXTRA_BIG_TEXT))?.toString().orEmpty()
            if (title.isEmpty() && text.isEmpty() || n.flags and Notification.FLAG_GROUP_SUMMARY != 0 || n.category == Notification.CATEGORY_TRANSPORT || rank.getRanking(s.key, r) && r.importance < 2) continue
            a.put(JSONObject().put("id", number(s.key)).put("app", sh.apps.idOf(s.packageName) ?: s.packageName).put("title", title.ifEmpty { text }).put("text", if (title.isEmpty()) "" else text.replace('\n', ' ')).put("when", age(s.postTime))) }
        sh.tell("notes", a.toString())
    }
    fun drop(id: Int) { keys[id]?.let(::cancelNotification) }
    fun open(id: Int) { val s = activeNotifications.firstOrNull { it.key == keys[id] } ?: return; runCatching { s.notification.contentIntent?.send() }; if (s.notification.flags and Notification.FLAG_AUTO_CANCEL != 0) cancelNotification(s.key) }
}
