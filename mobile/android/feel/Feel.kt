package it.astraos.feel

import android.content.Context
import android.os.Build
import android.os.SystemClock
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.VibrationEffect.Composition
import android.os.Vibrator

/**
 * What is felt under the finger, for SysBoard and for every app of ours: the names are those of `ui::feel` (crates/ui/src/feel.rs). A good
 * motor is asked for its own strokes, which are short and clear; one that only knows how strong it turns gets short pushes; for all
 * others Android has something ready. Whoever switched off in the settings that touches are felt, feels nothing.
 */
class Feel(app: Context) {
    private val motor: Vibrator? = app.getSystemService(Vibrator::class.java)?.takeIf { it.hasVibrator() }
    private val fine = motor?.areAllPrimitivesSupported(Composition.PRIMITIVE_CLICK, Composition.PRIMITIVE_TICK) == true
    private val low = if (Build.VERSION.SDK_INT >= 31 && motor?.areAllPrimitivesSupported(Composition.PRIMITIVE_LOW_TICK) == true) Composition.PRIMITIVE_LOW_TICK else Composition.PRIMITIVE_TICK
    private val made = HashMap<String, VibrationEffect>()
    private var last = 0L
    private var strong = 0

    /** Two at once are a rattle: what comes right after something at least as strong is left out. */
    @Synchronized fun now(kind: String) {
        val m = motor ?: return; val t = SystemClock.uptimeMillis(); val s = force(kind); val rest = if (s > strong) 12 else 28; if (t - last < rest) return
        last = t; strong = s; val e = made.getOrPut(kind) { make(kind) }
        runCatching { if (Build.VERSION.SDK_INT >= 33) m.vibrate(e, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH)) else @Suppress("DEPRECATION") m.vibrate(e, TOUCH) }
    }
    private fun force(k: String) = when (k) { "success", "warning", "error" -> 5; "heavy" -> 4; "rigid" -> 3; "medium", "strong" -> 2; "light" -> 1; else -> 0 }
    private fun make(k: String): VibrationEffect = when {
        fine -> VibrationEffect.startComposition().also { c ->
            val click = Composition.PRIMITIVE_CLICK; val tick = Composition.PRIMITIVE_TICK
            when (k) {
                "soft" -> c.addPrimitive(low, 0.45f)
                "light" -> c.addPrimitive(tick, 0.85f)
                "medium", "strong" -> c.addPrimitive(click, 0.55f)
                "rigid" -> c.addPrimitive(click, 0.85f)
                "heavy" -> c.addPrimitive(click, 1f).addPrimitive(low, 0.6f, 18)
                "success" -> c.addPrimitive(tick, 0.8f).addPrimitive(click, 0.9f, 84)
                "warning" -> c.addPrimitive(click, 0.8f).addPrimitive(tick, 0.8f, 110)
                "error" -> c.addPrimitive(click, 0.9f).addPrimitive(click, 0.6f, 62).addPrimitive(click, 1f, 62)
                "key", "delete", "space", "return" -> c.addPrimitive(tick, 0.6f)
                else -> c.addPrimitive(low, 0.7f)
            }
        }.compose()
        motor?.hasAmplitudeControl() == true -> {
            fun one(ms: Long, a: Int) = VibrationEffect.createOneShot(ms, a)
            fun more(vararg x: Int) = VibrationEffect.createWaveform(LongArray(x.size / 2) { x[it * 2].toLong() }, IntArray(x.size / 2) { x[it * 2 + 1] }, -1)
            when (k) {
                "soft" -> one(12, 45); "light" -> one(12, 110); "medium", "strong" -> one(16, 165); "rigid" -> one(13, 220); "heavy" -> one(24, 255)
                "success" -> more(13, 120, 74, 0, 18, 220); "warning" -> more(16, 190, 96, 0, 12, 110); "error" -> more(14, 220, 52, 0, 12, 140, 52, 0, 18, 240)
                else -> one(9, 70)
            }
        }
        else -> VibrationEffect.createPredefined(when (k) { "error", "success", "warning" -> VibrationEffect.EFFECT_DOUBLE_CLICK; "heavy", "rigid" -> VibrationEffect.EFFECT_HEAVY_CLICK; "medium", "strong" -> VibrationEffect.EFFECT_CLICK; else -> VibrationEffect.EFFECT_TICK })
    }
    private companion object { val TOUCH: android.media.AudioAttributes = android.media.AudioAttributes.Builder().setUsage(android.media.AudioAttributes.USAGE_ASSISTANCE_SONIFICATION).setContentType(android.media.AudioAttributes.CONTENT_TYPE_SONIFICATION).build() }
}
