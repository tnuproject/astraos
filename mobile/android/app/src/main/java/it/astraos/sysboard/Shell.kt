package it.astraos.sysboard

import android.app.Application
import android.content.Context
import android.graphics.Bitmap
import android.graphics.PixelFormat
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.Process
import android.util.Log
import android.view.Choreographer
import android.view.Gravity
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceControl
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowManager
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.math.roundToInt

/**
 * SysBoard inside Android: one large window over everything, in which the home screen, the panels and the lock are drawn, and two
 * strips (the status bar, the line at the lower edge) that stay while an app is in front and the large window has stepped aside.
 */
class Shell : Application(), Choreographer.FrameCallback {
    companion object {
        var now: Shell? = null
        /** Above the bars and the lock of Android, below its messages about faults. */
        /** What is kept free at the lower edge for the line. */
        const val FOOT = 26f
        const val OVER = 2024
        const val TAG = "SysBoard"
    }
    private val thread = HandlerThread("board", Process.THREAD_PRIORITY_DISPLAY)
    lateinit var board: Handler
    val main = Handler(Looper.getMainLooper())
    private lateinit var wm: WindowManager
    private lateinit var big: Pane
    private lateinit var top: Pane
    private lateinit var low: Pane
    var w = 0; var h = 0; var scale = 3f
    private var running = false; private var last = 0L; private var state = 0
    lateinit var sys: Sys
    lateinit var apps: Apps
    lateinit var update: Update
    lateinit var packs: Packs
    lateinit var first: First; lateinit var vault: Vault
    lateinit var mine: Mine; lateinit var enter: Enter; lateinit var google: Google
    lateinit var mind: Mind
    lateinit var shop: Shop
    lateinit var deep: Deep
    lateinit var watch: Watch; lateinit var steps: Steps; internal lateinit var stand: Stand; lateinit var night: Night
    /** The system itself is a build for trying out. */
    val testing get() = applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE != 0 || Hidden.static("android.os.SystemProperties", "get", "ro.debuggable") == "1"

    override fun onCreate() {
        super.onCreate(); if (getProcessName() != packageName) return; now = this
        wm = getSystemService(WindowManager::class.java); val b = wm.maximumWindowMetrics.bounds; w = b.width(); h = b.height()
        // as wide as 384 points, whatever the screen: so everything has the measures it was designed in
        scale = (minOf(w, h) / 384f * 16).roundToInt() / 16f
        thread.start(); board = Handler(thread.looper); sys = Sys(this); apps = Apps(this); update = Update(this); packs = Packs(this); first = First(this); vault = Vault(this); mine = Mine(this); enter = Enter(this); google = Google(this); mind = Mind(this); shop = Shop(this); deep = Deep(this); watch = Watch(this); steps = Steps(this); stand = Stand(this); night = Night(this)
        board.post { val at = System.nanoTime(); val name = Engine.begin(unpack(), language(), w, h, scale, store().getString("layout", "") ?: ""); Log.i(TAG, "$name, ready after ${(System.nanoTime() - at) / 1000000} ms"); wall(); apps.begin(); sys.begin(); first.begin(); mine.begin(); mind.begin(); shop.begin(); update.begin(); deep.begin(); watch.begin(); steps.begin(); Engine.keys("start", JSONObject().put("conf", Keys.conf(this)).toString()); learned(); kick() }; main.post { deep.hold(); Chord.begin(this) }
        big = Pane(this, 0); top = Pane(this, 1); low = Pane(this, 2); windows(); sides.begin()
    }
    fun store() = createDeviceProtectedStorageContext().getSharedPreferences("board", Context.MODE_PRIVATE)!!
    fun language(): String { val l = resources.configuration.locales[0]; return if (l.language == "es" && l.country != "ES") "es-419" else l.language }
    /** The letters and pictures, laid out as files once for each version. */
    private fun unpack(): String {
        val dir = File(createDeviceProtectedStorageContext().filesDir, "astra"); val mark = File(dir, "of"); val of = "${BuildConfig.VERSION_NAME} ${packageManager.getPackageInfo(packageName, 0).lastUpdateTime}"
        if (runCatching { mark.readText() }.getOrNull() != of) { fun put(p: String) { val l = assets.list(p) ?: return; if (l.isEmpty()) { val f = File(dir.parentFile, p); f.parentFile?.mkdirs(); assets.open(p).use { i -> f.outputStream().use { i.copyTo(it) } } } else l.forEach { put("$p/$it") } }; put("astra"); mark.writeText(of) }
        return dir.path
    }

