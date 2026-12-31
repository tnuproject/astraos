package it.astraos.sysboard

import android.graphics.Region
import android.hardware.input.InputManager
import android.os.HandlerThread
import android.os.Process
import android.util.Log
import android.view.ISystemGestureExclusionListener
import android.view.InputEvent
import android.view.InputEventReceiver
import android.view.InputMonitor
import android.view.MotionEvent
import kotlin.math.abs

/**
 * Back, from the left and from the right edge, while an app is in front: there the large window takes no touch, and Android's own bar,
 * which would do it, is not there. Every touch is seen here beside the one whom it is meant for; only when a finger really comes in from
 * the edge is it taken away from the app, and SysBoard draws the arrow. (On a thread of its own: Android waits for whoever listens.)
 */
class Sides(private val sh: Shell) {
    private val own = HandlerThread("sides", Process.THREAD_PRIORITY_DISPLAY); private var ear: InputEventReceiver? = null; private var all: InputMonitor? = null
    private var from: FloatArray? = null; private var left = false; private var has = false
    fun begin() { runCatching {
        val m = Hidden.call(sh.getSystemService(InputManager::class.java), "monitorGestureInput", "SysBoard sides", 0) as InputMonitor; all = m; own.start()
        ear = object : InputEventReceiver(m.inputChannel, own.looper) { override fun onInputEvent(e: InputEvent) { try { if (e is MotionEvent) see(e) } catch (x: Throwable) { Log.w(Shell.TAG, "sides: $x") } finally { finishInputEvent(e, true) } } }
        Hidden.call(Hidden.service("window", "android.view.IWindowManager"), "registerSystemGestureExclusionListener", hears, 0)
        Log.i(Shell.TAG, "back comes from the sides")
    }.onFailure { Log.w(Shell.TAG, "no way back from the sides: $it") } }
    /** What the app in front keeps of the edges for itself (an app of ours whose page goes back with the finger; others get no more than Android gives them). */
    @Volatile private var kept: Region? = null
    private val hears = object : ISystemGestureExclusionListener.Stub() { override fun onSystemGestureExclusionChanged(display: Int, r: Region?, asked: Region?) { kept = r?.takeIf { !it.isEmpty }?.let { Region(it) } } }
    private fun its(x: Float, y: Float): Boolean { val r = kept ?: return false; if (!r.contains(x.toInt(), y.toInt())) return false; val b = r.bounds; val k = sh.scale; return b.height() <= 200 * k || b.left <= 1 && b.right <= 32 * k }
    private fun see(e: MotionEvent) {
        val k = sh.scale; val x = e.rawX; val y = e.rawY; val f = from
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> { has = false; val (w, h) = if (sh.turned) sh.h to sh.w else sh.w to sh.h; left = x < w / 2f; from = if (sh.under && (x < WIDE * k || x > w - WIDE * k) && y > 40 * k && y < h - 26 * k && !its(x, y)) floatArrayOf(x, y) else null }
            MotionEvent.ACTION_POINTER_DOWN -> if (!has) from = null
            MotionEvent.ACTION_MOVE -> if (f != null) {
                val d = if (left) x - f[0] else f[0] - x; val v = abs(y - f[1])
                if (has) { if (!sh.turned) sh.touch(1, x, y) } else if (v > 14 * k && v > d || e.eventTime - e.downTime > 500) from = null
                else if (d > 9 * k && d > v) { has = true; all?.pilferPointers(); if (!sh.turned) { sh.touch(0, f[0], f[1]); sh.touch(1, x, y) } }
            }
            // (over an app that lies on its side nothing is drawn, for our pages stand upright: it only goes back)
            MotionEvent.ACTION_UP -> { if (f != null && has) { if (!sh.turned) sh.touch(2, x, y) else if ((if (left) x - f[0] else f[0] - x) > 46 * k) sh.main.post { sh.sys.act("back", "") } }; from = null; has = false }
            MotionEvent.ACTION_CANCEL -> { if (f != null && has && !sh.turned) sh.touch(3, x, y); from = null; has = false }
        }
    }
    companion object { /** How wide the edge is, in points: as in SysBoard itself. */ const val WIDE = 22f }
}
