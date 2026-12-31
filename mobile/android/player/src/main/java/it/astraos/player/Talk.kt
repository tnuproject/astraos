package it.astraos.player

import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Person
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.telecom.Call
import android.telecom.CallAudioState
import android.telecom.CallScreeningService
import android.telecom.InCallService
import android.telecom.TelecomManager
import android.telecom.VideoProfile
import org.json.JSONObject

/** Asked by the phone before it rings. Who is not known does not make a sound; the call stands among those missed. */
class Sieve : CallScreeningService() { override fun onScreenCall(d: Call.Details) { val n = d.handle?.takeIf { it.scheme == "tel" }?.schemeSpecificPart ?: ""
    respondToCall(d, CallResponse.Builder().apply { if (d.callDirection == Call.Details.DIRECTION_INCOMING && Calls.strange(this@Sieve, n)) setSilenceCall(true) }.build()) } }

/** Calls, for the app that is the phone's own for them (it "opens" tel). The page is written in Lyra; here is only what goes on. */
class Talk : InCallService() {
    private val told = object : Call.Callback() { override fun onStateChanged(c: Call, s: Int) = news(); override fun onDetailsChanged(c: Call, d: Call.Details) = news() }
    override fun onCallAdded(c: Call) { Hands.app = applicationContext; here = this; c.registerCallback(told, Hands.main); if (c.details.callDirection == Call.Details.DIRECTION_INCOMING) rings(c) else open(this); near(true); news() }
    override fun onCallRemoved(c: Call) { c.unregisterCallback(told); if (calls.isEmpty()) { here = null; near(false); Run.seen?.over() }; news() }
    @Deprecated("since Android 14 there are end points, which say the same") override fun onCallAudioStateChanged(s: CallAudioState?) { near(s?.route != CallAudioState.ROUTE_SPEAKER); news() }
    override fun onSilenceRinger() {}
    private fun news() { val c = now(); if (c?.details?.state != Call.STATE_RINGING) getSystemService(NotificationManager::class.java).cancel(5); if (Run.seen != null) Run.does { Engine.tell("news", "calls") } }
    /** The screen goes dark at the ear. */
    private var dark: PowerManager.WakeLock? = null
    private fun near(on: Boolean) { val p = getSystemService(PowerManager::class.java); if (on && dark == null && p.isWakeLockLevelSupported(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK)) dark = p.newWakeLock(PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK, "astra:ear").also { it.acquire(4 * 3600_000L) } else if (!on) { dark?.let { if (it.isHeld) it.release(PowerManager.RELEASE_FLAG_WAIT_FOR_NO_PROXIMITY) }; dark = null } }
    /** Somebody calls: over everything when nobody uses the phone, else as a notice with two buttons. */
    private fun rings(c: Call) { if (Calls.strange(this, number(c))) return
        val m = getSystemService(NotificationManager::class.java); m.createNotificationChannel(NotificationChannel("calls", applicationInfo.loadLabel(packageManager), NotificationManager.IMPORTANCE_HIGH).apply { setSound(null, null) })
        val to = PendingIntent.getActivity(this, 5, page(this), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE); val who = Person.Builder().setName(name(c).ifEmpty { number(c) }.ifEmpty { Engine.word("Unknown number") }).setImportant(true).build()
        fun act(w: String): PendingIntent { return PendingIntent.getBroadcast(this, w.hashCode(), Intent(this, Bell::class.java).setAction("talk:$w"), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE) }
        m.notify(5, Notification.Builder(this, "calls").setSmallIcon(android.R.drawable.sym_call_incoming).setContentTitle(who.name).setContentText(Engine.word("Incoming call")).setCategory(Notification.CATEGORY_CALL).setOngoing(true).setContentIntent(to).setFullScreenIntent(to, true).setStyle(Notification.CallStyle.forIncomingCall(who, act("decline"), act("answer"))).build())
        if (getSystemService(KeyguardManager::class.java).isKeyguardLocked || !getSystemService(PowerManager::class.java).isInteractive) open(this)
    }