    private fun params(wide: Int, high: Int, at: Int, name: String) = WindowManager.LayoutParams(wide, high, OVER, WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED or WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED, PixelFormat.TRANSLUCENT).apply {
        gravity = at; title = "SysBoard $name"; layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS; fitInsetsTypes = 0; windowAnimations = 0; preferredRefreshRate = 120f
    }
    private lateinit var foot: android.view.View; private lateinit var footAt: WindowManager.LayoutParams; private val owner = android.os.Binder()
    private fun clear(high: Float) { val c = Class.forName("android.view.InsetsFrameProvider"); val k = c.declaredConstructors.first { it.parameterCount == 3 }.apply { isAccessible = true }; val one = k.newInstance(owner, 0, android.view.WindowInsets.Type.navigationBars()); Hidden.call(one, "setInsetsSize", android.graphics.Insets.of(0, 0, 0, (high * scale).roundToInt()))
        val v = java.lang.reflect.Array.newInstance(c, 1); java.lang.reflect.Array.set(v, 0, one); WindowManager.LayoutParams::class.java.getField("providedInsets").set(footAt, v) }
    private lateinit var bigAt: WindowManager.LayoutParams; private lateinit var topAt: WindowManager.LayoutParams; private lateinit var lowAt: WindowManager.LayoutParams
    private fun windows() {
        // (added in this order, so that the strips lie above the large one and get the first touch)
        bigAt = params(w, h, Gravity.TOP or Gravity.START, "board"); wm.addView(big, bigAt)
        topAt = params(w, (40 * scale).roundToInt(), Gravity.TOP or Gravity.START, "bar"); wm.addView(top, topAt); wm.addCrossWindowBlurEnabledListener { Log.i(TAG, "glass over apps: $it"); tell("flat", "${!it || blurs == null}") }; lowAt = params(w, (26 * scale).roundToInt(), Gravity.BOTTOM or Gravity.START, "line"); wm.addView(low, lowAt)
        // what stands at the lower edge of an app keeps clear of the line: said by a window of its own, for an app that wants the whole screen
        // sends it away, and the line has to stay where a finger finds it
        runCatching { foot = android.view.View(this); footAt = params(w, (FOOT * scale).roundToInt(), Gravity.BOTTOM or Gravity.START, "foot").apply { flags = flags or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE; alpha = 0f }; clear(FOOT); wm.addView(foot, footAt) }.onFailure { Log.w(TAG, "lower edge: $it") }
        // (only a window below Android's own bars hears that an app does without them)
        val ear = android.view.View(this); ear.setOnApplyWindowInsetsListener { _, i -> bared(!i.isVisible(android.view.WindowInsets.Type.statusBars())); i }
        runCatching { wm.addView(ear, params(1, 1, Gravity.TOP or Gravity.START, "ear").apply { type = WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY; flags = flags or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE; alpha = 0f }) }.onFailure { Log.w(TAG, "bars: $it") }
        getSystemService(android.hardware.display.DisplayManager::class.java).registerDisplayListener(object : android.hardware.display.DisplayManager.DisplayListener { override fun onDisplayAdded(n: Int) {}; override fun onDisplayRemoved(n: Int) {}; override fun onDisplayChanged(n: Int) { if (n == 0) turn() } }, main); turn()
    }
    /** An app lies on its side (a film, a game): the strips go along, and our own pages, which stand upright, turn the screen back when they come. */
    var turned = false; private var bare = false
    /** How far what comes from above stands in the middle then. */
    val inset get() = if (turned) (h - w) / 2f else 0f
    private fun turn() {
        val r = getSystemService(android.hardware.display.DisplayManager::class.java).getDisplay(0)?.rotation ?: 0; val on = r == 1 || r == 3; if (on == turned) return; turned = on; val n = if (on) h else w
        topAt.width = n; wm.updateViewLayout(top, topAt); lowAt.width = n; wm.updateViewLayout(low, lowAt); runCatching { footAt.width = n; clear(if (on) 21f else FOOT); wm.updateViewLayout(foot, footAt) }; tell("turned", "$on"); reach()
    }
    /** An app fills the whole screen: nothing of ours is seen over it, and only the very edges are ours. */
    private fun bared(on: Boolean) { if (on == bare) return; bare = on; tell("bared", "$on"); reach() }
    private fun reach() { val n = if (turned) h else w; val z = (13 * scale).roundToInt(); val l = (26 * scale).roundToInt()
        top.rootSurfaceControl?.setTouchableRegion(if (bare && brow <= (41 * scale).roundToInt()) android.graphics.Region(0, 0, n, z) else null); low.rootSurfaceControl?.setTouchableRegion(if (bare) android.graphics.Region((n * 0.2f).toInt(), l - z, (n * 0.8f).toInt(), l) else null) }
    private fun upright() { val o = if (away || places != null) android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED else android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT; if (bigAt.screenOrientation != o) { bigAt.screenOrientation = o; wm.updateViewLayout(big, bigAt) } }

