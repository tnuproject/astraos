package it.astraos.sysboard

import android.app.AlarmManager
import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import android.service.dreams.DreamService
import android.util.Log
import android.view.Display

/** The screen of a phone that rests: the time, and from whom something has come, on black and very dark. Android begins this when the
 *  screen goes off, if the person wants it (Settings, Display); what is seen is drawn by the board (`Phone::dozes`), and here is said
 *  how much of the screen is awake for it: enough to show a picture, and for a moment enough to change it. */
class Doze : DreamService(), SensorEventListener {
    companion object {
        @Volatile var now: Doze? = null
        /** Whether this phone can do it, and whether it is wanted. */
        fun can(c: Context) = c.resources.let { r -> val n = r.getIdentifier("config_dozeAlwaysOnDisplayAvailable", "bool", "android"); n != 0 && r.getBoolean(n) }
        fun wanted(c: Context) = can(c) && Settings.Secure.getInt(c.contentResolver, "doze_always_on", 0) == 1
        fun want(c: Context, on: Boolean) { Settings.Secure.putInt(c.contentResolver, "doze_always_on", if (on) 1 else 0); Shell.now?.tell("ambient", "$on") }
    }
    private val sh get() = Shell.now!!; private val alarm by lazy { getSystemService(AlarmManager::class.java) }; private val power by lazy { getSystemService(PowerManager::class.java) }; private val lock by lazy { power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "SysBoard:doze").apply { setReferenceCounted(false) } }
    private var state = 0; private var dark = false; private val eyes by lazy { getSystemService(SensorManager::class.java) }

    override fun onAttachedToWindow() { super.onAttachedToWindow(); isInteractive = false; isFullscreen = true }
    override fun onCreate() { super.onCreate(); Hidden.call(this, "setWindowless", true) }
    override fun onDreamingStarted() {
        super.onDreamingStarted(); if (Hidden.call(this, "canDoze") != true) { finish(); return }; now = this
        // (as bright as the room asked for just now, but never more than a night lamp)
        val was = Settings.System.getInt(contentResolver, Settings.System.SCREEN_BRIGHTNESS, 80); Hidden.call(this, "setDozeScreenBrightness", (was * 0.3f).toInt().coerceIn(4, 64) / 255f)
        dark = !wanted(this) || power.isPowerSaveMode; show(if (dark) Display.STATE_OFF else Display.STATE_DOZE); Hidden.call(this, "startDozing"); Log.i(Shell.TAG, "the screen rests, ${if (dark) "dark" else "with the time"}")
        if (!dark) { eyes.getDefaultSensor(Sensor.TYPE_PROXIMITY, true)?.let { eyes.registerListener(this, it, 500_000) }; stir(); next() }
    }
    override fun onDreamingStopped() { over(); super.onDreamingStopped() }
    override fun onDestroy() { over(); super.onDestroy() }
    private fun over() { if (now === this) now = null; alarm.cancel(tick); eyes.unregisterListener(this); sh.main.removeCallbacks(rest); if (lock.isHeld) lock.release() }
    private fun show(s: Int) { if (state != s) { state = s; Hidden.call(this, "setDozeScreenState", s) } }

    /** Something is to be seen anew: the screen takes pictures for a moment, then it keeps the last one by itself. */
    fun stir() { if (dark || now !== this) return; lock.acquire(4000); sh.main.removeCallbacks(rest); if (!shut) show(Display.STATE_DOZE); sh.main.postDelayed(rest, 1200) }
    private val rest = Runnable { if (now === this && !dark && !shut) show(Display.STATE_DOZE_SUSPEND); if (lock.isHeld) lock.release() }
    private val tick = AlarmManager.OnAlarmListener { if (now === this) { lock.acquire(4000); sh.sys.time(); stir(); next() } }
    private fun next() { val left = 60_000 - System.currentTimeMillis() % 60_000; alarm.setExact(AlarmManager.ELAPSED_REALTIME_WAKEUP, SystemClock.elapsedRealtime() + left + 40, "SysBoard:doze", tick, sh.main) }

    /** In a pocket, or face down on the table, nobody looks. */
    private var shut = false
    override fun onSensorChanged(e: SensorEvent) { val near = e.values[0] < minOf(e.sensor.maximumRange, 5f); if (near == shut || now !== this) return; shut = near; if (near) show(Display.STATE_OFF) else stir() }
    override fun onAccuracyChanged(s: Sensor?, n: Int) {}
}
