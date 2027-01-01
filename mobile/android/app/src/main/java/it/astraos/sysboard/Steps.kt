package it.astraos.sysboard

import android.Manifest
import android.content.ContentProvider
import android.content.ContentValues
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener2
import android.hardware.SensorManager
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

/** How many steps, hour by hour, for the app Steps. The phone counts them by itself in a small part of its chip that is always
 *  awake; it tells us now and then, and we write down in which hour they were. They stay on this phone, and only that app gets them. */
class Steps(private val sh: Shell) : SensorEventListener2 {
    private val m = sh.getSystemService(SensorManager::class.java); private val one: Sensor? by lazy { m.getDefaultSensor(Sensor.TYPE_STEP_COUNTER) }
    private val file get() = File(sh.filesDir, "steps"); private var o = JSONObject(); private var read = false; private var wrote = 0L; private var on = false
    private val boot get() = Settings.Global.getInt(sh.contentResolver, Settings.Global.BOOT_COUNT, 0)
    val there get() = one != null

    /** What was counted is kept with the passcode: this begins when the phone was opened once. */
    fun begin() { if (on || one == null || !sh.getSystemService(android.os.UserManager::class.java).isUserUnlocked || sh.checkSelfPermission(Manifest.permission.ACTIVITY_RECOGNITION) != PackageManager.PERMISSION_GRANTED) return
        on = m.registerListener(this, one, SensorManager.SENSOR_DELAY_NORMAL, 600_000_000, sh.main); Log.i(Shell.TAG, "steps are counted: $on"); if (on) show() }
    private fun all(): JSONObject { if (!read) { read = true; o = runCatching { JSONObject(file.readText()) }.getOrDefault(JSONObject()) }; return o }
    @Synchronized override fun onSensorChanged(e: SensorEvent) {
        val o = all(); val n = e.values[0].toLong(); val was = if (o.optInt("boot", -1) == boot) o.optLong("last") else 0L; val new = !o.has("boot"); o.put("boot", boot).put("last", n); val more = (n - was).toInt()
        // (what it had counted before we were there belongs to no hour)
        if (!new && more in 1..100_000) { val at = Instant.ofEpochMilli(System.currentTimeMillis() - (SystemClock.elapsedRealtimeNanos() - e.timestamp).coerceAtLeast(0) / 1_000_000).atZone(ZoneId.systemDefault()); val days = o.optJSONObject("days") ?: JSONObject().also { o.put("days", it) }; val k = at.toLocalDate().toString(); val h = days.optJSONArray(k) ?: JSONArray(List(24) { 0 }).also { days.put(k, it) }; h.put(at.hour, h.optInt(at.hour) + more) }
        if (new || System.currentTimeMillis() - wrote > 120_000) keep(); show()
    }
    /** For the widget: how many today, and how many it should be. */
    @Synchronized fun show() { val o = all(); var n = 0; o.optJSONObject("days")?.optJSONArray(LocalDate.now().toString())?.let { for (i in 0 until it.length()) n += it.optInt(i) }; sh.sys.say("steps" to JSONArray(listOf(n, o.optInt("goal", 8000)))) }
    @Synchronized fun goal(n: Int) { all().put("goal", n.coerceIn(100, 100_000)); keep(); show() }
    @Synchronized private fun keep() { wrote = System.currentTimeMillis(); val o = all(); o.optJSONObject("days")?.let { d -> val old = LocalDate.now().minusDays(800).toString(); d.keys().asSequence().filter { it < old }.toList().forEach(d::remove) }; val t = File(file.path + ".new"); runCatching { t.writeText(o.toString()); t.renameTo(file) } }
    override fun onAccuracyChanged(s: Sensor?, n: Int) {}
    private var said: java.util.concurrent.CountDownLatch? = null
    override fun onFlushCompleted(s: Sensor?) { said?.countDown() }
    /** Up to this moment: what the chip still has for itself is asked for first. */
    fun days(): JSONObject { if (on) { val l = java.util.concurrent.CountDownLatch(1); said = l; if (m.flush(this)) l.await(700, java.util.concurrent.TimeUnit.MILLISECONDS) }; synchronized(this) { return JSONObject().put("there", there).put("days", JSONObject((all().optJSONObject("days") ?: JSONObject()).toString())) } }
}

/** Where that app asks. */
class StepsDoor : ContentProvider() {
    override fun onCreate() = true
    override fun call(what: String, with: String?, more: Bundle?): Bundle? {
        val sh = Shell.now ?: return null; val uid = Binder.getCallingUid(); val pass = Binder.clearCallingIdentity()
        try { val a = runCatching { sh.packageManager.getApplicationInfo("it.astraos.steps", 0) }.getOrNull(); if (a == null || a.uid != uid || a.flags and ApplicationInfo.FLAG_SYSTEM == 0) return null; if (what == "goal") { sh.steps.goal(with?.toIntOrNull() ?: 8000); return null }; return Bundle().apply { putString("days", sh.steps.days().toString()) } } finally { Binder.restoreCallingIdentity(pass) }
    }
    override fun query(u: Uri, a: Array<String>?, s: String?, b: Array<String>?, o: String?) = null
    override fun getType(u: Uri): String? = null
    override fun insert(u: Uri, v: ContentValues?): Uri? = null
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
}

/** Where the weather app says which city the widget shows. */
class SkyDoor : ContentProvider() {
    override fun onCreate() = true
    override fun call(what: String, with: String?, more: Bundle?): Bundle? {
        val sh = Shell.now ?: return null; val uid = Binder.getCallingUid(); val pass = Binder.clearCallingIdentity()
        try { val a = runCatching { sh.packageManager.getApplicationInfo("it.astraos.weather", 0) }.getOrNull(); if (a == null || a.uid != uid || a.flags and ApplicationInfo.FLAG_SYSTEM == 0 || (with?.length ?: 0) > 500) return null; sh.sys.sky(runCatching { JSONObject(with.orEmpty()) }.getOrNull()) } finally { Binder.restoreCallingIdentity(pass) }; return null
    }
    override fun query(u: Uri, a: Array<String>?, s: String?, b: Array<String>?, o: String?) = null
    override fun getType(u: Uri): String? = null
    override fun insert(u: Uri, v: ContentValues?): Uri? = null
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
}
