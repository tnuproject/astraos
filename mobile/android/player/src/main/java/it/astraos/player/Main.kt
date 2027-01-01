package it.astraos.player

import it.astraos.feel.Feel
import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.net.Uri
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.Process
import android.util.Log
import android.view.Choreographer
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowInsets
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.window.OnBackInvokedDispatcher
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.json.JSONArray

/** The app runs as long as its process: the activity may go and come back meanwhile. */
object Run : Choreographer.FrameCallback {
    private val thread = HandlerThread("app", Process.THREAD_PRIORITY_DISPLAY); lateinit var board: Handler; private val main = Handler(Looper.getMainLooper())
    /** What the page in front is painted with: "dark", "light", or as the phone is. */
    var ground = ""
    /** Our letters, for what the engine does not draw. */
    val letters get() = runCatching { listOf("$SYSTEM/fonts/Inter.ttf", File(Hands.app.noBackupFilesDir, "lyra/astra/fonts/Inter.ttf").path).firstOrNull { File(it).exists() } }.getOrNull()
    /** It has only its own folder. */
    var small = false
    @Volatile var seen: Main? = null; private var begun = false; private var going = false; private var last = 0L; private var state = 0
    fun begin(c: Context) {
        if (begun) return; begun = true; small = !Environment.isExternalStorageManager(); Hands.app = c.applicationContext; thread.start(); board = Handler(thread.looper); val app = c.applicationContext
        board.post {
            val at = System.nanoTime(); val l = app.resources.configuration.locales[0]; val way = (if (android.text.format.DateFormat.is24HourFormat(app)) "24" else "12") + if (l.country == "US") "us" else ""; val (dir, there) = lay(app); val own = app.filesDir.path; val all = if (Environment.isExternalStorageManager()) Environment.getExternalStorageDirectory().path else (app.getExternalFilesDir(null)?.path ?: own)
            android.system.Os.setenv("ASTRA_APK", app.applicationInfo.sourceDir, true)
            val name = Engine.begin(there, "$dir/app", own, all, if (l.country.isEmpty() || l.language != "zh" && l.language != "pt") l.language else "${l.language}-${l.country}", way, dark(app)); Log.i("Lyra", "$name, begun after ${(System.nanoTime() - at) / 1000000} ms")
            Thread({ while (true) { Engine.listen(); board.post { kick() } } }, "listens").start(); kick()
        }
    }
    fun dark(c: Context) = c.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
    /** The files of the app and of the player, where a program finds them: once for every version. */
    private fun lay(c: Context): Pair<String, String> {
        val dir = File(c.noBackupFilesDir, "lyra"); val mark = File(dir, "of"); val of = "${c.packageManager.getPackageInfo(c.packageName, 0).lastUpdateTime}"
        fun put(p: String) { val l = c.assets.list(p) ?: return; if (l.isEmpty()) { val f = File(dir, p); f.parentFile?.mkdirs(); c.assets.open(p).use { i -> f.outputStream().use { i.copyTo(it) } } } else l.forEach { put("$p/$it") } }
        if (runCatching { mark.readText() }.getOrNull() != of) { dir.deleteRecursively(); if (c.assets.list("")?.contains("astra") == true) put("astra"); put("app"); mark.writeText(of) }; return dir.path to (if (File(dir, "astra/symbols.txt").exists()) "$dir/astra" else SYSTEM)
    }
    /** Letters, symbols and words, where the system has them for all apps. */
    private const val SYSTEM = "/system_ext/etc/astra"
    fun does(f: () -> Unit) { board.post { f(); kick() } }
    private fun kick() { if (going) return; going = true; last = 0; board.removeCallbacks(again); Choreographer.getInstance().postFrameCallback(this) }
    private val again = Runnable { kick() }; private var slept = 0L
    override fun doFrame(t: Long) {
        val dt = if (last == 0L) { if (slept == 0L) 1f / 120 else ((t - slept) / 1e9f).coerceIn(0.001f, 3600f) } else (t - last) / 1e9f; last = t; slept = t; val s = Engine.frame(dt)
        while (true) { val a = JSONArray(Engine.next() ?: break); main.post { val m = seen; for (i in 0 until a.length()) { val p = a.getJSONArray(i); runCatching { if (!Hands.act(p.getString(0), p.getString(1))) m?.act(p.getString(0), p.getString(1)) }.onFailure { Log.w("Lyra", "${p.getString(0)}: $it") } } } }
        if (s and 6 != state and 6) { val f = if (s and 4 != 0) Engine.fault() ?: "" else null; main.post { seen?.now(s and 2 != 0, f) } }; state = s
        if (s and 1 != 0) Choreographer.getInstance().postFrameCallback(this) else { going = false; val w = s shr 3; if (w in 1..3_000_000) board.postDelayed(again, w.toLong()) }
    }
}

