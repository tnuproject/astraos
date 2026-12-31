package it.astraos.mechat

import android.app.PendingIntent
import android.app.Service
import android.content.*
import android.content.pm.PackageManager
import android.database.ContentObserver
import android.database.Cursor
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.os.IBinder
import android.provider.BlockedNumberContract.BlockedNumbers
import android.provider.ContactsContract
import android.provider.Telephony
import android.telephony.PhoneNumberUtils
import android.telephony.SmsManager
import android.telephony.SmsMessage
import android.telephony.SubscriptionManager
import android.telephony.TelephonyManager
import androidx.compose.runtime.*
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * What goes by the phone's own number, SMS and MMS: a second engine beside the first one, with the same questions and answers, so
 * that the pages need not know. Conversations are "sms:" and the thread of Android, people are "tel:" and the number. All of it
 * stays where Android has it: another app that is chosen for messages finds everything.
 */
object Sms {
    const val HEAD = "sms:"; const val TEL = "tel:"
    /** What can be added to a message of this kind: photos, camera, film, a contact, a place. */ val CAN = setOf(0, 1, 2, 10, 11)
    fun its(c: String) = c.startsWith(HEAD)
    private val r get() = Hub.app.contentResolver
    /** MeChat is the app for the messages of this phone: only then Android gives them to it. */
    var on by mutableStateOf(false); private set
    val can by lazy { BuildConfig.FULL && Hub.app.packageManager.hasSystemFeature(PackageManager.FEATURE_TELEPHONY) }
    private var watch: ContentObserver? = null
    fun now() = can && runCatching { Telephony.Sms.getDefaultSmsPackage(Hub.app) == Hub.app.packageName }.getOrDefault(false)
    fun look() { val n = now(); val new = n != on
        synchronized(this) { if (n && watch == null) { watch = object : ContentObserver(null) { override fun onChange(self: Boolean) { Hub.refresh(); Door.knock() } }.also { r.registerContentObserver(Uri.parse("content://mms-sms/"), true, it) } } else if (!n) { watch?.let { r.unregisterContentObserver(it) }; watch = null } }
        if (new) Door.knock(); if (new) Hub.ui { on = n; if (!n && Hub.talk?.let { its(it.id) } == true) Hub.shut(); Hub.refresh() } }

    // ---- asking Android
    private inline fun each(u: Uri, cols: Array<String>, where: String? = null, with: Array<String>? = null, sort: String? = null, f: (Cursor) -> Boolean) { r.query(u, cols, where, with, sort)?.use { c -> while (c.moveToNext()) if (!f(c)) break } }
    private val THREADS = Uri.parse("content://mms-sms/conversations?simple=true"); private val ONE = Uri.parse("content://mms-sms/conversations"); private val MMS = Uri.parse("content://mms")
    private val numbers = HashMap<Long, String>()
    /** The numbers of a thread: Android keeps them in a list of their own. */
    private fun numbers(ids: String): List<String> { val l = ids.split(' ').mapNotNull { it.toLongOrNull() }; synchronized(numbers) { if (l.any { it !in numbers }) each(Uri.parse("content://mms-sms/canonical-addresses"), arrayOf("_id", "address")) { numbers[it.getLong(0)] = it.getString(1).orEmpty(); true }; return l.map { numbers[it].orEmpty() }.filter { it.isNotEmpty() } } }
    /** Threads that were made a moment ago have nothing in them yet, but one is there. */ private val fresh = HashSet<Long>()
    private class Row(val id: Long, val date: Long, val count: Int, val to: List<String>, val said: String)
    private fun rows(only: Long = 0): List<Row> { val o = ArrayList<Row>(); each(THREADS, arrayOf("_id", "date", "message_count", "recipient_ids", "snippet", "snippet_cs"), if (only > 0) "_id=$only" else null, null, "date DESC") { c -> val s = c.getString(4).orEmpty(); o.add(Row(c.getLong(0), c.getLong(1), c.getInt(2), numbers(c.getString(3).orEmpty()), if (c.getInt(5) == 0) s else String(s.toByteArray(Charsets.ISO_8859_1)))); true }; return o }
    private fun own(): JSONObject = runCatching { JSONObject(Hub.prefs.getString("sms own", "{}")!!) }.getOrDefault(JSONObject())
    private fun room(x: Row, own: JSONObject, unread: Map<Long, Int>): JSONObject { val o = own.optJSONObject("${x.id}") ?: JSONObject()
        return obj("id" to HEAD + x.id, "group" to (x.to.size > 1), "state" to if (o.optBoolean("no")) "no" else "in", "made" to x.date / 1000, "own" to o, "unread" to (unread[x.id] ?: 0), "people" to x.to.map { obj("id" to TEL + it) }, "last" to if (x.count < 1) null else obj("id" to "last", "t" to if (x.said.isEmpty()) kind(x.id, x.date) else "text", "text" to x.said.ifEmpty { words(x.id, x.date) }, "who" to TEL + x.to.firstOrNull().orEmpty(), "time" to x.date / 1000, "seq" to x.date)) }
    /** Android's list has no words for a message with parts and without a subject: what the newest one of the thread says, or that it is a picture. */
    private val parts = HashMap<Long, Triple<Long, String, String>>()
    private fun newest(t: Long, at: Long): Triple<Long, String, String> { synchronized(parts) { parts[t]?.takeIf { it.first == at }?.let { return it } }; var o = Triple(at, "pic", "")
        runCatching { each(MMS, arrayOf("_id"), "thread_id=$t", null, "date DESC") { c -> var text = ""; var kind = ""
            each(Uri.parse("content://mms/${c.getLong(0)}/part"), arrayOf("ct", "text")) { p -> val k = p.getString(0).orEmpty().lowercase(); if (k == "text/plain") text = text.ifEmpty { p.getString(1).orEmpty().trim() } else if (k.startsWith("image/") || k.startsWith("video/")) kind = "pic" else if (k != "application/smil" && kind.isEmpty()) kind = "file"; true }
            o = Triple(at, if (kind.isEmpty() && text.isNotEmpty()) "text" else kind.ifEmpty { "pic" }, text); false } }.onFailure { Hub.warn("newest", it) }
        synchronized(parts) { parts[t] = o }; return o }
    private fun kind(t: Long, at: Long) = newest(t, at).second
    private fun words(t: Long, at: Long) = newest(t, at).third
    private fun unread(): Map<Long, Int> { val n = HashMap<Long, Int>(); each(Telephony.Sms.CONTENT_URI, arrayOf("thread_id"), "read=0 AND type=1") { val t = it.getLong(0); n[t] = (n[t] ?: 0) + 1; true }; each(MMS, arrayOf("thread_id"), "read=0 AND msg_box=1") { val t = it.getLong(0); n[t] = (n[t] ?: 0) + 1; true }; return n }
    /** Everything for the list: the conversations, and who is in them. */
    fun list(): Pair<List<JSONObject>, Map<String, Person>> { if (!now()) return emptyList<JSONObject>() to emptyMap(); return runCatching { val o = own(); val n = unread(); val l = rows().filter { it.to.isNotEmpty() && (it.count > 0 || it.id in fresh) }; l.map { room(it, o, n) } to l.flatMap { it.to }.distinct().associate { TEL + it to who(it) } }.onFailure { Hub.warn("sms", it) }.getOrDefault(emptyList<JSONObject>() to emptyMap()) }
    private fun thread(c: String) = c.removePrefix(HEAD).toLongOrNull() ?: throw Oops("This conversation is not here")
    private fun row(t: Long) = rows(t).firstOrNull() ?: throw Oops("This conversation is not here")