    fun tell(what: String, json: String) { board.post { Engine.tell(what, json); kick() } }
    fun say(what: String, s: String) = tell(what, JSONObject.quote(s))
    fun picture(name: String, b: Bitmap) { val c = if (b.config == Bitmap.Config.ARGB_8888) b else b.copy(Bitmap.Config.ARGB_8888, false) ?: return; val px = IntArray(c.width * c.height); c.getPixels(px, 0, c.width, 0, 0, c.width, c.height); board.post { Engine.picture(name, px, c.width, c.height); kick() } }
    fun touch(k: Int, x: Float, y: Float) { board.post { Engine.touch(k, x, y); kick() } }
    fun atHome(y: Boolean) { apps.home = y; if (y) tell("came", "\"\"") else main.postDelayed({ apps.came() }, 300) }
    fun held() = tell("hold", "\"miria\"")
    fun surface(which: Int, s: SurfaceHolder?) { if (s != null) board.post { /* (a new surface has no glass yet) */ if (which == 3) lies = lies.toList().chunked(11).filter { it[0].toInt() != 3 }.flatten().toFloatArray(); Engine.surface(which, s.surface); kick() } else { val l = java.util.concurrent.CountDownLatch(1); board.post { Engine.surface(which, null); l.countDown() }; l.await(400, java.util.concurrent.TimeUnit.MILLISECONDS) } }

    /** What is to be done by the system goes to its thread. */
    private fun pump() { while (true) { val o = Engine.next() ?: break; val a = JSONArray(o); main.post { for (i in 0 until a.length()) { val p = a.getJSONArray(i); runCatching { act(p.getString(0), p.getString(1)) }.onFailure { Log.w(TAG, "${p.getString(0)}: $it") } } } } }
    // ---- the keyboard
    var keyPane: KeyPane? = null
    /** What it has learned is read when the phone was opened once: it is kept with the passcode. */
    fun learned() { steps.begin(); if (getSystemService(android.os.UserManager::class.java).isUserUnlocked) keys("keep", JSONObject.quote(File(filesDir, "keys").path)) }
    fun keys(what: String, json: String) { board.post { Engine.keys(what, json); kick() } }
    /** (What was written goes to the app at once, not with the next picture.) */
    fun keyed(k: Int, id: Int, x: Float, y: Float) { board.post { Engine.keysTouch(k, id, x, y); if (k != 1) pump(); kick() } }
    /** Its last row reaches down to the line at the lower edge: only the middle of that is pulled then. */
    fun typing(on: Boolean) { low.rootSurfaceControl?.setTouchableRegion(if (on) android.graphics.Region((w * 0.24f).toInt(), 0, (w * 0.76f).toInt(), (26 * scale).roundToInt()) else null) }
    private var pen = JSONObject()
    /** The field of ours that is written in has changed: another one, or its words. */
    private fun pen(o: JSONObject) { val i = getSystemService(InputMethodManager::class.java); val was = pen; pen = o; if (was.optString("kind") != o.optString("kind") || was.optBoolean("lines") != o.optBoolean("lines") || was.optBoolean("go") != o.optBoolean("go")) i.restartInput(big) else { val n = o.optString("before").length; i.updateSelection(big, if (o.optBoolean("chosen")) 0 else n, n, -1, -1) } }
    fun penBefore(): String = pen.optString("before")
    fun penInfo(i: android.view.inputmethod.EditorInfo) = Pen.info(i, pen)

