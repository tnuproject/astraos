package it.astraos.sysboard

import android.text.InputType
import android.view.inputmethod.EditorInfo
import org.json.JSONObject

/** What a field that we draw ourselves is, in the words of Android (`Pen` in crates/ui). The apps written in Lyra have the same (mobile/android/player). */
object Pen {
    fun info(i: EditorInfo, o: JSONObject) {
        val kind = o.optString("kind"); val lines = o.optBoolean("lines"); val go = o.optBoolean("go"); i.inputType = InputType.TYPE_CLASS_TEXT or when (kind) { "secret" -> InputType.TYPE_TEXT_VARIATION_PASSWORD; "mail" -> InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS; "code" -> InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or InputType.TYPE_TEXT_FLAG_MULTI_LINE; else -> if (lines) InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES else if (!go) InputType.TYPE_TEXT_FLAG_CAP_SENTENCES else 0 }
        i.imeOptions = (if (lines || kind == "code") EditorInfo.IME_ACTION_NONE else if (go) EditorInfo.IME_ACTION_GO else EditorInfo.IME_ACTION_DONE) or EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_FLAG_NO_EXTRACT_UI; val n = o.optString("before").length; i.initialSelStart = n; i.initialSelEnd = n
    }
}