    // ---- who it is, from the contacts
    private val known = HashMap<String, Person>()
    fun forget() = synchronized(known) { known.clear() }
    fun number(s: String): String = PhoneNumberUtils.formatNumber(s, runCatching { Hub.app.getSystemService(TelephonyManager::class.java).networkCountryIso.uppercase().ifEmpty { null } }.getOrNull() ?: java.util.Locale.getDefault().country)?.ifEmpty { null } ?: s
    private fun who(n: String): Person { synchronized(known) { known[n]?.let { return it } }; var name = ""; var face = ""
        if (may(android.Manifest.permission.READ_CONTACTS) && n.any { it.isDigit() }) runCatching { each(Uri.withAppendedPath(ContactsContract.PhoneLookup.CONTENT_FILTER_URI, Uri.encode(n)), arrayOf(ContactsContract.PhoneLookup.DISPLAY_NAME, ContactsContract.PhoneLookup.PHOTO_THUMBNAIL_URI)) { c -> name = c.getString(0).orEmpty(); c.getString(1)?.let { p -> val x = File(Hub.app.cacheDir, "faces/" + Integer.toHexString(p.hashCode())); x.parentFile!!.mkdirs(); if (!x.exists()) r.openInputStream(Uri.parse(p))?.use { i -> x.outputStream().use { i.copyTo(it) } }; if (x.length() > 0) face = x.path }; false } }.onFailure { Hub.warn("who", it) }
        return Person(obj("id" to TEL + n, "name" to name.ifEmpty { number(n) }, "face" to face, "tel" to n, "known" to name.isNotEmpty())).also { synchronized(known) { known[n] = it } } }

    /** Contacts with a number, by a part of the name or of the number: number and name. */
    fun find(q: String): List<Pair<String, String>> { if (q.length < 2 || !may(android.Manifest.permission.READ_CONTACTS)) return emptyList(); val o = LinkedHashMap<String, String>(); runCatching { each(Uri.withAppendedPath(ContactsContract.CommonDataKinds.Phone.CONTENT_FILTER_URI, Uri.encode(q)), arrayOf(ContactsContract.CommonDataKinds.Phone.NUMBER, ContactsContract.CommonDataKinds.Phone.NORMALIZED_NUMBER, ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME)) { c -> val n = c.getString(1)?.ifEmpty { null } ?: PhoneNumberUtils.stripSeparators(c.getString(0).orEmpty()); if (n.isNotEmpty() && n !in o) o[n] = c.getString(2).orEmpty(); o.size < 40 } }.onFailure { Hub.warn("find", it) }; return o.toList() }
    /** Somebody who is about to be written to has a name and a face at once. */
    fun meet(n: String) = Hub.work.execute { val p = who(n); Hub.ui { Hub.met(p) } }

