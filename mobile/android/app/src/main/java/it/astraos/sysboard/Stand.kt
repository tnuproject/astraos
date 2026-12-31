package it.astraos.sysboard

import android.app.KeyguardManager
import android.content.Intent
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.BatteryManager
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log

/** A phone that is charged and lies on its side becomes a clock for the bedside: a page of the app Clock (apps/clock/src/bed.lyra),
 *  over the lock. How the phone lies is only looked at for half a minute after the charger came or the screen was lit. */
internal class Stand(private val sh: Shell) : SensorEventListener {
    private val eyes by lazy { sh.getSystemService(SensorManager::class.java) }
    private var on = false; private var since = 0L; private var till = 0L
    fun wanted() = sh.store().getBoolean("stand", true)
    fun want(v: Boolean) { sh.store().edit().putBoolean("stand", v).apply() }
    private fun fits() = sh.getSystemService(KeyguardManager::class.java).isKeyguardLocked && sh.getSystemService(PowerManager::class.java).isInteractive && sh.getSystemService(BatteryManager::class.java).isCharging

    fun look() { if (on || !wanted() || !fits()) return; val s = eyes.getDefaultSensor(Sensor.TYPE_ACCELEROMETER) ?: return; on = true; since = 0; till = SystemClock.elapsedRealtime() + 30_000; eyes.registerListener(this, s, 200_000, sh.main) }
    private fun stop() { on = false; eyes.unregisterListener(this) }
    override fun onAccuracyChanged(s: Sensor?, n: Int) {}
    override fun onSensorChanged(e: SensorEvent) {
        val now = SystemClock.elapsedRealtime(); if (now > till || !fits() || sh.apps.covered()) return stop()
        // (on its side and nearly upright: not flat on the table, and not in a hand that moves)
        val side = Math.abs(e.values[0]) > 7 && Math.abs(e.values[1]) < 4 && Math.abs(e.values[2]) < 7.5; if (!side) { since = 0; return }; if (since == 0L) since = now; if (now - since < 1500) return
        stop(); runCatching { sh.startActivity(Intent("bed").setClassName("it.astraos.clock", "it.astraos.player.Main").putExtra("files", "[\"bed\"]").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); sh.apps.over() }.onFailure { Log.w(Shell.TAG, "stand: $it") }
    }
}
