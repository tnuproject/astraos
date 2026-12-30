package it.astraos.player

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.net.Uri
import java.io.File
import java.util.Calendar
import org.json.JSONArray
import org.json.JSONObject

/** What is to be said at its time, also when the app is closed: a list of { id, title, text, at, days, h, m, ring } (sysboard/src/due.rs). */
object Due {
    private fun store(c: Context) = c.getSharedPreferences("due", 0)
    private fun list(c: Context): List<JSONObject> { val a = runCatching { JSONArray(store(c).getString("list", "[]")) }.getOrDefault(JSONArray()); return List(a.length()) { a.getJSONObject(it) } }
    fun keep(c: Context, s: String) { val old = list(c).map { it.optString("id") }; store(c).edit().putString("list", if (s == "null") "[]" else s).putString("later", Engine.word("Snooze")).putString("stop", Engine.word("Stop")).commit(); val am = c.getSystemService(AlarmManager::class.java); for (i in old) am.cancel(call(c, i)); plan(c) }
    private fun call(c: Context, id: String, what: String = "due") = PendingIntent.getBroadcast(c, (what + id).hashCode(), Intent(c, Bell::class.java).setAction("$what:$id"), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    /** When it is due next, in thousandths of a second since 1970. (`days`: 0 is Monday) */
    private fun next(o: JSONObject, now: Long): Long {
        val d = o.optJSONArray("days"); if (d == null || d.length() == 0) return (o.optDouble("at", 0.0) * 1000).toLong(); val on = List(d.length()) { d.getInt(it) }
        for (n in 0..7) { val t = Calendar.getInstance(); t.add(Calendar.DAY_OF_MONTH, n); t[Calendar.HOUR_OF_DAY] = o.optInt("h"); t[Calendar.MINUTE] = o.optInt("m"); t[Calendar.SECOND] = 0; t[Calendar.MILLISECOND] = 0; if (t.timeInMillis > now && (t[Calendar.DAY_OF_WEEK] + 5) % 7 in on) return t.timeInMillis }; return 0
    }
    fun plan(c: Context) {
        val am = c.getSystemService(AlarmManager::class.java); val now = System.currentTimeMillis(); val open = PendingIntent.getActivity(c, 0, Intent(c, Main::class.java), PendingIntent.FLAG_IMMUTABLE)
        for (o in list(c)) { val t = next(o, now); if (t <= now) continue; val p = call(c, o.optString("id")); if (o.optBoolean("ring")) am.setAlarmClock(AlarmManager.AlarmClockInfo(t, open), p) else if (am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, t, p) else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, t, p) }
    }
    fun say(c: Context, id: String) {
        val o = list(c).find { it.optString("id") == id } ?: return; plan(c); val m = c.getSystemService(NotificationManager::class.java); val name = c.applicationInfo.loadLabel(c.packageManager); val ring = o.optBoolean("ring")
        val to = PendingIntent.getActivity(c, id.hashCode(), Intent(c, Main::class.java).setAction("due:$id").putExtra("files", JSONArray().put(if (ring) "ring:$id" else "due:$id").toString()), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        if (!ring) m.createNotificationChannel(NotificationChannel("app", name, NotificationManager.IMPORTANCE_HIGH)) else if (m.getNotificationChannel("ring") == null) m.createNotificationChannel(NotificationChannel("ring", name, NotificationManager.IMPORTANCE_HIGH).apply { setBypassDnd(true); enableVibration(true); vibrationPattern = longArrayOf(0, 500, 500); setSound(tone(c), AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build()) })
        val b = Notification.Builder(c, if (ring) "ring" else "app").setSmallIcon(android.R.drawable.ic_popup_reminder).setContentTitle(o.optString("title").ifEmpty { name }).setContentText(o.optString("text")).setAutoCancel(true).setContentIntent(to).setCategory(if (ring) Notification.CATEGORY_ALARM else Notification.CATEGORY_REMINDER)
        if (ring) { b.setFullScreenIntent(to, true).setOngoing(true).setTimeoutAfter(300_000); b.addAction(Notification.Action.Builder(null, store(c).getString("later", "Snooze"), call(c, id, "later")).build()); b.addAction(Notification.Action.Builder(null, store(c).getString("stop", "Stop"), call(c, id, "stop")).build()) }
        val n = b.build(); if (ring) n.flags = n.flags or Notification.FLAG_INSISTENT; m.notify(id, 7, n)
    }
    fun hush(c: Context, id: String) = c.getSystemService(NotificationManager::class.java).cancel(id, 7)
    /** Nine minutes more. */
    fun later(c: Context, id: String) { hush(c, id); val o = list(c).find { it.optString("id") == id } ?: return; val a = JSONArray(store(c).getString("list", "[]")); a.put(JSONObject(o.toString()).put("id", "$id+").put("days", JSONArray()).put("at", System.currentTimeMillis() / 1000.0 + 540)); keep(c, a.toString()) }
    private fun tone(c: Context): Uri { val f = File(c.filesDir, "alarm.wav"); if (!f.exists()) Engine.bell("alarm", f.path); return Door.of(c, f.path).also { u -> for (p in listOf("com.android.systemui", "android")) runCatching { c.grantUriPermission(p, u, Intent.FLAG_GRANT_READ_URI_PERMISSION) } } }
}
class Bell : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) { val (k, id) = (i.action ?: "").let { it.substringBefore(':') to it.substringAfter(':', "") }; when (k) { "due" -> Due.say(c, id); "stop" -> Due.hush(c, id); "later" -> Due.later(c, id); "talk" -> Talk.say(c, id, JSONObject()); else -> Due.plan(c) } }
}