    /** Draw from now on, until nothing moves any more. Only on the thread of the board. */
    fun kick() { Doze.now?.let { d -> main.post { d.stir() } }; if (running) return; running = true; last = 0; board.removeCallbacks(again); Choreographer.getInstance().postFrameCallback(this) }
    private val again = Runnable { kick() }; private var slept = 0L
    private val ahead = object : Runnable { override fun run() { if (!running && Engine.ahead()) board.postDelayed(this, 150) } }
    override fun doFrame(t: Long) {
        val dt = if (last == 0L) 1f / 120 else (t - last) / 1e9f; val idle = if (last == 0L && slept != 0L) ((t - slept) / 1e9f).coerceIn(0f, 3600f) else 0f; last = t; slept = t; val began = System.nanoTime(); val s = Engine.frame(dt, idle); runCatching { glass() }.onFailure { Log.w(TAG, "glass: $it") }; Engine.paint(); val took = (System.nanoTime() - began) / 1e6f; frames++; spent += took; longest = maxOf(longest, took)
        pump()
        if (s and 6 != state and 6) main.post { aside(s and 2 != 0, s and 4 != 0) }; state = s; val only = if (s and 8 != 0) Engine.spots() else null; if (!only.contentEquals(places)) { places = only; main.post { touched(only); upright() } }
        // a notice that has just come needs more of the upper edge
        val b = s ushr 8; if (b != brow && b > 0) { brow = b; main.post { if (topAt.height != b) { topAt.height = b; wm.updateViewLayout(top, topAt); reach() } } }
        if (s and 1 != 0) Choreographer.getInstance().postFrameCallback(this) else { running = false; val w = Engine.soon(); if (w > 0) board.postDelayed(again, w.toLong()); board.removeCallbacks(ahead); board.postDelayed(ahead, 700) }
        if (frames >= 300 || !running) { if (Log.isLoggable(TAG, Log.DEBUG)) Log.d(TAG, "%d frames, %.1f ms each, %.1f at most".format(frames, spent / frames, longest) + if (running) ", still: ${Engine.why()}" else ""); frames = 0; spent = 0f; longest = 0f }
    }
    /** Something small lies over an app (how loud it is, a picture of the screen): the rest of the app takes the finger as before. */
    @Volatile private var places: IntArray? = null
    private fun touched(v: IntArray?) { big.rootSurfaceControl?.setTouchableRegion(v?.let { android.graphics.Region().apply { for (i in 0 until it.size / 4) union(android.graphics.Rect(it[i * 4], it[i * 4 + 1], it[i * 4 + 2], it[i * 4 + 3])) } }) }
    /** We do not see what is behind our surfaces when that is an app: the system blurs it there. (A name that Android keeps for its own parts.) */
    private val blurs: ((SurfaceControl.Transaction, SurfaceControl, List<FloatArray>) -> Unit)? = runCatching { val c = SurfaceControl.Transaction::class.java
        // (in Android 17 QPR2 each of them is a thing of its own; before, it was ten numbers)
        runCatching { val one = Class.forName("android.view.RoundedRectBlurRegion").getDeclaredConstructor(android.graphics.RectF::class.java, FloatArray::class.java, Float::class.javaPrimitiveType, Float::class.javaPrimitiveType).apply { isAccessible = true }; val m = c.getDeclaredMethod("setBlurRegions", SurfaceControl::class.java, ArrayList::class.java)
            val f = { t: SurfaceControl.Transaction, sc: SurfaceControl, l: List<FloatArray> -> m.invoke(t, sc, ArrayList(l.map { one.newInstance(android.graphics.RectF(it[2], it[3], it[4], it[5]), floatArrayOf(it[6], it[6], it[7], it[7], it[8], it[8], it[9], it[9]), it[1], it[0]) })); Unit }; f }.getOrElse { val m = c.getDeclaredMethod("setBlurRegions", SurfaceControl::class.java, Array<FloatArray>::class.java); val f = { t: SurfaceControl.Transaction, sc: SurfaceControl, l: List<FloatArray> -> m.invoke(t, sc, l.toTypedArray()); Unit }; f }
    }.onFailure { Log.w(TAG, "no glass over apps: $it") }.getOrNull()
    private var lies = FloatArray(0)
    private fun glass() {
        val g = Engine.glass() ?: FloatArray(0); if (g.contentEquals(lies)) return; val all = (g.toList().chunked(11) + lies.toList().chunked(11)).map { it[0].toInt() }.toSet(); var late = false
        for (n in all) { val l = g.toList().chunked(11).filter { it[0].toInt() == n }.map { it.drop(1).toFloatArray() }; val v: SurfaceView? = when (n) { 0 -> big; 3 -> keyPane; else -> top }; val sc: SurfaceControl? = v?.surfaceControl
            // (the keyboard comes before its window does: what could not be laid down now is laid down with the next picture)
            if (v == null || sc?.isValid != true) { if (l.isNotEmpty()) late = true; continue }; val t = SurfaceControl.Transaction(); runCatching { blurs?.invoke(t, sc, l) }.onFailure { Log.w(TAG, "glass: $it") }
            // (its window draws into a surface of its own, and no frame of this window goes along with it)
            if (n == 3 || l.isEmpty() || runCatching { v.applyTransactionToFrame(t) }.isFailure) t.apply() }
        if (late) kick() else lies = g
    }
    private var frames = 0; private var spent = 0f; private var longest = 0f
    private val sides = Sides(this)
    /** An app has the finger: nothing of ours lies over it, or only something small. */
    val under get() = away || places != null
    @Volatile private var away = false; private var brow = 0
    /** Words are written on the board: the keyboard belongs to it. */
    private var writing = false
    /** (Asked before the window has the focus, the keyboard does not come: so it is asked for again when it has.) */
    fun focused() { if (writing) getSystemService(InputMethodManager::class.java).showSoftInput(big, 0) }
    /** An app is in front: the large window is not seen and takes no touch; what is written goes to the app. */
    private fun aside(quiet: Boolean, writes: Boolean) {
        writing = writes
        if (quiet != away) { away = quiet; SurfaceControl.Transaction().use { it.setVisibility(big.surfaceControl, !quiet).apply() } }
        val f = bigAt.flags; bigAt.flags = (if (quiet) f or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE else f and WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE.inv()).let { if (writes) it and WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE.inv() else it or WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE }; if (bigAt.flags != f) wm.updateViewLayout(big, bigAt); upright()
        val k = getSystemService(InputMethodManager::class.java); if (writes) { big.requestFocus(); big.post { k.showSoftInput(big, 0) } } else if (f and WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE == 0) k.hideSoftInputFromWindow(big.windowToken, 0)
    }
    val walls by lazy { Walls(this) }
    val own by lazy { Own(this) }
    fun wall() = walls.show()

