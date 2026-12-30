package it.astraos.sysboard

import android.content.ClipDescription
import android.content.ClipboardManager
import android.graphics.PixelFormat
import android.inputmethodservice.InputMethodService
import android.media.AudioManager
import android.os.VibrationEffect
import android.os.Vibrator
import android.provider.Settings
import android.text.InputType
import android.util.Log
import android.view.*
import android.view.inputmethod.EditorInfo
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.abs

/** The keyboard of the phone, as Android asks for it. What it looks like and what it knows of words is in Rust (keys.rs), on the same
 *  thread and card as the rest of SysBoard; here is what is being written in, and what is done to it. */
class Keys : InputMethodService() {
    companion object { var now: Keys? = null
        /** How it is wished to be: `Conf` in keys.rs. */
        fun conf(sh: Shell): JSONObject { val o = runCatching { JSONObject(Settings.Secure.getString(sh.contentResolver, "astra_keys") ?: "{}") }.getOrElse { JSONObject() }; if (!o.has("langs")) o.put("langs", JSONArray(listOf(sh.language().substringBefore('-'), "en").distinct())); return o }
        fun set(sh: Shell, k: String, v: Any) { val o = conf(sh).put(k, v); Settings.Secure.putString(sh.contentResolver, "astra_keys", o.toString()); sh.keys("conf", o.toString()); now?.high() }
    }
    private val sh get() = Shell.now!!
    private var pane: KeyPane? = null; private var info: EditorInfo? = null; private var some = false; private var plain = false
    private val clips by lazy { getSystemService(ClipboardManager::class.java) }
    private val copied = ClipboardManager.OnPrimaryClipChangedListener { runCatching { val c = clips.primaryClip ?: return@runCatching; if (c.description.extras?.getBoolean(ClipDescription.EXTRA_IS_SENSITIVE) != true && c.itemCount > 0) c.getItemAt(0).text?.toString()?.let { if (it.isNotBlank()) sh.keys("copy", JSONObject.quote(it.take(20000))) } } }

    override fun onCreate() { super.onCreate(); now = this; window.window?.setDecorFitsSystemWindows(false); clips.addPrimaryClipChangedListener(copied) }
    override fun onDestroy() { clips.removePrimaryClipChangedListener(copied); now = null; super.onDestroy() }
    override fun onEvaluateFullscreenMode() = false
    override fun onEvaluateInputViewShown(): Boolean { super.onEvaluateInputViewShown(); return true }
    override fun onCreateInputView(): View { val p = KeyPane(sh); pane = p; val f = android.widget.FrameLayout(this); f.addView(p, android.widget.FrameLayout.LayoutParams(-1, tall())); return f }
    private fun tall(): Int { val w = getSystemService(WindowManager::class.java).currentWindowMetrics.bounds.width(); val o = java.util.concurrent.FutureTask { Engine.keysHigh(w) }; sh.board.post(o); return runCatching { o.get(700, java.util.concurrent.TimeUnit.MILLISECONDS) }.getOrDefault(0).takeIf { it > 0 } ?: (310 * sh.scale).toInt() }
    /** Its height has changed: another row, or the phone was turned. */
    fun high() { val p = pane ?: return; val t = tall(); if (p.layoutParams.height != t) { p.layoutParams.height = t; p.requestLayout() } }

    override fun onStartInputView(i: EditorInfo, again: Boolean) {
        super.onStartInputView(i, again); info = i; high(); val c = i.inputType and InputType.TYPE_MASK_CLASS; val v = i.inputType and InputType.TYPE_MASK_VARIATION; val f = i.inputType and InputType.TYPE_MASK_FLAGS; plain = i.inputType == InputType.TYPE_NULL
        val text = c == InputType.TYPE_CLASS_TEXT || c == 0; val secret = text && v in listOf(InputType.TYPE_TEXT_VARIATION_PASSWORD, InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD, InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD)
        val kind = when { c == InputType.TYPE_CLASS_PHONE -> "phone"; c == InputType.TYPE_CLASS_NUMBER || c == InputType.TYPE_CLASS_DATETIME -> "number"; secret -> "secret"; v == InputType.TYPE_TEXT_VARIATION_URI -> "web"; v == InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS || v == InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS -> "mail"; else -> "" }
        val lines = text && f and InputType.TYPE_TEXT_FLAG_MULTI_LINE != 0 && i.imeOptions and EditorInfo.IME_MASK_ACTION in listOf(EditorInfo.IME_ACTION_NONE, EditorInfo.IME_ACTION_UNSPECIFIED) || i.imeOptions and EditorInfo.IME_FLAG_NO_ENTER_ACTION != 0
        val enter = when (i.imeOptions and EditorInfo.IME_MASK_ACTION) { EditorInfo.IME_ACTION_GO -> "go"; EditorInfo.IME_ACTION_SEARCH -> "search"; EditorInfo.IME_ACTION_SEND -> "send"; EditorInfo.IME_ACTION_NEXT -> "next"; EditorInfo.IME_ACTION_DONE -> "done"; EditorInfo.IME_ACTION_PREVIOUS -> "before"; else -> "" }
        val caps = when { !text || kind != "" -> 0; f and InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS != 0 -> 3; f and InputType.TYPE_TEXT_FLAG_CAP_WORDS != 0 -> 2; f and InputType.TYPE_TEXT_FLAG_CAP_SENTENCES != 0 -> 1; else -> 0 }
        some = i.initialSelStart >= 0 && i.initialSelStart != i.initialSelEnd
        sh.keys("begin", JSONObject().put("w", window.window!!.decorView.width).put("kind", kind).put("enter", enter).put("lines", lines).put("caps", caps).put("guess", !plain && f and InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS == 0 && kind == "").put("learn", i.imeOptions and EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING == 0).put("before", before() ?: "").toString()); sh.typing(true)
    }
    override fun onFinishInputView(done: Boolean) { super.onFinishInputView(done); sh.keys("end", "null"); sh.mind.hush(); sh.typing(false) }
    private fun before() = runCatching { currentInputConnection?.getTextBeforeCursor(60, 0)?.toString() }.getOrNull()
    // (what we did ourselves comes back a moment later: only what is still different then was somebody else)
    private val look = Runnable { before()?.let { sh.keys("text", JSONObject.quote(it)) } }
    private fun soon() { sh.main.removeCallbacks(look); sh.main.postDelayed(look, 120) }
    override fun onUpdateSelection(a: Int, b: Int, c: Int, d: Int, e: Int, f: Int) { super.onUpdateSelection(a, b, c, d, e, f); some = c != d; soon() }

