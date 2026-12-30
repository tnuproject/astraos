package it.astraos.my

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import androidx.core.content.ContextCompat
import org.json.JSONObject
import java.io.InputStream

/** The messages of the phone's number (SMS), for one's computer. MyAstra has none of them: MeChat does, and is asked at its door (Door.kt there). */
object Texts {
    private val NAME = if (Hub.app.packageName.endsWith(".trial")) "it.astraos.mechat.trial" else "it.astraos.mechat"
    private val door = Uri.parse("content://$NAME.door"); private var ear: BroadcastReceiver? = null; @Volatile private var on = false
    /** Is it there, made by us, and the app for the messages? */
    fun can(): Boolean { on = Hub.app.packageManager.checkSignatures(Hub.app.packageName, NAME) == PackageManager.SIGNATURE_MATCH && call("on")?.getBoolean("on") == true; if (on) listen(); return on }
    private fun call(what: String, with: String? = null): Bundle? = runCatching { Hub.app.contentResolver.call(door, what, with, null) }.getOrNull()
    @Synchronized private fun listen() { if (ear != null) return; ear = object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { val id = i.getStringExtra("id").orEmpty(); if (Phone.there && Hub.flag("sms")) Hub.work.execute { came(id) } } }; ContextCompat.registerReceiver(Hub.app, ear, IntentFilter("it.astraos.mechat.KNOCK"), ContextCompat.RECEIVER_EXPORTED) }
    fun ask(what: String, with: JSONObject): JSONObject = call("act", JSONObject().put("what", what).put("with", with).toString())?.getString("with")?.let { JSONObject(it) } ?: JSONObject().put("ok", false).put("with", "The phone is not responding")
    /** A message came, or one changed: the computers get it at once. */
    private fun came(id: String) { val m = if (id.isEmpty()) null else ask("one", JSONObject().put("id", id)).takeIf { it.optBoolean("ok") }?.optJSONObject("with"); Phone.all("sms") { JSONObject().apply { if (m != null) put("msg", JSONObject(m.toString())) } } }
    fun file(id: String, n: Int): Pair<InputStream, Long>? = runCatching { val f = Hub.app.contentResolver.openAssetFileDescriptor(Uri.withAppendedPath(door, "$id/$n"), "r") ?: return null; f.createInputStream() to f.length }.getOrNull()
}