    // ---- one message, as the pages want it
    private val COLS = arrayOf("_id", "address", "date", "type", "body", "status", "thread_id")
    private fun sms(c: Cursor): JSONObject { val type = c.getInt(3); val mine = type != Telephony.Sms.MESSAGE_TYPE_INBOX; val date = c.getLong(2); val waits = type == Telephony.Sms.MESSAGE_TYPE_OUTBOX || type == Telephony.Sms.MESSAGE_TYPE_QUEUED
        return obj("id" to "s" + c.getLong(0), "chat" to HEAD + c.getLong(6), "t" to "text", "who" to if (mine) Hub.mine else TEL + c.getString(1).orEmpty(), "mine" to mine, "text" to c.getString(4).orEmpty(), "time" to date / 1000, "seq" to if (waits) 0 else date, "state" to when { waits -> "sending"; type == Telephony.Sms.MESSAGE_TYPE_FAILED -> "failed"; mine && c.getInt(5) == Telephony.Sms.STATUS_COMPLETE -> "delivered"; else -> "" }) }
    private val MCOLS = arrayOf("_id", "date", "msg_box", "m_type", "sub", "sub_cs", "thread_id")
    private fun mms(c: Cursor): JSONObject { val id = c.getLong(0); val box = c.getInt(2); val mine = box != Telephony.Mms.MESSAGE_BOX_INBOX; val date = c.getLong(1); val chat = HEAD + c.getLong(6); val o = obj("id" to "m$id", "chat" to chat, "mine" to mine, "time" to date, "seq" to if (box == Telephony.Mms.MESSAGE_BOX_OUTBOX) 0 else date * 1000, "state" to when (box) { Telephony.Mms.MESSAGE_BOX_OUTBOX -> "sending"; Telephony.Mms.MESSAGE_BOX_FAILED -> "failed"; else -> "" }); var from = ""
        if (!mine) each(Uri.parse("content://mms/$id/addr"), arrayOf("address"), "type=137") { from = it.getString(0).orEmpty(); false }; o.put("who", if (mine) Hub.mine else TEL + from)
        // (it is still in the network)
        if (c.getInt(3) == 130) return o.put("t", "text").put("text", t("A message with pictures is waiting. Hold it to fetch it.")).put("state", "waits")
        val subject = c.getString(4).orEmpty().let { if (c.getInt(5) == 0) it else String(it.toByteArray(Charsets.ISO_8859_1)) }; val text = ArrayList<String>(); if (subject.isNotBlank()) text.add(subject); val files = ArrayList<JSONObject>()
        each(Uri.parse("content://mms/$id/part"), arrayOf("_id", "ct", "name", "cl", "text")) { p -> val u = Uri.parse("content://mms/part/${p.getLong(0)}"); val kind = p.getString(1).orEmpty().lowercase()
            if (kind == "application/smil") Unit else if (kind == "text/plain") (p.getString(4) ?: runCatching { r.openInputStream(u)?.use { String(it.readBytes()) } }.getOrNull())?.takeIf { it.isNotBlank() }?.let { text.add(it) }
            else { val ext = android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(kind) ?: "bin"; var n = (p.getString(2) ?: p.getString(3)).orEmpty().substringAfterLast('/').filter { it.isLetterOrDigit() || it in "._- " }.trimStart('.').takeLast(60).ifEmpty { "file" }; if (!n.contains('.')) n += ".$ext"; val f = File(Hub.app.cacheDir, "mms/$id-${p.getLong(0)}/$n")
                if (!f.exists()) runCatching { f.parentFile!!.mkdirs(); r.openInputStream(u)?.use { i -> f.outputStream().use { i.copyTo(it) } } }.onFailure { Hub.warn("part", it); f.delete() }; val x = obj("name" to n, "kind" to kind, "size" to f.length(), "path" to if (f.exists()) f.path else null)
                if (kind.startsWith("image/")) { val b = BitmapFactory.Options().apply { inJustDecodeBounds = true }; BitmapFactory.decodeFile(f.path, b); if (b.outWidth > 0) x.put("w", b.outWidth).put("h", b.outHeight) } else if (kind.startsWith("video/") && f.exists()) { val v = look(f, kind); x.put("secs", v.secs); if (v.still.isNotEmpty()) { x.put("thumb", v.still); val b = BitmapFactory.Options().apply { inJustDecodeBounds = true }; BitmapFactory.decodeFile(v.still, b); x.put("w", b.outWidth).put("h", b.outHeight) } }
                files.add(x) }; true }
        return o.put("t", if (files.isEmpty()) "text" else if (files.all { it.s("kind").let { k -> k.startsWith("image/") || k.startsWith("video/") } }) "pic" else "file").put("text", text.joinToString("\n")).apply { if (files.isNotEmpty()) put("files", JSONArray(files)) } }
    fun one(id: String): JSONObject? { var o: JSONObject? = null; val n = id.drop(1).toLongOrNull() ?: return null; if (id[0] == 's') each(Telephony.Sms.CONTENT_URI, COLS, "_id=$n") { o = sms(it); false } else each(MMS, MCOLS, "_id=$n") { o = mms(it); false }; return o }
    /** It is said to the page as the first engine would say it. */
    private fun tell(id: String) { Door.knock(id); val m = one(id) ?: return; Hub.hear(obj("ev" to "chat", "do" to "word", "chat" to m.s("chat"), "msg" to m)) }

