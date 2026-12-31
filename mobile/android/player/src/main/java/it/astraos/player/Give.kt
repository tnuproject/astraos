package it.astraos.player

import android.app.Activity
import android.content.Intent
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Bundle
import android.provider.MediaStore
import android.util.Log
import java.io.File
import org.json.JSONArray

/**
 * The app, opened by another one that waits for something: a photo or a film (the camera), files (the app that shows them for
 * SysBoard, which hands them on). The app hears of it as of a file, "wants:…", and answers with board.ask("give", paths).
 */
class Give : Main() {
    private var given = false
    override fun onCreate(b: Bundle?) { super.onCreate(b); setResult(RESULT_CANCELED) }
    fun done(l: List<String>) {
        if (given) return; given = true; if (l.isEmpty()) { finish(); return }
        when (intent.action) {
            MediaStore.ACTION_IMAGE_CAPTURE, MediaStore.ACTION_IMAGE_CAPTURE_SECURE, MediaStore.ACTION_VIDEO_CAPTURE -> {
                val f = File(l[0]); val to = intent.getParcelableExtra(MediaStore.EXTRA_OUTPUT, Uri::class.java); val film = intent.action == MediaStore.ACTION_VIDEO_CAPTURE
                Hands.slow.execute { val r = runCatching {
                    if (to != null) { contentResolver.openOutputStream(to, "wt")!!.use { o -> f.inputStream().use { it.copyTo(o) } }; f.delete(); Hands.act("gone", f.path); Intent().setData(to) }
                    else if (film) Intent().setData(Door.of(this, f.path)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    else Intent("inline-data").putExtra("data", BitmapFactory.decodeFile(f.path, BitmapFactory.Options().apply { inSampleSize = 16 }))
                }.onFailure { Log.w("Lyra", "what was wanted: $it") }.getOrNull(); runOnUiThread { if (r != null) setResult(RESULT_OK, r); finish() } }
            }
            else -> { setResult(RESULT_OK, Intent().putExtra("files", JSONArray(l).toString())); finish() }
        }
    }
    companion object {
        /** What is wanted, as the app hears it. */
        fun word(i: Intent): String? = when (i.action) {
            MediaStore.ACTION_IMAGE_CAPTURE, MediaStore.ACTION_IMAGE_CAPTURE_SECURE -> "wants:photo"; MediaStore.ACTION_VIDEO_CAPTURE -> "wants:film"
            "it.astraos.action.CHOOSE" -> "wants:" + i.getStringExtra("wants").orEmpty()
            // (the camera and the clock, opened by a button of somebody else, or by Miria)
            MediaStore.INTENT_ACTION_VIDEO_CAMERA -> "film"; MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA -> "photo"; MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA_SECURE -> "photo:shut"
            android.provider.AlarmClock.ACTION_SET_TIMER -> i.getIntExtra(android.provider.AlarmClock.EXTRA_LENGTH, 0).let { if (it > 0) "timer:$it" else "timers" }
            android.provider.AlarmClock.ACTION_SET_ALARM -> (if (i.getBooleanExtra(android.provider.AlarmClock.EXTRA_SKIP_UI, false)) "set:" else "alarm:") + i.getIntExtra(android.provider.AlarmClock.EXTRA_HOUR, 7) + ":" + i.getIntExtra(android.provider.AlarmClock.EXTRA_MINUTES, 0) + ":" + i.getStringExtra(android.provider.AlarmClock.EXTRA_MESSAGE).orEmpty()
            android.provider.AlarmClock.ACTION_SHOW_ALARMS -> "alarms"; android.provider.AlarmClock.ACTION_SHOW_TIMERS -> "timers"
            // (somebody has a new person or a new day to write down: the page for it opens, filled in)
            Intent.ACTION_INSERT, "android.intent.action.INSERT_OR_EDIT", Intent.ACTION_EDIT -> { val x = i.extras
                fun of(vararg l: Pair<String, String>) = "new?" + l.mapNotNull { (k, from) -> x?.get(from)?.toString()?.takeIf { it.isNotBlank() }?.let { "$k=" + Uri.encode(it) } }.joinToString("&")
                val kind = i.type ?: if (i.data?.authority == "com.android.calendar") "event" else "contact"
                if (kind.endsWith("event")) of("title" to "title", "note" to "description", "place" to "eventLocation", "from" to "beginTime", "to" to "endTime", "all" to "allDay") else of("name" to "name", "phone" to "phone", "mail" to "email", "company" to "company", "note" to "notes", "address" to "postal") }
            else -> null
        }
    }
}
