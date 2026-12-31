package it.astraos.sysboard

import android.app.AlarmManager
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.text.format.DateFormat
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/** Focus by the clock: it comes on at one hour and goes at another, every day. Whoever turns it on or off by hand in between is
 *  obeyed until the next time. */
class Night(private val sh: Shell) {
    private val at = "it.astraos.sysboard.NIGHT"; private val notes = sh.getSystemService(NotificationManager::class.java)!!; private val alarm = sh.getSystemService(AlarmManager::class.java)!!
    fun wanted() = sh.store().getBoolean("night", false)
    fun from() = sh.store().getInt("night.from", 22 * 60 + 30); fun to() = sh.store().getInt("night.to", 7 * 60)
    fun begin() { sh.registerReceiver(object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) = look() }, IntentFilter(at).apply { addAction(Intent.ACTION_TIME_CHANGED); addAction(Intent.ACTION_TIMEZONE_CHANGED) }, Context.RECEIVER_NOT_EXPORTED); look() }
    fun want(on: Boolean) { sh.store().edit().putBoolean("night", on).apply(); look() }
    fun hours(from: Int = from(), to: Int = to()) { sh.store().edit().putInt("night.from", from).putInt("night.to", to).remove("night.last").apply(); look() }

    /** Is it time? What was done for this night is not done twice. */
    fun look() {
        val s = sh.store(); val now = LocalDateTime.now(); val start = began(now, from(), to()).takeIf { wanted() }; val e = s.edit(); val on = notes.currentInterruptionFilter > NotificationManager.INTERRUPTION_FILTER_ALL
        if (start != null) { val key = "$start"; if (s.getString("night.last", "") != key) { e.putString("night.last", key); if (!on) { e.putBoolean("night.ours", true); sh.sys.set("focus", 1.0) } } }
        else if (s.getBoolean("night.ours", false)) { e.putBoolean("night.ours", false); if (on) sh.sys.set("focus", 0.0) }
        e.apply(); val p = PendingIntent.getBroadcast(sh, 41, Intent(at).setPackage(sh.packageName), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        if (!wanted()) return alarm.cancel(p); val next = listOf(from(), to()).map { m -> time(m).let { t -> now.toLocalDate().atTime(t).let { if (it > now) it else it.plusDays(1) } } }.min()
        alarm.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli() + 500, p)
    }

    companion object {
        fun time(m: Int): LocalTime = LocalTime.of(m / 60 % 24, m % 60)
        /** The night that is on now began then (null: it is day). */
        fun began(now: LocalDateTime, from: Int, to: Int): LocalDateTime? { if (from == to) return null; val today: LocalDate = now.toLocalDate(); return listOf(today, today.minusDays(1)).map { it.atTime(time(from)) }.firstOrNull { b -> val end = b.toLocalDate().atTime(time(to)).let { if (it > b) it else it.plusDays(1) }; now >= b && now < end } }
        /** On a slide: quarters of an hour from midnight to midnight. */
        fun of(v: Float) = (Math.round(v.coerceIn(0f, 1f) * 95) * 15); fun at(m: Int) = m / 15 / 95f
        fun say(c: Context, m: Int): String = time(m).format(DateTimeFormatter.ofPattern(if (DateFormat.is24HourFormat(c)) "HH:mm" else "h:mm a", Locale.getDefault()))
    }
}
