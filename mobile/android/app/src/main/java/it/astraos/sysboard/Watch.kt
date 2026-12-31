package it.astraos.sysboard

import android.app.AppOpsManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioManager
import android.media.IVolumeController
import android.media.projection.IMediaProjectionWatcherCallback
import android.media.projection.MediaProjectionEvent
import android.media.projection.MediaProjectionInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.DropBoxManager
import android.provider.Settings
import android.util.Log
import android.view.ContentRecordingSession
import org.json.JSONArray
import org.json.JSONObject

/** What Android would show by itself, in windows and signs of its own: here it is told to SysBoard, and Android's stay away. */
class Watch(private val sh: Shell) {
    private fun safe(what: String, f: () -> Unit) { try { f() } catch (e: Throwable) { Log.w(Shell.TAG, "$what: ${e.cause ?: e}") } }
    private fun <T> get(c: Class<T>): T = sh.getSystemService(c)!!
    private fun w(s: String, vararg with: String): String { var o = Rom.word(s); for (x in with) o = o.replaceFirst("{}", x); return o }

    fun begin() { colours(); /* (Android's own bar comes later than this and takes the place: it is taken back) */ for (s in listOf(0L, 6L, 25L, 90L)) sh.main.postDelayed({ safe("volume") { val m = get(AudioManager::class.java); Hidden.call(m, "setVolumeController", loud); /* (who does not say that the bar is seen has the first presses of the buttons thrown away while nothing plays) */ Hidden.call(m, "notifyVolumeControllerVisible", loud, true) } }, s * 1000); safe("lamps", ::lamps); safe("screen", ::cast); safe("vpn", ::tunnel); safe("faults", ::faults); safe("off") {
        sh.registerReceiver(object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) = sh.tell("bye", (i.action == Intent.ACTION_SHUTDOWN && !again).toString()) }, IntentFilter(Intent.ACTION_SHUTDOWN), Context.RECEIVER_EXPORTED) } }
    /** It starts again after it went off: only the words are different. */
    @Volatile var again = false

    /** The windows that Android draws itself take grey and our colour, not what it finds in the wallpaper; it does not say what SysBoard says. */
    private fun colours() = safe("colours") { val r = sh.contentResolver; val k = "theme_customization_overlay_packages"; val c = "FF0084"
        val o = JSONObject().put("android.theme.customization.system_palette", c).put("android.theme.customization.accent_color", c).put("android.theme.customization.color_source", "preset").put("android.theme.customization.theme_style", "RAINBOW").toString(); if (Settings.Secure.getString(r, k)?.contains("\"$c\"") != true) Settings.Secure.putString(r, k, o)
        Settings.Global.putInt(r, "hide_error_dialogs", 1); if (Settings.Secure.getString(r, "assistant").isNullOrEmpty()) Settings.Secure.putString(r, "assistant", "it.astraos.sysboard/.Held") /* the button that is held calls Miria */; Settings.Secure.putString(r, "immersive_mode_confirmations", "confirmed"); Settings.Secure.putInt(r, "clipboard_show_access_notifications", 0); Settings.Secure.putInt(r, "show_rotation_suggestions", 0)
        // (what was copied would be shown in a window of its own in the corner)
        runCatching { val u = sh.packageManager.getPackageUid("com.android.systemui", 0); Hidden.call(get(AppOpsManager::class.java), "setMode", "android:read_clipboard", u, "com.android.systemui", AppOpsManager.MODE_IGNORED) } }

    /** How loud it is, when an app or a button on the headphones changed it. */
    private val loud = object : IVolumeController.Stub() {
        override fun volumeChanged(stream: Int, flags: Int) { sh.main.post { sh.sys.look() }; if (flags and AudioManager.FLAG_SHOW_UI == 0) return; val m = get(AudioManager::class.java); val n = when (stream) { AudioManager.STREAM_VOICE_CALL, 6 -> 0; AudioManager.STREAM_RING, AudioManager.STREAM_NOTIFICATION, AudioManager.STREAM_SYSTEM -> 2; AudioManager.STREAM_ALARM -> 4; else -> 3 }
            sh.tell("loud", "[$n,${m.getStreamVolume(n) / m.getStreamMaxVolume(n).coerceAtLeast(1).toFloat()}]") }
        override fun displaySafeVolumeWarning(flags: Int) { sh.main.post { Offers.show(sh, JSONObject().put("title", "Louder than is good for your ears?").put("text", "Listening at this volume for a long time can damage your hearing.").put("face", "music").put("knobs", JSONArray().put(JSONArray(listOf("no", "Leave it", false))).put(JSONArray(listOf("yes", "Louder", true))))) { x -> if (x == "yes") Hidden.call(get(AudioManager::class.java), "disableSafeMediaVolume") } } }
        override fun displayCsdWarning(warning: Int, ms: Int) { sh.main.post { note(5, "music", "Sound", "Your ears need a break", "You have listened to loud music for a long time.", null) } }
        override fun masterMuteChanged(flags: Int) {}
        override fun setLayoutDirection(d: Int) {}
        override fun dismiss() {}
        override fun setA11yMode(mode: Int) {}
    }

    /** The small lamps beside the clock: green for the camera, orange for the microphone. */
    private fun lamps() { val on = HashSet<String>(); val m = get(AppOpsManager::class.java); m.startWatchingActive(arrayOf(AppOpsManager.OPSTR_CAMERA, AppOpsManager.OPSTR_RECORD_AUDIO), sh.mainExecutor) { op, uid, p, y -> val k = "$op $uid $p"; if (y) on += k else on -= k; sh.sys.say("cam" to on.any { it.startsWith(AppOpsManager.OPSTR_CAMERA) }, "mic" to on.any { it.startsWith(AppOpsManager.OPSTR_RECORD_AUDIO) }) }
        // (they are watched from here on: only now does Android's own sign, which would lie over ours, stay away)
        Hidden.static("android.provider.DeviceConfig", "setProperty", "privacy", "camera_mic_icons_enabled", "false", true) }

    private fun cast() { val m = Hidden.service("media_projection", "android.media.projection.IMediaProjectionManager"); Hidden.call(m, "addCallback", object : IMediaProjectionWatcherCallback.Stub() {
        override fun onStart(i: MediaProjectionInfo) { sh.sys.say("cast" to if (i.packageName == sh.packageName) Reel.SIGN else name(i.packageName)) }
        override fun onStop(i: MediaProjectionInfo) { if (!Reel.on) sh.sys.say("cast" to "") }
        override fun onRecordingSessionSet(i: MediaProjectionInfo, s: ContentRecordingSession?) {}
        override fun onMediaProjectionEvent(e: MediaProjectionEvent, i: MediaProjectionInfo?, s: ContentRecordingSession?) {}
    }) }
    /** The red time was tapped. */
    fun cast(who: String) { Offers.show(sh, JSONObject().put("title", w("{} sees the screen", who)).put("text", "").put("face", "").put("knobs", JSONArray().put(JSONArray(listOf("no", "Go on", false))).put(JSONArray(listOf("yes", "Stop", true))))) { x -> if (x == "yes") Hidden.call(Hidden.service("media_projection", "android.media.projection.IMediaProjectionManager"), "stopActiveProjection", 4) } }
    private fun name(p: String) = sh.apps.known(p)?.first ?: runCatching { sh.packageManager.getApplicationInfo(p, 0).loadLabel(sh.packageManager).toString().take(40) }.getOrDefault(p)

    private fun tunnel() { val on = HashSet<Network>(); get(ConnectivityManager::class.java).registerNetworkCallback(NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_VPN).removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build(), object : ConnectivityManager.NetworkCallback() { override fun onAvailable(n: Network) { on += n; sh.sys.say("tunnel" to true) }; override fun onLost(n: Network) { on -= n; sh.sys.say("tunnel" to on.isNotEmpty()) } }) }

    /** An app that was in front broke down or did not answer: said in one line, with the way back into it. */
    private fun faults() { val d = get(DropBoxManager::class.java); val tags = listOf("data_app_crash", "system_app_crash", "data_app_anr", "system_app_anr", "data_app_native_crash", "system_app_native_crash"); var last = 0L
        sh.registerReceiver(object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { val tag = i.getStringExtra(DropBoxManager.EXTRA_TAG) ?: return; if (tag !in tags) return; val at = i.getLongExtra(DropBoxManager.EXTRA_TIME, 0)
            sh.board.post { safe("fault") { val e = d.getNextEntry(tag, maxOf(last, at - 1)) ?: return@safe; last = e.timeMillis; val t = e.use { it.getText(4000) } ?: return@safe; val p = Regex("(?m)^Package: ([\\w.]+)").find(t)?.groupValues?.get(1) ?: Regex("(?m)^Process: ([\\w.]+)").find(t)?.groupValues?.get(1) ?: return@safe
                if (p == sh.packageName || p == "com.android.systemui" || !t.contains(Regex("(?m)^Foreground: Yes"))) return@safe; val go = sh.packageManager.getLaunchIntentForPackage(p) ?: return@safe
                note(6, "faults", "Apps", w(if (tag.endsWith("anr")) "{} did not answer and was closed" else "{} was closed by a fault", name(p)), "Tap to open it again.", go) } } } }, IntentFilter(DropBoxManager.ACTION_DROPBOX_ENTRY_ADDED), Context.RECEIVER_EXPORTED) }

    private fun note(id: Int, channel: String, kind: String, title: String, text: String, go: Intent?) { val m = get(NotificationManager::class.java); m.createNotificationChannel(NotificationChannel(channel, Rom.word(kind), NotificationManager.IMPORTANCE_HIGH).apply { setSound(null, null) })
        m.notify(id, Notification.Builder(sh, channel).setSmallIcon(android.R.drawable.stat_notify_error).setContentTitle(Rom.word(title)).setContentText(Rom.word(text)).setAutoCancel(true).setTimeoutAfter(120_000).apply { go?.let { setContentIntent(PendingIntent.getActivity(sh, id, it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)) } }.build()) }
}