    /** What SysBoard wants done. */
    private fun act(what: String, with: String) { when {
        what.startsWith("set ") -> sys.set(what.substring(4), with.toDouble())
        what == "pack" -> packs.act(with); what == "offer" -> Offers.did(this, with); what == "first" -> first.act(with); what == "beside" -> mine.act(with); what == "me" -> if (with == "pic") own.ask() else tell("leave", "null")
        what == "shop" -> shop.act(with); what == "deep" -> deep.act(with); what == "pen" -> pen(JSONObject(with)); what == "keys" -> { val a = JSONArray(with); if (a.getString(0) == "ear" && Keys.now == null) mind.dictate(a.getString(1)) else Keys.now?.act(a.getString(0), a.opt(1)) } what == "other" -> sys.leave()
        what == "shot" -> Shot.act(this, with); what == "cast" -> if (Reel.on) Reel.stop() else watch.cast(sys.told("cast")); what == "record" -> Reel.tap(this)
        what == "layout" -> store().edit().putString("layout", with).apply()
        what == "look" -> { store().edit().putString("look", with).apply(); sys.dress() }
        else -> if (!apps.act(what, with)) sys.act(what, with)
    } }
}

/** One of the windows: a surface that the engine draws on. */
class Pane(private val sh: Shell, private val which: Int) : SurfaceView(sh), SurfaceHolder.Callback {
    init { setZOrderOnTop(true); holder.setFormat(PixelFormat.RGBA_8888); holder.addCallback(this); isFocusable = which == 0; isFocusableInTouchMode = which == 0; defaultFocusHighlightEnabled = false; if (which == 0) setOnApplyWindowInsetsListener { _, i -> sh.sys.say("keys" to i.getInsets(android.view.WindowInsets.Type.ime()).bottom / sh.scale); i } }
    override fun surfaceCreated(h: SurfaceHolder) = sh.surface(which, h)
    private var tall = 0; private var wide = 0
    override fun surfaceChanged(h: SurfaceHolder, f: Int, w: Int, x: Int) { if (which != 0 && tall != 0 && (tall != x || wide != w)) sh.surface(which, h); tall = x; wide = w }
    override fun surfaceDestroyed(h: SurfaceHolder) = sh.surface(which, null)
    @Suppress("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_DOWN) { requestUnbufferedDispatch(e); if (which != 0) sh.apps.look() }
        val k = when (e.actionMasked) { MotionEvent.ACTION_DOWN -> 0; MotionEvent.ACTION_MOVE -> 1; MotionEvent.ACTION_UP -> 2; MotionEvent.ACTION_CANCEL -> 3; else -> return true }
        if (sh.turned && which != 0 && !(which == 1 && height > 41 * sh.scale)) return pulled(k, e)
        sh.touch(k, e.rawX - if (which == 1) sh.inset else 0f, e.rawY); return true
    }
    /** Over an app that lies on its side: from above come the notices and the control centre, from below the way home. */
    private var from: FloatArray? = null
    private fun pulled(k: Int, e: MotionEvent): Boolean {
        if (k == 0) from = floatArrayOf(e.rawX, e.rawY); val f = from ?: return true; val d = (e.rawY - f[1]) / sh.scale; val s = (e.rawX - f[0]) / sh.scale
        if (which == 1 && d > 18) { from = null; sh.tell("show", if (f[0] > sh.h / 2f) "\"control\"" else "\"notes\"") } else if (which == 2 && -d > 22 && -d > Math.abs(s)) { from = null; sh.tell("home", "null") }; if (k > 1) from = null; return true
    }
    // words from the keyboard
    override fun onWindowFocusChanged(has: Boolean) { super.onWindowFocusChanged(has); if (has && which == 0) post { sh.focused() } }
    override fun onCheckIsTextEditor() = which == 0
    override fun onCreateInputConnection(i: EditorInfo): InputConnection {
        sh.penInfo(i)
        return object : BaseInputConnection(this, false) {
            fun key(n: String, s: String) { sh.board.post { Engine.key(n, s); sh.kick() } }
            override fun commitText(t: CharSequence, at: Int): Boolean { key("", t.toString()); return true }
            override fun deleteSurroundingText(a: Int, b: Int): Boolean { repeat(a.coerceIn(0, 200)) { key("backspace", "") }; return true }
            override fun getTextBeforeCursor(n: Int, f: Int): CharSequence = sh.penBefore().takeLast(n)
            override fun performEditorAction(a: Int): Boolean { key("enter", ""); return true }
            override fun sendKeyEvent(e: KeyEvent): Boolean { if (e.action == KeyEvent.ACTION_DOWN) this@Pane.onKeyDown(e.keyCode, e); return true }
        }
    }
    override fun onKeyDown(c: Int, e: KeyEvent): Boolean { val n = when (c) { KeyEvent.KEYCODE_DEL -> "backspace"; KeyEvent.KEYCODE_ENTER -> "enter"; KeyEvent.KEYCODE_ESCAPE, KeyEvent.KEYCODE_BACK -> "escape"; KeyEvent.KEYCODE_DPAD_LEFT -> "left"; KeyEvent.KEYCODE_DPAD_RIGHT -> "right"; else -> "" }; val s = if (n.isEmpty() && e.unicodeChar > 31) String(Character.toChars(e.unicodeChar)) else ""; if (n.isEmpty() && s.isEmpty()) return super.onKeyDown(c, e); sh.board.post { Engine.key(n, s); sh.kick() }; return true }
}