open class Main : Activity() {
    private lateinit var pane: Pane; private var writes = false
    private val felt by lazy { Feel(this) }
    override fun onCreate(b: Bundle?) {
        super.onCreate(b); Run.begin(this); Run.seen = this; pane = Pane(this); val g = Ground(this); g.addView(pane); setContentView(g); Web.seen(this, g); window.setDecorFitsSystemWindows(false); window.statusBarColor = 0; window.navigationBarColor = 0; if (android.os.Build.VERSION.SDK_INT >= 29) window.isNavigationBarContrastEnforced = false; bars()
        if (android.os.Build.VERSION.SDK_INT >= 33) onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT) { back() }
        ask(); take(intent)
    }
    /** Our drawing in front of a page, not behind it. */
    fun over(on: Boolean) { if (above != on) { above = on; pane.setZOrderOnTop(on); pane.visibility = android.view.View.GONE; pane.visibility = android.view.View.VISIBLE } }
    private var above = false
    override fun onNewIntent(i: Intent) { super.onNewIntent(i); setIntent(i); take(i) }
    /** Files, or a word (an alarm that rings), that the app was opened with. */
    private fun take(i: Intent?) { if (i == null) return; i.action?.let { if (it.startsWith("due:")) Due.hush(this, it.substringAfter(':')) }; if (i.action?.startsWith("due:") == true || i.action == "talk" || i.action == "bed") { setShowWhenLocked(true); setTurnScreenOn(true) }; if (i.action?.endsWith("_SECURE") == true) { guest = true; setShowWhenLocked(true) }; val l = Door.taken(this, i); if (l.isNotEmpty()) Run.does { Engine.tell("files", l.joinToString("\n")) } }
    /** What the app may use has been said when it was made; the person is asked once, when it is opened first. A browser
     *  (`"asks": "late"` in its app.json) does not know yet what it needs: that is asked when a page wants it (Web.kt). */
    private val late by lazy { runCatching { org.json.JSONObject(assets.open("app/app.json").use { it.readBytes().decodeToString() }).optString("asks") == "late" }.getOrDefault(false) }
    private fun ask() { val l = packageManager.getPackageInfo(packageName, PackageManager.GET_PERMISSIONS).requestedPermissions?.filter { it in ASKED && !(late && it in LATE) && checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED } ?: return; val p = getPreferences(0); if (l.isNotEmpty() && !p.getBoolean("asked", false)) { p.edit().putBoolean("asked", true).apply(); requestPermissions(l.toTypedArray(), 1) } else room() }
    override fun onRequestPermissionsResult(n: Int, p: Array<out String>, r: IntArray) { super.onRequestPermissionsResult(n, p, r); if (n == Web.MAY) Web.may() else room() }
    @Deprecated("the new way needs a library") override fun onActivityResult(n: Int, r: Int, d: Intent?) { super.onActivityResult(n, r, d); if (n == Web.PICK) Web.picked(r, d) }
    /** All files are a question of their own in Android, on a page of the settings: asked once too. What was begun without them begins again with them. */
    private fun room() { if (Run.small && packageManager.getPackageInfo(packageName, PackageManager.GET_PERMISSIONS).requestedPermissions?.contains(Manifest.permission.MANAGE_EXTERNAL_STORAGE) == true) { val p = getPreferences(0); if (!p.getBoolean("room", false)) { p.edit().putBoolean("room", true).apply(); runCatching { startActivity(Intent(android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:$packageName"))) } } } }
    override fun onResume() { super.onResume(); if (Run.small && Environment.isExternalStorageManager()) { startActivity(Intent.makeRestartActivityTask(componentName)); Process.killProcess(Process.myPid()) } }
    private fun bars() { val on = android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS; window.insetsController?.setSystemBarsAppearance(if (Run.ground == "dark" || Run.ground != "light" && Run.dark(this)) 0 else on, on) }
    private fun back() = if (Web.back()) true else Run.board.post { if (!Engine.back()) runOnUiThread { moveTaskToBack(true) } else Run.does {} }
    @Deprecated("before Android 13") override fun onBackPressed() { back() }
    override fun onConfigurationChanged(c: Configuration) { super.onConfigurationChanged(c); val d = Run.dark(this); bars(); Run.does { Engine.tell("dark", if (d) "yes" else "no") } }
    override fun onStart() { super.onStart(); Run.seen = this; Screen.lay(); Place.again(this); Eye.aside(false); Run.does { Engine.tell("aside", "no") } }
    /** (a call that has ended while the phone was locked leaves nothing of the app over the lock) */
    fun over() { setShowWhenLocked(false); setTurnScreenOn(false); if (getSystemService(android.app.KeyguardManager::class.java).isKeyguardLocked) moveTaskToBack(true) }
    /** The camera, opened from the lock: it does not stay over it once it was left. */
    private var guest = false
    override fun onStop() { super.onStop(); if (guest) { guest = false; over(); Run.does { Engine.tell("files", "photo") } }; Place.rest(this); Eye.aside(true); Run.does { Engine.tell("aside", "yes") } }
    override fun onWindowFocusChanged(has: Boolean) { super.onWindowFocusChanged(has); if (!has) return; val s = getSystemService(ClipboardManager::class.java).primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text?.toString() ?: ""; Run.does { Engine.tell("clip", s) }; if (writes) keys(true) }
    override fun onDestroy() { super.onDestroy(); Web.left(this); if (Run.seen == this) Run.seen = null }

    private fun keys(on: Boolean) { val k = getSystemService(InputMethodManager::class.java); pane.writes = on; if (on) { pane.requestFocus(); k.restartInput(pane); pane.post { k.showSoftInput(pane, 0) } } else k.hideSoftInputFromWindow(pane.windowToken, 0) }
    /** Whether words are written now; and that the app has come to its end, with what was wrong. */
    fun now(words: Boolean, end: String?) {
        if (words != writes) { writes = words; keys(words) }
        if (end != null) { val go = { finishAndRemoveTask(); Process.killProcess(Process.myPid()) }; if (end.isEmpty()) go() else Sorry.say(this, "${applicationInfo.loadLabel(packageManager)}", end, Run.letters) { go() } }
    }
    private val LATE = setOf(Manifest.permission.CAMERA, Manifest.permission.RECORD_AUDIO, Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION)
    private val ASKED = setOf(Manifest.permission.CAMERA, Manifest.permission.RECORD_AUDIO, Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS, Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR, Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.READ_CALL_LOG, Manifest.permission.CALL_PHONE, Manifest.permission.READ_PHONE_STATE, Manifest.permission.POST_NOTIFICATIONS)
    /** What the app wants of Android. */
    fun act(what: String, with: String) { when (what) {
        "open" -> Hands.open(with)
        "ground" -> { Run.ground = with; bars() }
        "edge" -> pane.mine(with == "yes")
        "buzz" -> felt.now(with)
        "pen" -> pane.pen(org.json.JSONObject(with))
        "copy" -> getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("", with))
        "note" -> { val a = JSONArray(with); val m = getSystemService(NotificationManager::class.java); m.createNotificationChannel(NotificationChannel("app", applicationInfo.loadLabel(packageManager), NotificationManager.IMPORTANCE_DEFAULT)); m.notify(a.getInt(0), Notification.Builder(this, "app").setSmallIcon(android.R.drawable.ic_popup_reminder).setContentTitle(a.getString(1)).setContentText(a.getString(2)).setStyle(Notification.BigTextStyle().bigText(a.getString(2))).setAutoCancel(true).setContentIntent(PendingIntent.getActivity(this, 0, Intent(this, Main::class.java), PendingIntent.FLAG_IMMUTABLE)).build()) }
    } }
}

@SuppressLint("ViewConstructor")
class Pane(private val m: Main) : SurfaceView(m), SurfaceHolder.Callback {
    private var edge = IntArray(4); private var keys = false
    init {
        holder.setFormat(android.graphics.PixelFormat.RGBA_8888); holder.addCallback(this); isFocusable = true; isFocusableInTouchMode = true; defaultFocusHighlightEnabled = false
        setOnApplyWindowInsetsListener { _, i -> val s = i.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime()); edge = intArrayOf(s.left, s.top, s.right, s.bottom); Web.edges(edge); size()
            // (the keyboard was sent away by its own arrow, or by the gesture back: nobody writes then, until a field is touched again)
            val there = i.isVisible(WindowInsets.Type.ime()); if (keys && !there && writes) Run.does { Engine.tell("hushed", "") }; keys = there; i }
    }
    /** A page of the app goes back with the finger: then the left edge of the screen is the app's (who heeds it: Sides.kt in SysBoard; elsewhere Android's own gesture stays). */
    private var mine = false; private val ours by lazy { runCatching { context.packageManager.getPackageInfo("it.astraos.sysboard", 0) }.isSuccess }
    fun mine(on: Boolean) { mine = on && ours; strip() }
    private fun strip() { systemGestureExclusionRects = if (mine) listOf(android.graphics.Rect(0, 0, (24 * resources.displayMetrics.density).toInt(), height)) else emptyList() }
    private fun size() { val (w, h) = width to height; if (w == 0) return; strip(); val e = edge; val k = resources.displayMetrics.density; Run.does { Engine.size(w, h, k, e[0], e[1], e[2], e[3]) } }
    override fun surfaceCreated(h: SurfaceHolder) { Run.does { Engine.surface(h.surface) } }
    override fun surfaceChanged(h: SurfaceHolder, f: Int, w: Int, x: Int) { size(); Run.does { Engine.surface(h.surface) } }
    override fun surfaceDestroyed(h: SurfaceHolder) { val l = CountDownLatch(1); Run.board.post { Engine.surface(null); l.countDown() }; l.await(400, TimeUnit.MILLISECONDS) }
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_DOWN) requestUnbufferedDispatch(e); val k = when (e.actionMasked) { MotionEvent.ACTION_DOWN -> 0; MotionEvent.ACTION_MOVE -> 1; MotionEvent.ACTION_UP -> 2; MotionEvent.ACTION_CANCEL -> 3; else -> return true }
        val (x, y) = e.x to e.y; Run.does { Engine.touch(k, x, y) }; return true
    }
    /** Whether words are written now. Without that this is no place to write in: else the keyboard comes by itself as soon as a key is pressed. */
    var writes = false
    override fun onCheckIsTextEditor() = writes
    private var pen = org.json.JSONObject()
    /** The field that is written in has changed: another one, or its words (`Pen` in crates/ui). */
    fun pen(o: org.json.JSONObject) { val m = context.getSystemService(android.view.inputmethod.InputMethodManager::class.java); val was = pen; pen = o; if (listOf("kind", "lines", "go").any { was.opt(it) != o.opt(it) }) m.restartInput(this) else { val n = o.optString("before").length; m.updateSelection(this, if (o.optBoolean("chosen")) 0 else n, n, -1, -1) } }
    /** (The same as Pen.kt of SysBoard.) */
    private fun info(i: EditorInfo, o: org.json.JSONObject) {
        val kind = o.optString("kind"); val lines = o.optBoolean("lines"); val go = o.optBoolean("go"); val t = android.text.InputType.TYPE_CLASS_TEXT; i.inputType = t or when (kind) { "secret" -> android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD; "mail" -> android.text.InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS; "code" -> android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE; else -> if (lines) android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE or android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES else if (!go) android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES else 0 }
        i.imeOptions = (if (lines || kind == "code") EditorInfo.IME_ACTION_NONE else if (go) EditorInfo.IME_ACTION_GO else EditorInfo.IME_ACTION_DONE) or EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_FLAG_NO_EXTRACT_UI; val n = o.optString("before").length; i.initialSelStart = n; i.initialSelEnd = n
    }
    override fun onCreateInputConnection(i: EditorInfo): InputConnection? {
        if (!writes) return null; info(i, pen)
        return object : BaseInputConnection(this, false) {
            fun key(n: String, s: String) = Run.does { Engine.key(n, s) }
            override fun commitText(t: CharSequence, at: Int): Boolean { key("", t.toString()); return true }
            override fun deleteSurroundingText(a: Int, b: Int): Boolean { repeat(a.coerceIn(0, 200)) { key("backspace", "") }; return true }
            override fun getTextBeforeCursor(n: Int, f: Int): CharSequence = pen.optString("before").takeLast(n)
            override fun performEditorAction(a: Int): Boolean { key("enter", ""); return true }
            override fun sendKeyEvent(e: KeyEvent): Boolean { if (e.action == KeyEvent.ACTION_DOWN) this@Pane.onKeyDown(e.keyCode, e); return true }
        }
    }
    override fun onKeyDown(c: Int, e: KeyEvent): Boolean {
        val n = when (c) { KeyEvent.KEYCODE_DEL -> "backspace"; KeyEvent.KEYCODE_FORWARD_DEL -> "delete"; KeyEvent.KEYCODE_ENTER -> "enter"; KeyEvent.KEYCODE_TAB -> "tab"; KeyEvent.KEYCODE_ESCAPE -> "escape"; KeyEvent.KEYCODE_DPAD_LEFT -> "left"; KeyEvent.KEYCODE_DPAD_RIGHT -> "right"; KeyEvent.KEYCODE_DPAD_UP -> "up"; KeyEvent.KEYCODE_DPAD_DOWN -> "down"; else -> "" }
        val s = if (n.isEmpty() && e.unicodeChar > 31) String(Character.toChars(e.unicodeChar)) else ""; if (n.isEmpty() && s.isEmpty()) return super.onKeyDown(c, e); Run.does { Engine.key(n, s) }; return true
    }
}
