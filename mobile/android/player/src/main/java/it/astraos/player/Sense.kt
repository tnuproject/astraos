package it.astraos.player

import android.content.Context
import android.hardware.GeomagneticField
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.SystemClock
import org.json.JSONObject
import kotlin.math.abs

/** Where the phone points and how it lies. It listens for as long as somebody looks, and two seconds more. */
object Sense : SensorEventListener {
    private var m: SensorManager? = null; @Volatile private var on = false; @Volatile private var asked = 0L; @Volatile private var now = FloatArray(0); @Volatile private var sure = 3
    /** {deg: clockwise from the north, flat: whether it lies, x and y: how far the right side and the upper end hang down, in degrees, sure: 0 to 3}; with {lat, lon} it is
     *  the north of the maps, not that of the magnet. Nothing where a phone has no such sense. */
    fun look(c: Context, w: JSONObject?): JSONObject? {
        val s = m ?: c.getSystemService(SensorManager::class.java).also { m = it }; val k = s.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR); val level = k ?: s.getDefaultSensor(Sensor.TYPE_GAME_ROTATION_VECTOR) ?: return null; asked = SystemClock.elapsedRealtime()
        if (!on) { on = true; s.registerListener(this, level, SensorManager.SENSOR_DELAY_GAME); s.getDefaultSensor(Sensor.TYPE_MAGNETIC_FIELD)?.let { s.registerListener(this, it, SensorManager.SENSOR_DELAY_NORMAL) } }
        val r = now; val o = JSONObject().put("north", k != null).put("sure", sure); if (r.size < 9) return o
        val e = FloatArray(3); val lies = abs(r[8]) > 0.5f; val t = if (lies) r else FloatArray(9).also { SensorManager.remapCoordinateSystem(r, SensorManager.AXIS_X, SensorManager.AXIS_Z, it) }; SensorManager.getOrientation(t, e); var d = Math.toDegrees(e[0].toDouble())
        if (w != null && w.has("lat")) d += GeomagneticField(w.getDouble("lat").toFloat(), w.getDouble("lon").toFloat(), w.optDouble("high", 0.0).toFloat(), System.currentTimeMillis()).declination
        // (the last row says where down is, as the phone sees it)
        fun deg(x: Float) = Math.round(Math.toDegrees(Math.asin(x.toDouble().coerceIn(-1.0, 1.0))) * 10) / 10.0
        return o.put("deg", Math.round(((d % 360) + 360) % 360 * 10) / 10.0).put("flat", lies).put("x", deg(-r[6])).put("y", deg(-r[7])).put("tilt", Math.round(Math.toDegrees(Math.atan2(r[6].toDouble(), r[7].toDouble())) * 10) / 10.0)
    }
    override fun onSensorChanged(e: SensorEvent) {
        if (SystemClock.elapsedRealtime() - asked > 2000) { on = false; m?.unregisterListener(this); now = FloatArray(0); return }
        if (e.sensor.type != Sensor.TYPE_MAGNETIC_FIELD) { val r = FloatArray(9); SensorManager.getRotationMatrixFromVector(r, e.values); now = r }
    }
    override fun onAccuracyChanged(s: Sensor, a: Int) { if (s.type == Sensor.TYPE_MAGNETIC_FIELD) sure = a }
}
