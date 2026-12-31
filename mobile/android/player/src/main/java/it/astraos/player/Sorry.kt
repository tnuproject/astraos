package it.astraos.player

import android.app.Activity
import android.app.Dialog
import android.content.ClipData
import android.content.ClipboardManager
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.content.res.ColorStateList
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.animation.PathInterpolator
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/** What is said when an app has come to its end by a fault of its own. The engine that draws everything else has ended with it, so this is made of what Android has, in our look. */
object Sorry {
    fun say(a: Activity, name: String, why: String, letters: String?, done: () -> Unit) {
        val dark = Run.dark(a); val k = a.resources.displayMetrics.density; val ink = if (dark) Color.WHITE else 0xFF1C1C1E.toInt(); val soft = if (dark) 0xB3FFFFFF.toInt() else 0x991C1C1E.toInt()
        val face = runCatching { Typeface.createFromFile(letters!!) }.getOrDefault(Typeface.DEFAULT); fun dp(n: Int) = (n * k).toInt()
        fun ground(c: Int, r: Int) = GradientDrawable().apply { setColor(c); cornerRadius = r * k }
        fun words(s: String, size: Float, c: Int, weight: Int) = TextView(a).apply { text = s; textSize = size; setTextColor(c); typeface = Typeface.create(face, weight, false); gravity = Gravity.CENTER }
        val d = Dialog(a, android.R.style.Theme_Translucent_NoTitleBar)
        fun knob(s: String, back: Int, c: Int, act: () -> Unit) = words(s, 16f, c, 600).apply { background = RippleDrawable(ColorStateList.valueOf(0x33FFFFFF), ground(back, 24), null); setPadding(0, dp(13), 0, dp(13)); setOnClickListener { act() } }
        val card = LinearLayout(a).apply {
            orientation = LinearLayout.VERTICAL; background = ground(if (dark) 0xFF232326.toInt() else 0xFFFAFAFC.toInt(), 32); setPadding(dp(22), dp(24), dp(22), dp(20))
            addView(words(Engine.word("“{}” has closed").replace("{}", name), 19f, ink, 700))
            addView(ScrollView(a).apply { addView(words(why, 14f, soft, 400).apply { setTextIsSelectable(false) }) }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, 1f).apply { topMargin = dp(10) })
            addView(knob(Engine.word("Close"), 0xFFFF0084.toInt(), Color.WHITE) { d.dismiss() }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(20) })
            addView(knob(Engine.word("Copy the error"), if (dark) 0x1FFFFFFF else 0x14000000, ink) { a.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("", why)) }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(8) })
        }
        d.setContentView(LinearLayout(a).apply { gravity = Gravity.CENTER; setPadding(dp(28), dp(80), dp(28), dp(80)); addView(card, LinearLayout.LayoutParams(dp(340).coerceAtMost(a.resources.displayMetrics.widthPixels - dp(56)), WRAP_CONTENT)) })
        d.window?.apply { setBackgroundDrawable(ColorDrawable(0x73000000)); setLayout(MATCH_PARENT, MATCH_PARENT) }
        d.setOnDismissListener { done() }; d.show()
        card.scaleX = 0.86f; card.scaleY = 0.86f; card.alpha = 0f; card.animate().scaleX(1f).scaleY(1f).alpha(1f).setDuration(420).setInterpolator(PathInterpolator(0.2f, 1.25f, 0.3f, 1f)).start()
    }
}