    companion object {
        private var here: Talk? = null
        private fun page(c: Context) = Intent(c, Main::class.java).setAction("talk").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        private fun open(c: Context) = c.startActivity(page(c))
        private fun number(c: Call) = c.details.handle?.takeIf { it.scheme == "tel" }?.schemeSpecificPart ?: ""
        private fun name(c: Call) = c.details.contactDisplayName ?: c.details.callerDisplayName ?: ""
        /** The one that matters: first who rings, then who is spoken with. */
        private fun now(): Call? { val l = here?.calls?.filter { it.parent == null && it.details.state !in setOf(Call.STATE_DISCONNECTED, Call.STATE_DISCONNECTING) } ?: return null; return l.find { it.details.state == Call.STATE_RINGING } ?: l.find { it.details.state != Call.STATE_HOLDING } ?: l.firstOrNull() }
        /** As the phone near a computer says it: { id, phones, call: { number, name, state, out, since }, mute }, and what only the phone itself has. */
        @Suppress("DEPRECATION")
        fun look(app: Context): JSONObject {
            val o = JSONObject().put("id", "here").put("phones", org.json.JSONArray().put(JSONObject().put("id", "here").put("name", Build.MODEL))); said?.let { o.put("said", it); said = null }; val c = now() ?: return o; val s = here?.callAudioState; val st = c.details.state
            return o.put("mute", s?.isMuted == true).put("loud", s?.route == CallAudioState.ROUTE_SPEAKER).put("bluetooth", s?.route == CallAudioState.ROUTE_BLUETOOTH).put("ears", (s?.supportedRouteMask ?: 0) and CallAudioState.ROUTE_BLUETOOTH != 0)
                .put("held", st == Call.STATE_HOLDING).put("holds", c.details.can(Call.Details.CAPABILITY_HOLD)).put("others", (here?.calls?.count { it.parent == null } ?: 1) - 1).put("joins", c.conferenceableCalls.isNotEmpty() || c.details.can(Call.Details.CAPABILITY_MERGE_CONFERENCE))
                .put("call", JSONObject().put("number", number(c)).put("name", name(c)).put("state", if (st == Call.STATE_ACTIVE || st == Call.STATE_HOLDING) "on" else "ring").put("out", c.details.callDirection == Call.Details.DIRECTION_OUTGOING).put("since", c.details.connectTimeMillis))
        }
        /** What the operator answered to a code ("*123#"): read once by the page. */
        private var said: JSONObject? = null
        /** A code for the operator is no call: its answer comes back as words. False where the phone may not. */
        private fun code(app: Context, n: String): Boolean = try {
            fun tell(ok: Boolean, s: String) { said = JSONObject().put("ok", ok).put("code", n).put("text", s); Run.does { Engine.tell("news", "calls") } }
            app.getSystemService(android.telephony.TelephonyManager::class.java).sendUssdRequest(n, object : android.telephony.TelephonyManager.UssdResponseCallback() {
                override fun onReceiveUssdResponse(t: android.telephony.TelephonyManager, q: String, r: CharSequence) = tell(true, r.toString().trim())
                override fun onReceiveUssdResponseFailed(t: android.telephony.TelephonyManager, q: String, why: Int) = tell(false, "")
            }, Hands.main); true
        } catch (e: Exception) { false }
        /** On the main thread. */
        @Suppress("DEPRECATION")
        fun say(app: Context, what: String, w: JSONObject) {
            val t = here; val c = now(); when (what) {
                "dial" -> { val n = w.getString("number"); if (n == "*#06#") { app.startActivity(Intent(android.provider.Settings.ACTION_DEVICE_INFO_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); return }; if (!w.optBoolean("plain") && n.matches(Regex("[*#][0-9*#]*#")) && code(app, n)) return
                    try { app.getSystemService(TelecomManager::class.java).placeCall(Uri.fromParts("tel", n, null), null) } catch (e: SecurityException) { app.startActivity(Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", n, null)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
                "answer" -> { c?.answer(VideoProfile.STATE_AUDIO_ONLY); if (t != null) open(t) }
                "decline" -> c?.reject(Call.REJECT_REASON_DECLINED)
                "hangup" -> c?.disconnect()
                "mute" -> t?.setMuted(w.optBoolean("on"))
                "loud" -> t?.setAudioRoute(if (w.optBoolean("on")) CallAudioState.ROUTE_SPEAKER else CallAudioState.ROUTE_WIRED_OR_EARPIECE)
                "bluetooth" -> t?.setAudioRoute(if (w.optBoolean("on")) CallAudioState.ROUTE_BLUETOOTH else CallAudioState.ROUTE_WIRED_OR_EARPIECE)
                "hold" -> if (w.optBoolean("on")) c?.hold() else c?.unhold()
                "swap" -> t?.calls?.find { it.details.state == Call.STATE_HOLDING }?.unhold()
                "join" -> c?.let { x -> val o = x.conferenceableCalls.firstOrNull(); if (o != null) x.conference(o) else x.mergeConference() }
                "tone" -> c?.let { x -> w.optString("key").firstOrNull()?.let { k -> x.playDtmfTone(k); Hands.main.postDelayed({ x.stopDtmfTone() }, 160) } }
            }
        }
    }
}