    // ---- questions and answers
    fun takes(what: String, w: JSONObject) = its(w.s("chat")) || what == "chat.new" && w.strings("with").any { it.startsWith(TEL) }
    fun act(what: String, w: JSONObject): Any? { val c = w.s("chat"); return when (what) {
        "chat.new" -> { val l = w.strings("with"); if (l.any { !it.startsWith(TEL) }) throw Oops("Phone numbers and people with an astraID cannot be in one conversation."); begin(l.map { it.removePrefix(TEL) }) }
        "chat.open" -> open(thread(c), w)
        "chat.send" -> send(thread(c), w.optJSONObject("body") ?: JSONObject(), w.optJSONArray("files")?.let { a -> (0 until a.length()).map { i -> a.optJSONObject(i)?.s("path") ?: a.optString(i) } }.orEmpty())
        "chat.retry" -> again(w.s("id")); "chat.drop" -> { val id = w.s("id"); r.delete(at(id), null, null); Hub.refresh(); true }
        "chat.seen" -> { val t = thread(c); val v = ContentValues().apply { put("read", 1); put("seen", 1) }; r.update(Telephony.Sms.CONTENT_URI, v, "thread_id=$t AND read=0", null); r.update(MMS, v, "thread_id=$t AND read=0", null); Hub.ui { Notes.gone(c) }; Hub.refresh(); true }
        "chat.own" -> { set(thread(c), w.optJSONObject("with") ?: JSONObject()); Hub.refresh(); true }
        "chat.turn" -> { val t = thread(c); when (w.s("to")) { "out" -> { r.delete(ContentUris.withAppendedId(ONE, t), null, null); set(t, null); fresh.remove(t) }; "no" -> { for (n in row(t).to) r.insert(BlockedNumbers.CONTENT_URI, ContentValues().apply { put(BlockedNumbers.COLUMN_ORIGINAL_NUMBER, n) }); set(t, obj("no" to true)) }; else -> { for (n in row(t).to) android.provider.BlockedNumberContract.unblock(Hub.app, n); set(t, obj("no" to false)) } }; Hub.ui { Notes.gone(c) }; true }
        "chat.search" -> search(w.s("q"), thread(c)); "chat.things" -> { val o = JSONArray(); each(MMS, MCOLS, "thread_id=${thread(c)} AND m_type<>130", null, "date DESC") { x -> val m = mms(x); if (m.has("files")) o.put(m); o.length() < 60 }; o }
        "chat.fetch" -> one(w.s("id"))?.l("files")?.getOrNull(w.optInt("n"))?.s("path")?.ifEmpty { null } ?: throw Oops("This file is not here any more")
        else -> true } }
    private fun at(id: String): Uri = ContentUris.withAppendedId(if (id.startsWith("s")) Telephony.Sms.CONTENT_URI else MMS, id.drop(1).toLong())
    @Synchronized private fun set(t: Long, w: JSONObject?) { val o = own(); if (w == null) o.remove("$t") else { val x = o.optJSONObject("$t") ?: JSONObject(); for (k in w.keys()) x.put(k, w.get(k)); o.put("$t", x) }; Hub.prefs.edit().putString("sms own", o.toString()).apply() }
    fun begin(l: List<String>): String { val t = Telephony.Threads.getOrCreateThreadId(Hub.app, l.map { n -> if (n.any { it.isLetter() }) n else PhoneNumberUtils.stripSeparators(n) }.toSet()); synchronized(fresh) { fresh.add(t) }; return HEAD + t }
    fun search(q: String, only: Long = 0): JSONArray { val o = JSONArray(); if (!now() || q.isBlank()) return o; each(Telephony.Sms.CONTENT_URI, COLS, "body LIKE ? ESCAPE '\\'" + if (only > 0) " AND thread_id=$only" else "", arrayOf("%" + q.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%"), "date DESC") { o.put(sms(it)); o.length() < 60 }; return o }
    /** So many messages before another one (or the last ones), the oldest first. */
    private fun open(t: Long, w: JSONObject): JSONObject { val most = w.optInt("most", 80); var till = Long.MAX_VALUE; var from = 0L; val when_ = { id: String -> one(id)?.let { if (id[0] == 's') it.optLong("time") * 1000 + 999 else it.optLong("time") * 1000 } ?: Long.MAX_VALUE }
        val b = w.s("before"); if (b.isNotEmpty()) till = when_(b); val near = w.s("to"); if (near.isNotEmpty()) { val d = when_(near); if (d < Long.MAX_VALUE) { var n = 0; from = d; each(Telephony.Sms.CONTENT_URI, arrayOf("date"), "thread_id=$t AND date<$d", null, "date DESC") { from = it.getLong(0); ++n < 20 } } }
        val l = ArrayList<Pair<Long, JSONObject>>(); val lim = if (from > 0) 3000 else most; val low = if (from > 0) " AND date>=$from" else ""; val lowm = if (from > 0) " AND date>=${from / 1000}" else ""; val top = if (till < Long.MAX_VALUE) " AND date<=$till" else ""; val topm = if (till < Long.MAX_VALUE) " AND date<=${till / 1000}" else ""; var n = 0; var more = false
        each(Telephony.Sms.CONTENT_URI, COLS, "thread_id=$t AND type<>3$low$top", null, "date DESC, _id DESC") { if (n++ >= lim) { more = true; false } else { l.add(it.getLong(2) to sms(it)); true } }; n = 0
        val floor = if (more) l.last().first / 1000 else 0; each(MMS, MCOLS, "thread_id=$t AND msg_box<>3 AND m_type IN (128,130,132)$lowm$topm AND date>=$floor", null, "date DESC, _id DESC") { if (n++ >= lim) { more = true; false } else { l.add(it.getLong(1) * 1000 + 500 to mms(it)); true } }
        val s = l.filter { it.second.s("id") != b }.sortedBy { it.first }.let { if (from > 0) it else { if (it.size > most) more = true; it.takeLast(most) } }
        return obj("list" to s.map { it.second }, "more" to (more || from > 0), "room" to room(row(t), own(), unread())) }

    // ---- out
    /** The cards that are in the phone, when we may know it: {id, name}. */
    fun cards(): List<Pair<Int, String>> = runCatching { @android.annotation.SuppressLint("MissingPermission") val l = Hub.app.getSystemService(SubscriptionManager::class.java).activeSubscriptionInfoList; l.orEmpty().map { it.subscriptionId to it.displayName.toString().ifEmpty { "SIM ${it.simSlotIndex + 1}" } } }.getOrDefault(emptyList())
    /** With which card: the one that was chosen, the one they wrote to last, or the one of the settings. */
    fun card(t: Long): Int { val l = cards().map { it.first }; own().optJSONObject("$t")?.optInt("card", -1)?.takeIf { it in l }?.let { return it }; if (l.size > 1) { var last = -1; each(Telephony.Sms.CONTENT_URI, arrayOf("sub_id"), "thread_id=$t AND type=1", null, "date DESC") { last = it.getInt(0); false }; if (last in l) return last }; val d = SmsManager.getDefaultSmsSubscriptionId(); return if (d in l || l.isEmpty()) d else l[0] }
    @Suppress("DEPRECATION") private fun manager(card: Int): SmsManager = if (Build.VERSION.SDK_INT >= 31) Hub.app.getSystemService(SmsManager::class.java).let { if (card >= 0) it.createForSubscriptionId(card) else it } else if (card >= 0) SmsManager.getSmsManagerForSubscriptionId(card) else SmsManager.getDefault()
    /** How many messages the network makes of it. */
    fun count(s: String) = runCatching { SmsMessage.calculateLength(s, false)[0] }.getOrDefault(1)
    private fun back(what: String, id: Long, i: Int = 0, n: Int = 1) = PendingIntent.getBroadcast(Hub.app, 0, Intent(Hub.app, Post::class.java).setAction(what).setData(Uri.parse("mechat:$what/$id/$i/$n")), PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
    /** What only the first engine can show goes as words. */
    private fun words(b: JSONObject): String { if (b.s("t") != "card") return b.s("text").ifEmpty { b.s("q").ifEmpty { b.s("title") } }; val l = arrayListOf(b.s("title")); if (b.s("body").isNotEmpty()) l.add(b.s("body")); for (p in b.l("phones") + b.l("mails")) l.add(p.s("v")); if (b.s("kind") == "place") l.add("https://www.openstreetmap.org/?mlat=${b.optDouble("lat")}&mlon=${b.optDouble("lon")}&zoom=17"); return l.filter { it.isNotEmpty() }.joinToString("\n") }
    fun send(t: Long, b: JSONObject, files: List<String>): Any { val to = row(t).to; val s = words(b).trim(); if (s.isEmpty() && files.isEmpty()) throw Oops("There is nothing to send"); if (to.none { n -> n.any { it.isDigit() } }) throw Oops("This sender cannot be answered"); val card = card(t); val now = System.currentTimeMillis()
        if (files.isEmpty() && to.size == 1) { val u = r.insert(Telephony.Sms.CONTENT_URI, ContentValues().apply { put("thread_id", t); put("address", to[0]); put("body", s); put("date", now); put("read", 1); put("seen", 1); put("type", Telephony.Sms.MESSAGE_TYPE_OUTBOX); put("status", Telephony.Sms.STATUS_PENDING); put("sub_id", card) }) ?: throw Oops("MeChat may not write to the messages of this phone"); val id = ContentUris.parseId(u); tell("s$id"); go(id, to[0], s, card); return "s$id" }
        val id = keep(t, to, s, pack(files, card, s.length), card, now); tell("m$id"); goMms(id, card); return "m$id" }
    private fun go(id: Long, to: String, s: String, card: Int) { try { val m = manager(card); val l = m.divideMessage(s); val sent = ArrayList<PendingIntent>(); val done = ArrayList<PendingIntent?>(); for (i in l.indices) { sent.add(back("sent", id, i, l.size)); done.add(if (i == l.size - 1) back("done", id) else null) }; m.sendMultipartTextMessage(to, null, l, sent, done) } catch (e: Exception) { Hub.warn("sms", e); mark("s$id", Telephony.Sms.MESSAGE_TYPE_FAILED); throw Oops("The message was not sent") } }
    private fun mark(id: String, box: Int) { r.update(at(id), ContentValues().apply { put(if (id[0] == 's') "type" else "msg_box", box) }, null, null); tell(id); Hub.refresh() }
    private fun again(id: String): Any { val m = one(id) ?: throw Oops("This message is not here any more"); val t = thread(m.s("chat")); val n = id.drop(1).toLong(); val card = card(t); if (m.s("state") == "waits") { fetch(n); return true }; mark(id, if (id[0] == 's') Telephony.Sms.MESSAGE_TYPE_OUTBOX else Telephony.Mms.MESSAGE_BOX_OUTBOX); if (id[0] == 's') go(n, row(t).to[0], m.s("text"), card) else goMms(n, card); return true }

    // ---- with pictures
    class Part(val kind: String, val name: String, val file: File)
    private fun most(card: Int) = runCatching { manager(card).carrierConfigValues?.getInt(SmsManager.MMS_CONFIG_MAX_MESSAGE_SIZE) ?: 0 }.getOrDefault(0).takeIf { it > 0 } ?: 300_000
    /** They have to be small: a network takes 300 kB, some 1 MB. */
    private fun pack(l: List<String>, card: Int, text: Int): List<Part> { val room = most(card) - 2000 - text * 4; val o = l.mapIndexed { i, p -> val c = look(File(p)); val f = File(p); if (c.kind.startsWith("image/") && f.length() > room / l.size) Part("image/jpeg", "photo$i.jpg", small(p, room / l.size)) else Part(c.kind.ifEmpty { "application/octet-stream" }, f.name, f) }; if (o.sumOf { it.file.length() } > room) throw Oops("This is too large for the network of your phone. Send it with MeChat instead."); return o }
    private fun small(p: String, room: Int): File { val f = fresh("photo.jpg"); for ((z, q) in listOf(2048 to 82, 1600 to 78, 1280 to 74, 1024 to 68, 800 to 60, 640 to 50, 480 to 45)) { val b = decode(p, z) ?: throw Oops("This picture cannot be opened"); val k = z / maxOf(b.width, b.height).toFloat(); val s = if (k < 1) Bitmap.createScaledBitmap(b, maxOf(1, (b.width * k).toInt()), maxOf(1, (b.height * k).toInt()), true) else b; f.outputStream().use { s.compress(Bitmap.CompressFormat.JPEG, q, it) }; if (f.length() <= room) break }; return f }
    private fun addr(id: Long, n: String, type: Int) = r.insert(Uri.parse("content://mms/$id/addr"), ContentValues().apply { put("address", n); put("type", type); put("charset", 106) })
    private fun part(id: Long, kind: String, name: String, text: String?, from: java.io.InputStream?) { val u = r.insert(Uri.parse("content://mms/$id/part"), ContentValues().apply { put("ct", kind); put("name", name); put("cl", name); put("cid", "<$name>"); if (text != null) { put("chset", 106); put("text", text) } }); if (from != null && u != null) from.use { i -> r.openOutputStream(u)?.use { i.copyTo(it) } } }
    private fun keep(t: Long, to: List<String>, s: String, l: List<Part>, card: Int, now: Long): Long { val u = r.insert(Telephony.Mms.Outbox.CONTENT_URI, ContentValues().apply { put("thread_id", t); put("date", now / 1000); put("read", 1); put("seen", 1); put("m_type", 128); put("v", 18); put("tr_id", "T" + java.lang.Long.toHexString(now)); put("ct_t", "application/vnd.wap.multipart.mixed"); put("m_cls", "personal"); put("sub_id", card) }) ?: throw Oops("MeChat may not write to the messages of this phone")
        val id = ContentUris.parseId(u); addr(id, "insert-address-token", 137); for (n in to) addr(id, n, 151); if (s.isNotEmpty()) part(id, "text/plain", "text.txt", s, null); for (p in l) part(id, p.kind, p.name, null, p.file.inputStream()); return id }
    private fun pdu(name: String) = File(Hub.app.cacheDir, "mms/pdu").apply { mkdirs() }.let { File(it, name) }
    private fun goMms(id: Long, card: Int) { try { val to = ArrayList<String>(); each(Uri.parse("content://mms/$id/addr"), arrayOf("address"), "type=151") { to.add(it.getString(0)); true }; val parts = ArrayList<JSONObject>(); each(Uri.parse("content://mms/$id/part"), arrayOf("_id", "ct", "name", "text")) { p -> val k = p.getString(1); if (k == "text/plain") parts.add(obj("kind" to k, "name" to "text.txt", "text" to p.getString(3).orEmpty())) else { val f = pdu("$id-${p.getLong(0)}"); r.openInputStream(Uri.parse("content://mms/part/${p.getLong(0)}"))?.use { i -> f.outputStream().use { i.copyTo(it) } }; parts.add(obj("kind" to k, "name" to p.getString(2), "path" to f.path)) }; true }
        val out = pdu("$id.pdu"); Hub.engine("mms.write", obj("id" to "T" + java.lang.Long.toHexString(System.currentTimeMillis()), "to" to to, "parts" to parts, "out" to out.path)); for (p in parts) if (p.has("path")) File(p.s("path")).delete(); manager(card).sendMultimediaMessage(Hub.app, uri(out), null, null, back("msent", id)) } catch (e: Exception) { Hub.warn("mms", e); mark("m$id", Telephony.Mms.MESSAGE_BOX_FAILED); throw if (e is Oops) e else Oops("The message was not sent") } }

    // ---- in
    private val CODE = Regex("(?<![\\d.,+/:€$-])(\\d{4,8}|\\d{3}[- ]\\d{3})(?![\\d/:€%]|[.,]\\d)"); private val ABOUT = Regex("(?i)code|codice|código|codigo|kode|код|pin|otp|passw|verif|token|認証|確認|인증|验证|驗證|コード")
    /** A number that is to be typed somewhere. */
    fun code(s: String) = if (!ABOUT.containsMatchIn(s)) "" else CODE.find(s)?.value?.filter { it.isDigit() }.orEmpty()
    private fun came(t: Long, id: String) { val m = one(id) ?: return; val x = row(t); val c = HEAD + t; val o = own().optJSONObject("$t"); val p = who(m.s("who").removePrefix(TEL)); if (o?.optBoolean("no") == true) { act("chat.seen", obj("chat" to c)); return }; if (o?.optBoolean("away") == true) set(t, obj("away" to false))
        tell(id); if (Hub.open && Hub.talk?.id == c && Hub.page.isEmpty()) { act("chat.seen", obj("chat" to c)); return }; Hub.refresh(); if (o?.optBoolean("mute") == true) return
        Notes.show(obj("chat" to c, "group" to (x.to.size > 1), "title" to x.to.joinToString(", ") { who(it).name }, "name" to p.name, "face" to p.face, "code" to code(m.s("text")), "msg" to obj("t" to m.s("t"), "text" to m.s("text"), "files" to m.l("files").size, "video" to m.l("files").any { it.s("kind").startsWith("video/") }))) }
    fun sms(i: Intent) { val l = Telephony.Sms.Intents.getMessagesFromIntent(i)?.filterNotNull().orEmpty(); if (l.isEmpty()) return; val from = l[0].displayOriginatingAddress ?: ""; val t = Telephony.Threads.getOrCreateThreadId(Hub.app, from.ifEmpty { "?" })
        val u = r.insert(Telephony.Sms.Inbox.CONTENT_URI, ContentValues().apply { put("thread_id", t); put("address", from); put("body", l.joinToString("") { it.displayMessageBody.orEmpty() }); put("date", System.currentTimeMillis()); put("date_sent", l[0].timestampMillis); put("protocol", l[0].protocolIdentifier); put("reply_path_present", if (l[0].isReplyPathPresent) 1 else 0); put("service_center", l[0].serviceCenterAddress); put("read", 0); put("seen", 0); put("sub_id", i.getIntExtra("subscription", -1)) }) ?: return; came(t, "s" + ContentUris.parseId(u)) }
    /** Something with pictures waits in the network: it is written down first, so that it is not lost when it cannot be fetched now. */
    fun push(i: Intent) { val b = i.getByteArrayExtra("data") ?: return; val f = pdu("push").apply { writeBytes(b) }; val v = Hub.engine("mms.read", obj("path" to f.path)) as JSONObject; if (v.optInt("type") != 130 || v.s("location").isEmpty()) return; val from = v.s("from").ifEmpty { "?" }; var had = false; each(MMS, arrayOf("_id"), "ct_l=?", arrayOf(v.s("location"))) { had = true; false }; if (had) return
        val u = r.insert(Telephony.Mms.Inbox.CONTENT_URI, ContentValues().apply { put("thread_id", Telephony.Threads.getOrCreateThreadId(Hub.app, from)); put("date", System.currentTimeMillis() / 1000); put("read", 0); put("seen", 0); put("m_type", 130); put("v", 18); put("tr_id", v.s("id")); put("ct_l", v.s("location")); put("m_size", v.optLong("size")); put("sub_id", i.getIntExtra("subscription", -1)) }) ?: return; val id = ContentUris.parseId(u); addr(id, from, 137); fetch(id) }
    private fun fetch(id: Long) { var where = ""; var card = -1; each(MMS, arrayOf("ct_l", "sub_id"), "_id=$id") { where = it.getString(0).orEmpty(); card = it.getInt(1); false }; if (where.isEmpty()) return; val f = pdu("$id.in").apply { writeBytes(ByteArray(0)) }; manager(card).downloadMultimediaMessage(Hub.app, where, uri(f), null, back("mcame", id)) }
    private fun fetched(id: Long, ok: Boolean) { val f = pdu("$id.in"); var t = 0L; var card = -1; var tr = ""; var from = ""; each(MMS, arrayOf("thread_id", "sub_id", "tr_id"), "_id=$id") { t = it.getLong(0); card = it.getInt(1); tr = it.getString(2).orEmpty(); false }; if (t == 0L) return
        val v = if (ok) runCatching { Hub.engine("mms.read", obj("path" to f.path)) as JSONObject }.onFailure { Hub.warn("mms", it) }.getOrNull() else null; if (v == null || v.optInt("type") != 132) { came(t, "m$id"); return }
        each(Uri.parse("content://mms/$id/addr"), arrayOf("address"), "type=137") { from = it.getString(0).orEmpty(); false }; from = v.s("from").ifEmpty { from }; val mine = own(card); val to = v.strings("to") + v.strings("cc")
        // (written to several: all of them are the conversation, but not oneself)
        val with = (listOf(from) + if (to.size > 1) to.filter { n -> mine.none { PhoneNumberUtils.compare(it, n) } } else emptyList()).distinct(); t = Telephony.Threads.getOrCreateThreadId(Hub.app, with.toSet())
        val new = ContentUris.parseId(r.insert(Telephony.Mms.Inbox.CONTENT_URI, ContentValues().apply { put("thread_id", t); put("date", System.currentTimeMillis() / 1000); put("date_sent", v.optLong("date")); put("read", 0); put("seen", 0); put("m_type", 132); put("v", 18); put("m_id", v.s("message")); put("tr_id", tr); put("ct_t", v.s("kind")); if (v.s("subject").isNotEmpty()) { put("sub", String(v.s("subject").toByteArray(), Charsets.ISO_8859_1)); put("sub_cs", 106) }; put("sub_id", card) }) ?: return)
        addr(new, from, 137); for (n in to) addr(new, n, 151); val b = f.readBytes(); for ((i, p) in v.l("parts").withIndex()) { val k = p.s("kind"); if (k == "text/plain") part(new, k, "text$i.txt", p.s("text"), null) else part(new, k, p.s("name").ifEmpty { "part$i" }, null, java.io.ByteArrayInputStream(b, p.optInt("at"), p.optInt("len"))) }
        r.delete(ContentUris.withAppendedId(MMS, id), null, null); f.delete(); came(t, "m$new"); runCatching { val o = pdu("$id.ok"); Hub.engine("mms.thanks", obj("id" to tr, "out" to o.path)); manager(card).sendMultimediaMessage(Hub.app, uri(o), null, null, null) }.onFailure { Hub.warn("thanks", it) } }
    /** One's own numbers, when the cards know them. */
    @android.annotation.SuppressLint("MissingPermission", "HardwareIds") @Suppress("DEPRECATION") private fun own(card: Int): List<String> = runCatching { val s = Hub.app.getSystemService(SubscriptionManager::class.java); if (Build.VERSION.SDK_INT >= 33 && card >= 0) listOf(s.getPhoneNumber(card)) else s.activeSubscriptionInfoList.orEmpty().map { it.number.orEmpty() } }.getOrDefault(emptyList()).filter { it.isNotEmpty() }

    /** The network has answered. */
    fun post(i: Intent, code: Int) { val p = i.data?.schemeSpecificPart?.split('/') ?: return; val id = p.getOrNull(1)?.toLongOrNull() ?: return; val ok = code == android.app.Activity.RESULT_OK; if (!ok) Hub.warn("sms", Exception("${p[0]}: $code"))
        when (p[0]) { "sent" -> if (!ok) { mark("s$id", Telephony.Sms.MESSAGE_TYPE_FAILED) } else if (p.getOrNull(2)?.toIntOrNull() == (p.getOrNull(3)?.toIntOrNull() ?: 1) - 1 && one("s$id")?.s("state") == "sending") mark("s$id", Telephony.Sms.MESSAGE_TYPE_SENT)
            "done" -> { val m = i.getByteArrayExtra("pdu")?.let { SmsMessage.createFromPdu(it, i.getStringExtra("format") ?: "3gpp") } ?: return; val s = when { m.status == 0 -> Telephony.Sms.STATUS_COMPLETE; m.status >= 64 -> Telephony.Sms.STATUS_FAILED; else -> return }; r.update(at("s$id"), ContentValues().apply { put("status", s) }, null, null); tell("s$id") }
            "msent" -> { pdu("$id.pdu").delete(); mark("m$id", if (ok) Telephony.Mms.MESSAGE_BOX_SENT else Telephony.Mms.MESSAGE_BOX_FAILED) }; "mcame" -> fetched(id, ok) } }
}
/** What comes in from the network. Android gives it only to the app that is chosen for messages. */
open class Came : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { Hub.start(c); val p = goAsync(); Hub.work.execute { try { Sms.look(); if (i.action == Telephony.Sms.Intents.SMS_DELIVER_ACTION) Sms.sms(i) else if (i.action == Telephony.Sms.Intents.WAP_PUSH_DELIVER_ACTION) Sms.push(i) } catch (e: Exception) { Hub.warn("came", e) } finally { p.finish() } } } }
/** (one door for each kind, because each has another lock) */ class Pushed : Came()
/** How it went with what we sent. */
class Post : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { Hub.start(c); val code = resultCode; val p = goAsync(); Hub.work.execute { try { Sms.post(i, code) } catch (e: Exception) { Hub.warn("post", e) } finally { p.finish() } } } }
/** "I call you back": an answer instead of taking a call. */
class Answer : Service() { override fun onBind(i: Intent?): IBinder? = null
    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int { Hub.start(this); val to = i?.data?.schemeSpecificPart.orEmpty().substringBefore('?').split(',', ';').filter { it.isNotBlank() }; val s = i?.getStringExtra(Intent.EXTRA_TEXT).orEmpty(); Hub.work.execute { try { Sms.look(); if (to.isNotEmpty() && s.isNotBlank()) Hub.ask("chat.send", obj("chat" to Sms.begin(to), "body" to obj("t" to "text", "text" to s))) } catch (e: Exception) { Hub.warn("answer", e) } finally { stopSelf(id) } }; return START_NOT_STICKY } }
