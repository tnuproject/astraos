package it.astraos.player

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Bundle
import android.util.Log
import org.json.JSONObject

/** What goes on in an app, for the lock screen and the quick settings: a song, with its buttons. */
object Live {
    private var s: MediaSession? = null; private var act = 0; private var said = ""; private var face = ""
    var title = ""; var sub = ""; var on = false; val token get() = s?.sessionToken
    fun show(j: JSONObject?) {
        if (j == null || j.optString("kind") !in setOf("music", "video", "film")) { s?.release(); s = null; said = ""; face = ""; on = false; Stay.want("live", false); return }
        act = j.optInt("act"); title = j.optString("title"); sub = j.optString("sub"); on = j.optBoolean("on"); val m = s ?: MediaSession(Hands.app, "app").also { x -> s = x; x.setCallback(object : MediaSession.Callback() { override fun onPlay() = does(0); override fun onPause() = does(0); override fun onSkipToNext() = does(1); override fun onSkipToPrevious() = does(2); override fun onStop() { if (on) does(0) } }, Hands.main); x.isActive = true }
        m.setPlaybackState(PlaybackState.Builder().setActions(PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS).setState(if (on) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED, (j.optDouble("at", 0.0) * 1000).toLong(), 1f).build())
        val k = "$title\n$sub\n${j.optString("image")}\n${j.optDouble("of", 0.0).toInt()}"; if (k != said) {
            said = k; val b = MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, title).putString(MediaMetadata.METADATA_KEY_ARTIST, sub).putLong(MediaMetadata.METADATA_KEY_DURATION, (j.optDouble("of", 0.0) * 1000).toLong()); m.setMetadata(b.build()); val f = j.optString("image")
            if (f.startsWith("/")) Hands.slow.execute { runCatching { BitmapFactory.decodeFile(f) }.getOrNull()?.let { p -> Hands.main.post { if (said == k) s?.setMetadata(b.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, p).build()) } } }
        }; Stay.want("live", on)
    }
    private fun does(n: Int) { Run.does { Engine.tell("act", "${act + n}") } }
}

/** For an app whose own program makes the sound: whoever else wants to be heard (a call, another player) is told apart here, and the app hears of it ("sound:off", "sound:on" when it may go on, "sound:stop"). */
object Heard {
    private val am = Hands.app.getSystemService(AudioManager::class.java); private var f: AudioFocusRequest? = null; private fun say(k: String) { Run.does { Engine.tell("news", "sound:$k") } }
    private val out = object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { say("stop") } }
    fun want(on: Boolean): Boolean {
        if (!on) { f?.let { am.abandonAudioFocusRequest(it); runCatching { Hands.app.unregisterReceiver(out) } }; f = null; return true }
        if (f != null) return true
        val r = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN).setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build()).setOnAudioFocusChangeListener({ k -> when (k) { AudioManager.AUDIOFOCUS_LOSS -> { want(false); say("stop") } AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> say("off"); AudioManager.AUDIOFOCUS_GAIN -> say("on") } }, Hands.main).build()
        if (am.requestAudioFocus(r) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return false
        f = r; Hands.app.registerReceiver(out, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), Context.RECEIVER_NOT_EXPORTED); return true
    }
}

/** Keeps the app going while it is heard, or hears: Android puts everything else to sleep that nobody looks at. */
class Stay : Service() {
    override fun onBind(i: Intent?) = null
    override fun onStartCommand(i: Intent?, f: Int, n: Int): Int {
        // (who only waits for messages says so in a channel of its own: astraOS does not show that one)
        val heard = "live" in all || "ear" in all; val c = if (heard) "live" else NEAR; val name = applicationInfo.loadLabel(packageManager)
        val m = getSystemService(NotificationManager::class.java); m.createNotificationChannel(NotificationChannel(c, name, if (heard) NotificationManager.IMPORTANCE_LOW else NotificationManager.IMPORTANCE_MIN))
        val b = Notification.Builder(this, c).setSmallIcon(android.R.drawable.ic_media_play).setContentTitle(if (heard) Live.title.ifEmpty { name } else name).setContentText(if (heard) Live.sub else "").setContentIntent(PendingIntent.getActivity(this, 0, Intent(this, Main::class.java), PendingIntent.FLAG_IMMUTABLE)); if (heard) Live.token?.let { b.style = Notification.MediaStyle().setMediaSession(it) }
        val k = (if ("live" in all) ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK else 0) or (if ("ear" in all) ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE else 0) or (if (NEAR in all) ServiceInfo.FOREGROUND_SERVICE_TYPE_REMOTE_MESSAGING else 0)
        runCatching { startForeground(if (heard) 1 else 2, b.build(), if (k == 0) ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK else k); if (!heard) m.cancel(1) }.onFailure { Log.w("Lyra", "stay: $it") }; if (all.isEmpty()) { stopForeground(STOP_FOREGROUND_REMOVE); stopSelf() }; return START_NOT_STICKY
    }
    companion object {
        const val NEAR = "near"; private val all = HashSet<String>()
        fun want(k: String, on: Boolean) { val c = Hands.app; val was = k in all; if (on) all.add(k) else all.remove(k); if (on == was) return; val i = Intent(c, Stay::class.java); runCatching { if (all.isEmpty()) c.stopService(i) else c.startForegroundService(i) }.onFailure { Log.w("Lyra", "stay: $it") } }
    }
}
