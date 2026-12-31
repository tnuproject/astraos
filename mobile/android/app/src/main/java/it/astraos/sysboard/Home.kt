package it.astraos.sysboard

import android.app.Activity
import android.content.Intent
import android.os.Bundle

/** The home screen as Android knows it: empty and black. The window of the shell lies over it. */
class Home : Activity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); window.setDecorFitsSystemWindows(false) }
    override fun onResume() { super.onResume(); Shell.now?.atHome(true) }
    override fun onPause() { super.onPause(); Shell.now?.atHome(false) }
    /** (What SysBoard itself brings to the front is no press of the home button: its own windows would close at once.) */
    override fun onNewIntent(i: Intent) { super.onNewIntent(i); if (!i.getBooleanExtra(OURS, false)) Shell.now?.tell("home", "null") }
    @Deprecated("nothing to go back to") override fun onBackPressed() {}
    companion object { const val OURS = "ours" }
}

/** Power and the lower volume button together: let go within three seconds that is a picture of the screen (Shot.kt), after them it is
 *  the menu for switching off. Android says when both are down and when one is let go; the long press of power alone does not count then. */
object Chord {
    private val lock = Object(); private var since = 0L; private var menu = false; private fun now() = android.os.SystemClock.elapsedRealtime()
    fun begin(sh: Shell) { val s = Hidden.service("input", "android.hardware.input.IInputManager")
        Hidden.call(s, "registerKeyGestureEventListener", object : android.hardware.input.IKeyGestureEventListener.Stub() { override fun onKeyGestureEvent(e: android.hardware.input.AidlKeyGestureEvent) {
            if (e.gestureType != 11) return
            if (e.action == 1) { val at = now(); synchronized(lock) { since = at; menu = false }; sh.main.postDelayed({ if (synchronized(lock) { (since == at).also { if (it) menu = true } }) sh.tell("hold", "\"power\"") }, 2900) } else synchronized(lock) { since = 0; lock.notifyAll() }
        } }) }
    /** Waits until they are let go: is it a picture that is wanted? */
    fun shoots(): Boolean = synchronized(lock) { val end = now() + 8000; while (since != 0L && now() < end) lock.wait(200); (!menu).also { menu = false } }
}

/** Power was held for three seconds: Miria. */
class Held : Activity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); Shell.now?.held(); finish() }
}
