package it.astraos.sysboard

import android.app.Activity
import android.content.Intent
import android.os.Bundle

/** The home screen as Android knows it: empty and black. The window of the shell lies over it. */
class Home : Activity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); window.setDecorFitsSystemWindows(false) }
    override fun onResume() { super.onResume(); Shell.now?.atHome(true) }
    override fun onPause() { super.onPause(); Shell.now?.atHome(false) }
    override fun onNewIntent(i: Intent) { super.onNewIntent(i); Shell.now?.tell("home", "null") }
    @Deprecated("nothing to go back to") override fun onBackPressed() {}
}

/** Power was held for three seconds: Miria, or with the lower volume button the menu for switching off. */
class Held : Activity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); Shell.now?.held(); finish() }
}
