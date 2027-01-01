package it.astraos.mechat

import android.content.ContentProvider
import android.content.ContentValues
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.os.Process
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileNotFoundException

/**
 * The messages of the phone's number on one's computer: MyAstra has the line to it, and asks here what the computer asks. Nobody
 * else comes in: only an app with one of these names that is signed with the same key as this one.
 */
class Door : ContentProvider() {
    private fun ours(): Boolean { val c = context ?: return false; val id = Binder.getCallingUid(); val p = c.packageManager; val who = callingPackage ?: return false; if (who !in WHO) return false; if (p.checkSignatures(id, Process.myUid()) == android.content.pm.PackageManager.SIGNATURE_MATCH) return true
        // (on astraOS for phones it is a part of the system, and has the system's signature)
        return runCatching { p.getApplicationInfo(who, 0).flags and android.content.pm.ApplicationInfo.FLAG_SYSTEM != 0 }.getOrDefault(false) }
    override fun onCreate() = true
    /** "on": can it be used? "act": a question as in Sms.act, and its answer {ok, with}. */
    override fun call(method: String, arg: String?, extras: Bundle?): Bundle? { if (!ours()) throw SecurityException("this door is for MyAstra"); val who = Binder.clearCallingIdentity(); try { Hub.start(context!!); Sms.look(); return Bundle().apply { when (method) {
        "on" -> putBoolean("on", Sms.now())
        "act" -> putString("with", (runCatching { if (!Sms.now()) throw Oops("MeChat is not the app for the messages of this phone"); val v = JSONObject(arg.orEmpty()); obj("ok" to true, "with" to answer(v.s("what"), v.optJSONObject("with") ?: JSONObject())) }.getOrElse { Hub.warn("door", it); obj("ok" to false, "with" to if (it is Oops) it.message else "Something went wrong here") }).toString()) } } } finally { Binder.restoreCallingIdentity(who) } }
    private fun answer(what: String, w: JSONObject): Any? = when (what) {
        "chat.list" -> { val (l, p) = Sms.list(); obj("chats" to l.filter { it.s("state") == "in" }.take(400), "people" to JSONObject().apply { for ((k, v) in p) put(k, obj("id" to k, "name" to v.name, "tel" to v.v.s("tel"), "known" to v.v.optBoolean("known"))) }) }
        "chat.open" -> { val v = Sms.act(what, w.put("most", w.optInt("most", 60).coerceIn(1, 100))) as JSONObject; val l = v.l("list"); var room = 250_000; for (m in l.reversed()) room = slim(m, room); v.put("list", JSONArray(l)) }
        "one" -> Sms.one(w.s("id"))?.also { slim(it, 60_000) }
        "chat.send" -> Sms.act(what, obj("chat" to w.s("chat"), "body" to w.optJSONObject("body")))
        "chat.search" -> Sms.search(w.s("q"))
        "chat.new", "chat.seen", "chat.own", "chat.turn", "chat.retry", "chat.drop" -> Sms.act(what, w)
        else -> error("unknown: $what") }
    /** Where a file lies here is of no use there: a small picture goes along, as long as there is room. */
    private fun slim(m: JSONObject, room: Int): Int { var left = room; for (f in m.l("files")) { val p = f.s("thumb").ifEmpty { if (f.s("kind").startsWith("image/")) f.s("path") else "" }; f.remove("path"); f.remove("thumb"); if (p.isEmpty() || left < 4000) continue; val b = decode(p, 240) ?: continue; val z = 240f / maxOf(b.width, b.height); val s = if (z < 1) android.graphics.Bitmap.createScaledBitmap(b, maxOf(1, (b.width * z).toInt()), maxOf(1, (b.height * z).toInt()), true) else b; val o = java.io.ByteArrayOutputStream(); s.compress(android.graphics.Bitmap.CompressFormat.JPEG, 60, o); if (o.size() * 4 / 3 < left) { f.put("thumb", android.util.Base64.encodeToString(o.toByteArray(), android.util.Base64.NO_WRAP)); left -= o.size() * 4 / 3 } }; return left }
    /** content://…/m12/0: a file of a message, to be read. */
    override fun openFile(u: Uri, mode: String): ParcelFileDescriptor { if (!ours() || mode != "r") throw FileNotFoundException(); val who = Binder.clearCallingIdentity(); try { Hub.start(context!!); val p = u.pathSegments; val f = p.getOrNull(0)?.takeIf { it.matches(Regex("m[0-9]{1,12}")) }?.let { Sms.one(it) }?.l("files")?.getOrNull(p.getOrNull(1)?.toIntOrNull() ?: 0)?.s("path").orEmpty(); if (f.isEmpty()) throw FileNotFoundException(); return ParcelFileDescriptor.open(File(f), ParcelFileDescriptor.MODE_READ_ONLY) } finally { Binder.restoreCallingIdentity(who) } }
    override fun query(u: Uri, p: Array<String>?, s: String?, a: Array<String>?, o: String?) = null
    override fun getType(u: Uri) = null
    override fun insert(u: Uri, v: ContentValues?) = null
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
    companion object { private val WHO = setOf("it.astraos.my", "it.astraos.beside", "it.astraos.my.trial")
        /** Something is different: MyAstra is told, and nobody else. Which message it is goes along, nothing of what it says. */
        fun knock(id: String = "") { if (BuildConfig.FULL) for (n in WHO) runCatching { Hub.app.sendBroadcast(android.content.Intent("it.astraos.mechat.KNOCK").setPackage(n).putExtra("id", id)) } } }
}