    /** What the keyboard wants done. */
    fun act(what: String, v: Any?) { val c = currentInputConnection; when (what) {
        "put" -> { c ?: return; val a = v as JSONArray; val n = a.getInt(0); val s = a.getString(1); c.beginBatchEdit()
            if (plain && n > 0) repeat(n) { sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL) } else if (some && s.isEmpty()) c.commitText("", 1) else if (n > 0 && !some) c.deleteSurroundingText(n, 0)
            if (s.isNotEmpty()) c.commitText(s, 1); c.endBatchEdit(); some = false }
        "erase" -> if (some) { c?.commitText("", 1); some = false } else sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
        "enter" -> { val i = info; val k = i?.imeOptions?.and(EditorInfo.IME_MASK_ACTION) ?: 0; if (i != null && i.actionId != 0 && i.actionLabel != null) c?.performEditorAction(i.actionId) else if (i != null && i.imeOptions and EditorInfo.IME_FLAG_NO_ENTER_ACTION == 0 && k > EditorInfo.IME_ACTION_NONE) c?.performEditorAction(k) else sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER) }
        "move" -> { val n = v as Int; repeat(abs(n)) { sendDownUpKeyEvents(if (n < 0) KeyEvent.KEYCODE_DPAD_LEFT else KeyEvent.KEYCODE_DPAD_RIGHT) }; soon() }
        "hide" -> requestHideSelf(0); "settings" -> { requestHideSelf(0); sh.tell("page", "\"x>general>keyboard\"") }
        "ear" -> sh.mind.dictate(v as String); "feel" -> feel(v as String); else -> Log.i(Shell.TAG, "the keyboard wants $what") } }

    private val shake by lazy { getSystemService(Vibrator::class.java) }; private val audio by lazy { getSystemService(AudioManager::class.java) }
    private val tick = VibrationEffect.createPredefined(VibrationEffect.EFFECT_TICK); private val click = VibrationEffect.createPredefined(VibrationEffect.EFFECT_CLICK)
    private fun feel(k: String) { val o = conf(sh); if (o.optBoolean("buzz", true)) shake.vibrate(if (k == "heavy" || k == "error") click else tick); if (o.optBoolean("sound", false)) when (k) { "key" -> AudioManager.FX_KEYPRESS_STANDARD; "delete" -> AudioManager.FX_KEYPRESS_DELETE; "return" -> AudioManager.FX_KEYPRESS_RETURN; "space" -> AudioManager.FX_KEYPRESS_SPACEBAR; else -> null }?.let { audio.playSoundEffect(it, -1f) } }
}

/** What it is drawn on. More than one finger writes. */
class KeyPane(private val sh: Shell) : SurfaceView(sh), SurfaceHolder.Callback {
    init { setZOrderOnTop(true); holder.setFormat(PixelFormat.RGBA_8888); holder.addCallback(this); isFocusable = false; importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES }
    override fun onAttachedToWindow() { super.onAttachedToWindow(); sh.keyPane = this }
    override fun surfaceCreated(h: SurfaceHolder) {}
    override fun surfaceChanged(h: SurfaceHolder, f: Int, w: Int, x: Int) = sh.surface(3, h)
    override fun surfaceDestroyed(h: SurfaceHolder) = sh.surface(3, null)
    @Suppress("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean { val i = e.actionIndex; when (e.actionMasked) {
        MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> { if (e.actionMasked == MotionEvent.ACTION_DOWN) requestUnbufferedDispatch(e); sh.keyed(0, e.getPointerId(i), e.getX(i), e.getY(i)) }
        MotionEvent.ACTION_MOVE -> for (k in 0 until e.pointerCount) { for (n in 0 until e.historySize) sh.keyed(1, e.getPointerId(k), e.getHistoricalX(k, n), e.getHistoricalY(k, n)); sh.keyed(1, e.getPointerId(k), e.getX(k), e.getY(k)) }
        MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> sh.keyed(2, e.getPointerId(i), e.getX(i), e.getY(i)); MotionEvent.ACTION_CANCEL -> sh.keyed(3, 0, 0f, 0f) }; return true }
}
