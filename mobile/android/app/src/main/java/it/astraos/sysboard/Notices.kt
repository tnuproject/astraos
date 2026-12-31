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
    /** An app written in Lyra: that it waits for messages is nothing one has to be told. */
    private fun lyra(sh: Shell, p: String) = runCatching { sh.packageManager.getActivityInfo(ComponentName(p, "it.astraos.player.Main"), 0) }.isSuccess
    private fun number(k: String) = keys.entries.firstOrNull { it.value == k }?.key ?: (count++).also { keys[it] = k }
    private fun age(ms: Long): String { val m = (System.currentTimeMillis() - ms) / 60000; return when { m < 1 -> ""; m < 60 -> "$m min"; m < 1440 -> "${m / 60} h"; else -> "${m / 1440} d" } }
    fun all() {
        val sh = Shell.now ?: return; val rank = currentRanking; val a = JSONArray(); val r = Ranking(); val shy = Settings.Secure.getInt(sh.contentResolver, SHY, 1) == 0
        for (s in runCatching { activeNotifications }.getOrNull().orEmpty()) { val n = s.notification; val x = n.extras; val title = x.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty(); val text = (x.getCharSequence(Notification.EXTRA_TEXT) ?: x.getCharSequence(Notification.EXTRA_BIG_TEXT))?.toString().orEmpty()
            if (title.isEmpty() && text.isEmpty() || n.flags and Notification.FLAG_GROUP_SUMMARY != 0 || n.category == Notification.CATEGORY_TRANSPORT || rank.getRanking(s.key, r) && r.importance < 2 || quiet(s.packageName) || n.channelId == "near" && lyra(sh, s.packageName)) continue
            val fresh = s.key !in keys.values
            a.put(JSONObject().put("id", number(s.key)).put("app", if (n.channelId == "apps" && s.packageName == sh.packageName) "market" else of(sh, s.packageName)).put("title", title.ifEmpty { text }).put("text", if (title.isEmpty()) "" else text.replace('\n', ' ')).put("rings", rings(n)).put("acts", JSONArray(does(n).map { JSONArray(listOf(it.word, it.kind)) })).put("pic", face(sh, s)).put("mark", if (r.key == s.key && r.canShowBadge() && n.flags and Notification.FLAG_ONGOING_EVENT == 0) n.number.coerceIn(1, 999) else 0).put("when", age(s.postTime)).put("hide", if (n.visibility == Notification.VISIBILITY_SECRET) 2 else if (shy && n.visibility != Notification.VISIBILITY_PUBLIC) 1 else 0).put("pop", if (rings(n) && System.currentTimeMillis() - s.postTime < 60000) s.postTime else if (r.key == s.key && r.importance >= 3 && r.suppressedVisualEffects and NotificationManager.Policy.SUPPRESSED_EFFECT_PEEK == 0 && n.flags and (Notification.FLAG_ONGOING_EVENT or Notification.FLAG_LOCAL_ONLY) == 0 && System.currentTimeMillis() - s.postTime < 20000 && !(n.flags and Notification.FLAG_ONLY_ALERT_ONCE != 0 && !fresh)) s.postTime else 0)) }
        sh.tell("notes", a.toString())
    }
    private fun rings(n: Notification) = n.category == Notification.CATEGORY_CALL && n.fullScreenIntent != null || n.category == Notification.CATEGORY_ALARM
    /** What can be done from a notice. `kind`: 1 a no, 2 a yes, 3 an answer is written. The buttons of a call are not among the others. */
    private class Does(val word: String, val kind: Int, val go: android.app.PendingIntent?, val action: Notification.Action? = null)
    private fun does(n: Notification): List<Does> {
        val x = n.extras; fun of(k: String) = x.getParcelable(k, android.app.PendingIntent::class.java)
        val v = ArrayList<Does>()
        (of("android.declineIntent"))?.let { v += Does(Rom.word("Decline"), 1, it) }; (of("android.hangUpIntent"))?.let { v += Does(Rom.word("Hang Up"), 1, it) }; (of("android.answerIntent"))?.let { v += Does(Rom.word("Answer"), 2, it) }; if (v.isNotEmpty()) return v
        for (a in n.actions.orEmpty()) { if (a.isContextual || a.title.isNullOrBlank() || v.size == 3) continue; val free = a.remoteInputs?.any { it.allowFreeFormInput } == true; v += Does(a.title.toString().filter { !it.isISOControl() }.take(24), if (free) 3 else 0, a.actionIntent, a) }; return v
    }
    /** The picture of whom it is from: once for each picture. */
    private val pics = HashMap<Int, Long>()
    private fun face(sh: Shell, s: StatusBarNotification): String { val i = s.notification.getLargeIcon() ?: return ""; val id = number(s.key); val name = "note.$id"; if (pics[id] == s.postTime) return name
        return runCatching { val d = i.loadDrawable(sh) ?: return ""; val z = 132; val b = android.graphics.Bitmap.createBitmap(z, z, android.graphics.Bitmap.Config.ARGB_8888); val c = android.graphics.Canvas(b); val (w, h) = d.intrinsicWidth.coerceAtLeast(1) to d.intrinsicHeight.coerceAtLeast(1); val k = z / minOf(w, h).toFloat(); val (a, e) = (w * k).toInt() to (h * k).toInt(); d.setBounds((z - a) / 2, (z - e) / 2, (z + a) / 2, (z + e) / 2); d.draw(c); sh.picture(name, b); pics[id] = s.postTime; name }.getOrDefault("") }
    private val lets get() = android.app.ActivityOptions.makeBasic().setPendingIntentBackgroundActivityStartMode(android.app.ActivityOptions.MODE_BACKGROUND_ACTIVITY_START_ALLOWED).toBundle()
    /** "ID N", and the words of an answer behind them. */
    fun act(with: String) {
        val p = with.split(' ', limit = 3); val id = p[0].toInt(); val s = activeNotifications.firstOrNull { it.key == keys[id] } ?: return; val d = does(s.notification).getOrNull(p[1].toInt()) ?: return; val words = p.getOrNull(2); val a = d.action
        val i = if (words != null && a?.remoteInputs != null) android.content.Intent().also { x -> val b = android.os.Bundle(); for (r in a.remoteInputs) if (r.allowFreeFormInput) b.putCharSequence(r.resultKey, words); android.app.RemoteInput.addResultsToIntent(a.remoteInputs, x, b); android.app.RemoteInput.setResultsSource(x, android.app.RemoteInput.SOURCE_FREE_FORM_INPUT) } else null
        runCatching { d.go?.send(Shell.now ?: this, 0, i, null, null, null, lets) }.onFailure { android.util.Log.w(Shell.TAG, "act: $it") }; if (words == null && !rings(s.notification) && s.notification.flags and Notification.FLAG_AUTO_CANCEL != 0) cancelNotification(s.key)
    }
    fun drop(id: Int) { keys[id]?.let(::cancelNotification) }
    fun open(id: Int) { val s = activeNotifications.firstOrNull { it.key == keys[id] } ?: return; runCatching { s.notification.contentIntent?.send(Shell.now ?: this, 0, null, null, null, null, lets) }; if (s.notification.flags and Notification.FLAG_AUTO_CANCEL != 0) cancelNotification(s.key) }
}
