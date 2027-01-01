package it.astraos.player

import android.Manifest
import android.annotation.SuppressLint
import android.content.ContentProviderOperation
import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationManager
import android.net.Uri
import android.os.Bundle
import android.os.Parcel
import android.os.ResultReceiver
import android.provider.CalendarContract as Cal
import android.provider.BlockedNumberContract
import android.provider.BlockedNumberContract.BlockedNumbers as Blocked
import android.provider.CallLog
import android.provider.ContactsContract as Con
import android.provider.ContactsContract.CommonDataKinds as Kind
import java.io.File
import java.util.Calendar
import java.util.TimeZone
import org.json.JSONArray
import org.json.JSONObject

private fun may(c: Context, vararg p: String) { if (p.any { c.checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }) throw Exception("The app may not look at this") }

/** The contacts of the phone, as the app Contacts writes them: other apps see the same ones. */
object People {
    private fun sort(k: Int, mail: Boolean) = if (mail) (if (k == Kind.Email.TYPE_WORK) "work" else "home") else when (k) { Kind.Phone.TYPE_WORK -> "work"; Kind.Phone.TYPE_HOME -> "home"; else -> "mobile" }
    fun all(c: Context): JSONArray {
        may(c, Manifest.permission.READ_CONTACTS); val m = LinkedHashMap<Long, JSONObject>(); val star = HashMap<Long, Boolean>(); val faces = HashMap<Long, String>()
        c.contentResolver.query(Con.Contacts.CONTENT_URI, arrayOf(Con.Contacts._ID, Con.Contacts.STARRED, Con.Contacts.PHOTO_URI), null, null, null)?.use { q -> while (q.moveToNext()) { star[q.getLong(0)] = q.getInt(1) == 1; q.getString(2)?.let { faces[q.getLong(0)] = it } } }
        c.contentResolver.query(Con.Data.CONTENT_URI, arrayOf(Con.Data.CONTACT_ID, Con.Data.MIMETYPE, Con.Data.DATA1, Con.Data.DATA2, Con.Data.DATA3, Con.Data.DATA5), null, null, Con.Data.CONTACT_ID)?.use { q -> while (q.moveToNext()) {
            val id = q.getLong(0); val o = m.getOrPut(id) { JSONObject().put("id", "$id").put("first", "").put("last", "").put("company", "").put("phones", JSONArray()).put("mails", JSONArray()).put("birth", "").put("address", "").put("site", "").put("note", "").put("star", star[id] == true).put("face", "").put("time", 0) }; val v = q.getString(2) ?: ""; val k = q.getString(3)?.toIntOrNull() ?: 0
            when (q.getString(1)) {
                Kind.StructuredName.CONTENT_ITEM_TYPE -> { val a = q.getString(3) ?: ""; val z = q.getString(4) ?: ""; o.put("first", listOf(a, q.getString(5) ?: "").filter { it.isNotEmpty() }.joinToString(" ").ifEmpty { if (z.isEmpty()) v else "" }).put("last", z) }
                Kind.Phone.CONTENT_ITEM_TYPE -> if (v.isNotEmpty()) o.getJSONArray("phones").put(JSONObject().put("k", sort(k, false)).put("v", v)); Kind.Email.CONTENT_ITEM_TYPE -> if (v.isNotEmpty()) o.getJSONArray("mails").put(JSONObject().put("k", sort(k, true)).put("v", v))
                Kind.Organization.CONTENT_ITEM_TYPE -> o.put("company", v); Kind.Event.CONTENT_ITEM_TYPE -> if (k == Kind.Event.TYPE_BIRTHDAY) o.put("birth", v); Kind.StructuredPostal.CONTENT_ITEM_TYPE -> o.put("address", v.replace("\n", ", ")); Kind.Website.CONTENT_ITEM_TYPE -> o.put("site", v); Kind.Note.CONTENT_ITEM_TYPE -> o.put("note", v)
            }
        } }
        val room = File(c.cacheDir, "faces").apply { mkdirs() }; for ((id, u) in faces) { val o = m[id] ?: continue; val f = File(room, "${id}_${u.hashCode()}.jpg"); if (!f.exists()) runCatching { c.contentResolver.openInputStream(Uri.parse(u))!!.use { a -> f.outputStream().use { a.copyTo(it) } } }; if (f.length() > 0) o.put("face", f.path) }
        return JSONArray(m.values)
    }
    /** Whom the app has been shown. Only one of these can be gone when it hands the list back: whoever came in the meantime, or was never shown, stays. */
    @Volatile private var shown = emptySet<String>()
    fun show(c: Context): JSONArray { val l = all(c); shown = List(l.length()) { l.getJSONObject(it).getString("id") }.toSet(); return l }
    /** Only what is different is written, one person after the other. */
    fun keep(c: Context, l: JSONArray) {
        may(c, Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS); val had = all(c).let { a -> List(a.length()) { a.getJSONObject(it) } }.associateBy { it.getString("id") }; val now = HashSet<String>()
        for (i in 0 until l.length()) { val o = l.getJSONObject(i); val id = o.optString("id"); val old = had[id]; if (old != null) { now += id; if (same(old, o)) continue }; write(c, o, old) }
        for (id in had.keys.intersect(shown) - now) c.contentResolver.delete(ContentUris.withAppendedId(Con.Contacts.CONTENT_URI, id.toLong()), null, null)
    }
    private val words = listOf("first", "last", "company", "phones", "mails", "birth", "address", "site", "note", "star", "face")
    private fun same(a: JSONObject, b: JSONObject) = words.all { a.opt(it)?.toString().orEmpty() == b.opt(it)?.toString().orEmpty() }
    private fun write(c: Context, o: JSONObject, old: JSONObject?) {
        val r = c.contentResolver; val ops = ArrayList<ContentProviderOperation>(); var raw = -1L; val at = if (old == null) { ops += ContentProviderOperation.newInsert(Con.RawContacts.CONTENT_URI).withValue(Con.RawContacts.ACCOUNT_TYPE, null).withValue(Con.RawContacts.ACCOUNT_NAME, null).build(); true } else { r.query(Con.RawContacts.CONTENT_URI, arrayOf(Con.RawContacts._ID), "${Con.RawContacts.CONTACT_ID}=?", arrayOf(old.getString("id")), null)?.use { if (it.moveToFirst()) raw = it.getLong(0) }; false }; if (!at && raw < 0) return
        val face = o.optString("face") != old?.optString("face").orEmpty(); val kinds = listOf(Kind.StructuredName.CONTENT_ITEM_TYPE, Kind.Phone.CONTENT_ITEM_TYPE, Kind.Email.CONTENT_ITEM_TYPE, Kind.Organization.CONTENT_ITEM_TYPE, Kind.Event.CONTENT_ITEM_TYPE, Kind.StructuredPostal.CONTENT_ITEM_TYPE, Kind.Website.CONTENT_ITEM_TYPE, Kind.Note.CONTENT_ITEM_TYPE) + if (face) listOf(Kind.Photo.CONTENT_ITEM_TYPE) else listOf()
        if (!at) ops += ContentProviderOperation.newDelete(Con.Data.CONTENT_URI).withSelection("${Con.Data.RAW_CONTACT_ID}=? AND ${Con.Data.MIMETYPE} IN (${kinds.joinToString(",") { "?" }})", (listOf("$raw") + kinds).toTypedArray()).build()
        fun line(kind: String, vararg v: Pair<String, Any?>) { val b = ContentProviderOperation.newInsert(Con.Data.CONTENT_URI); if (at) b.withValueBackReference(Con.Data.RAW_CONTACT_ID, 0) else b.withValue(Con.Data.RAW_CONTACT_ID, raw); b.withValue(Con.Data.MIMETYPE, kind); for ((k, x) in v) b.withValue(k, x); ops += b.build() }
        line(Kind.StructuredName.CONTENT_ITEM_TYPE, Kind.StructuredName.GIVEN_NAME to o.optString("first"), Kind.StructuredName.FAMILY_NAME to o.optString("last")); fun rows(k: String) = o.optJSONArray(k)?.let { a -> List(a.length()) { a.getJSONObject(it) } }.orEmpty().filter { it.optString("v").isNotBlank() }
        for (p in rows("phones")) line(Kind.Phone.CONTENT_ITEM_TYPE, Kind.Phone.NUMBER to p.getString("v"), Kind.Phone.TYPE to when (p.optString("k")) { "work" -> Kind.Phone.TYPE_WORK; "home" -> Kind.Phone.TYPE_HOME; else -> Kind.Phone.TYPE_MOBILE }); for (p in rows("mails")) line(Kind.Email.CONTENT_ITEM_TYPE, Kind.Email.ADDRESS to p.getString("v"), Kind.Email.TYPE to if (p.optString("k") == "work") Kind.Email.TYPE_WORK else Kind.Email.TYPE_HOME)
        for ((k, kind, col) in listOf(Triple("company", Kind.Organization.CONTENT_ITEM_TYPE, Kind.Organization.COMPANY), Triple("address", Kind.StructuredPostal.CONTENT_ITEM_TYPE, Kind.StructuredPostal.FORMATTED_ADDRESS), Triple("site", Kind.Website.CONTENT_ITEM_TYPE, Kind.Website.URL), Triple("note", Kind.Note.CONTENT_ITEM_TYPE, Kind.Note.NOTE))) o.optString(k).let { if (it.isNotBlank()) line(kind, col to it) }
        o.optString("birth").let { if (it.isNotBlank()) line(Kind.Event.CONTENT_ITEM_TYPE, Kind.Event.START_DATE to it, Kind.Event.TYPE to Kind.Event.TYPE_BIRTHDAY) }
        if (face && o.optString("face").startsWith("/")) small(o.optString("face"))?.let { line(Kind.Photo.CONTENT_ITEM_TYPE, Kind.Photo.PHOTO to it) }
        val done = r.applyBatch(Con.AUTHORITY, ops); if (at) raw = done.firstOrNull()?.uri?.let(ContentUris::parseId) ?: return
        if (o.optBoolean("star") != (old?.optBoolean("star") ?: false)) r.query(Con.RawContacts.CONTENT_URI, arrayOf(Con.RawContacts.CONTACT_ID), "${Con.RawContacts._ID}=?", arrayOf("$raw"), null)?.use { if (it.moveToFirst()) r.update(ContentUris.withAppendedId(Con.Contacts.CONTENT_URI, it.getLong(0)), ContentValues().apply { put(Con.Contacts.STARRED, if (o.optBoolean("star")) 1 else 0) }, null, null) }
    }
    private fun small(p: String): ByteArray? { val b = android.graphics.BitmapFactory.decodeFile(p) ?: return null; val n = minOf(b.width, b.height); val s = android.graphics.Bitmap.createScaledBitmap(android.graphics.Bitmap.createBitmap(b, (b.width - n) / 2, (b.height - n) / 2, n, n), 480, 480, true); return java.io.ByteArrayOutputStream().also { s.compress(android.graphics.Bitmap.CompressFormat.JPEG, 88, it) }.toByteArray() }
}

/** The calendar of the app, for the rest of the phone (the home screen, other apps); and what other calendars have. */
object Days {
    private const val NAME = "astraOS"
    private fun ours(u: Uri): Uri = u.buildUpon().appendQueryParameter(Cal.CALLER_IS_SYNCADAPTER, "true").appendQueryParameter(Cal.Calendars.ACCOUNT_NAME, NAME).appendQueryParameter(Cal.Calendars.ACCOUNT_TYPE, Cal.ACCOUNT_TYPE_LOCAL).build()
    private fun mine(c: Context): Long {
        c.contentResolver.query(Cal.Calendars.CONTENT_URI, arrayOf(Cal.Calendars._ID), "${Cal.Calendars.ACCOUNT_NAME}=? AND ${Cal.Calendars.ACCOUNT_TYPE}=?", arrayOf(NAME, Cal.ACCOUNT_TYPE_LOCAL), null)?.use { if (it.moveToFirst()) return it.getLong(0) }
        val v = ContentValues(); v.put(Cal.Calendars.ACCOUNT_NAME, NAME); v.put(Cal.Calendars.ACCOUNT_TYPE, Cal.ACCOUNT_TYPE_LOCAL); v.put(Cal.Calendars.NAME, NAME); v.put(Cal.Calendars.CALENDAR_DISPLAY_NAME, NAME); v.put(Cal.Calendars.CALENDAR_COLOR, 0xff0a84ff.toInt()); v.put(Cal.Calendars.CALENDAR_ACCESS_LEVEL, Cal.Calendars.CAL_ACCESS_OWNER); v.put(Cal.Calendars.OWNER_ACCOUNT, NAME); v.put(Cal.Calendars.VISIBLE, 1); v.put(Cal.Calendars.SYNC_EVENTS, 1)
        return ContentUris.parseId(c.contentResolver.insert(ours(Cal.Calendars.CONTENT_URI), v)!!)
    }
    fun keep(c: Context, l: JSONArray) {
        may(c, Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR); val cal = mine(c); val r = c.contentResolver; r.delete(ours(Cal.Events.CONTENT_URI), "${Cal.Events.CALENDAR_ID}=?", arrayOf("$cal"))
        for (i in 0 until l.length()) runCatching { val e = l.getJSONObject(i); val all = e.optBoolean("all"); val z = if (all) "UTC" else TimeZone.getDefault().id; val t = Calendar.getInstance(TimeZone.getTimeZone(z)); t.clear(); t.set(e.getInt("y"), e.getInt("mon") - 1, e.getInt("d"), if (all) 0 else e.optInt("h"), if (all) 0 else e.optInt("m")); val len = maxOf(1, e.optInt("len", 60)); val long = if (all) maxOf(1, (len + 1439) / 1440) * 1440 else len
            val v = ContentValues(); v.put(Cal.Events.CALENDAR_ID, cal); v.put(Cal.Events.TITLE, e.optString("title")); v.put(Cal.Events.DTSTART, t.timeInMillis); v.put(Cal.Events.ALL_DAY, if (all) 1 else 0); v.put(Cal.Events.EVENT_TIMEZONE, z); v.put(Cal.Events.EVENT_LOCATION, e.optString("place")); v.put(Cal.Events.DESCRIPTION, e.optString("note")); val f = mapOf("day" to "DAILY", "week" to "WEEKLY", "month" to "MONTHLY", "year" to "YEARLY")[e.optString("repeat")]
            if (f != null) { v.put(Cal.Events.DURATION, "P${long * 60}S"); val u = e.optDouble("until", 0.0); v.put(Cal.Events.RRULE, "FREQ=$f" + if (u > 0) ";UNTIL=" + java.text.SimpleDateFormat("yyyyMMdd'T'HHmmss'Z'", java.util.Locale.US).apply { timeZone = TimeZone.getTimeZone("UTC") }.format((u * 1000).toLong()) else "") } else v.put(Cal.Events.DTEND, t.timeInMillis + long * 60000L); r.insert(ours(Cal.Events.CONTENT_URI), v) }
    }
    /** What stands in the calendars of others (an account), a year back and two ahead. */
    fun all(c: Context): JSONArray {
        may(c, Manifest.permission.READ_CALENDAR); val o = JSONArray(); val now = System.currentTimeMillis(); val u = Cal.Instances.CONTENT_URI.buildUpon().let { ContentUris.appendId(it, now - 366L * 86400000); ContentUris.appendId(it, now + 731L * 86400000); it.build() }
        c.contentResolver.query(u, arrayOf(Cal.Instances.EVENT_ID, Cal.Instances.TITLE, Cal.Instances.BEGIN, Cal.Instances.END, Cal.Instances.ALL_DAY, Cal.Instances.EVENT_LOCATION, Cal.Instances.CALENDAR_DISPLAY_NAME), "${Cal.Instances.VISIBLE}=1 AND NOT (${Cal.Calendars.ACCOUNT_NAME}=? AND ${Cal.Calendars.ACCOUNT_TYPE}=?)", arrayOf(NAME, Cal.ACCOUNT_TYPE_LOCAL), Cal.Instances.BEGIN)?.use { q -> while (q.moveToNext() && o.length() < 4000) {
            val all = q.getInt(4) == 1; val t = Calendar.getInstance(TimeZone.getTimeZone(if (all) "UTC" else TimeZone.getDefault().id)); t.timeInMillis = q.getLong(2); o.put(JSONObject().put("id", "sys:${q.getLong(0)}:${q.getLong(2)}").put("title", q.getString(1) ?: "").put("y", t[Calendar.YEAR]).put("mon", t[Calendar.MONTH] + 1).put("d", t[Calendar.DAY_OF_MONTH]).put("h", t[Calendar.HOUR_OF_DAY]).put("m", t[Calendar.MINUTE]).put("len", ((q.getLong(3) - q.getLong(2)) / 60000).toInt()).put("all", all).put("place", q.getString(5) ?: "").put("cal", "sys").put("from", q.getString(6) ?: ""))
        } }; return o
    }
}

object Place {
    /** Where the phone was last, only roughly: [north, east], or nothing. */
    @SuppressLint("MissingPermission")
    fun now(c: Context): JSONArray? { may(c, Manifest.permission.ACCESS_COARSE_LOCATION); val m = c.getSystemService(LocationManager::class.java); val l: Location = m.getProviders(true).mapNotNull { runCatching { m.getLastKnownLocation(it) }.getOrNull() }.maxByOrNull { it.time } ?: fresh(c, m) ?: return null; fun r(v: Double): Double { return Math.round(v * 20) / 20.0 }; return JSONArray().put(r(l.latitude)).put(r(l.longitude)) }

    /** A new phone was nowhere yet: it looks once, for a few seconds. Never on the thread that draws. */
    @SuppressLint("MissingPermission")
    private fun fresh(c: Context, m: LocationManager): Location? {
        if (!m.isLocationEnabled) return null; val p = listOf(LocationManager.FUSED_PROVIDER, LocationManager.NETWORK_PROVIDER, LocationManager.GPS_PROVIDER).filter { runCatching { m.isProviderEnabled(it) }.getOrDefault(false) }; if (p.isEmpty()) return null
        val q = java.util.concurrent.ArrayBlockingQueue<Location>(p.size); val stop = android.os.CancellationSignal(); for (x in p) runCatching { m.getCurrentLocation(x, stop, { it.run() }) { l: Location? -> if (l != null) q.offer(l) } }; return q.poll(12, java.util.concurrent.TimeUnit.SECONDS).also { stop.cancel() }
    }

    /** Exactly, and as the phone moves: only for an app that shows the way ("where"). {on: true} begins, and "news" says "where" whenever it has changed. */
    @Volatile private var at: Location? = null; private var hears: android.location.LocationListener? = null; private var wish: JSONObject? = null
    /** Nobody looks: nothing is measured, unless the way is being shown. */
    fun rest(c: Context) { val w = wish ?: return; if (!w.optBoolean("way")) hears?.let { c.getSystemService(LocationManager::class.java).removeUpdates(it); hears = null } }
    fun again(c: Context) { val w = wish ?: return; if (hears == null) runCatching { where(c, w) } }
    @SuppressLint("MissingPermission")
    fun where(c: Context, w: JSONObject?): JSONObject? {
        // (asked for again by the person: Android asks once more, and where it does not, the page of the app in the settings opens)
        if (w?.optBoolean("ask") == true) { Hands.main.post { Run.seen?.let { a -> val p = arrayOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION); if (p.any { a.shouldShowRequestPermissionRationale(it) }) a.requestPermissions(p, 1) else runCatching { a.startActivity(android.content.Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${c.packageName}"))) } } }; return null }
        if (c.checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) != android.content.pm.PackageManager.PERMISSION_GRANTED) return JSONObject().put("no", "may"); val m = c.getSystemService(LocationManager::class.java); if (!m.isLocationEnabled) return JSONObject().put("no", "off")
        val fine = c.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == android.content.pm.PackageManager.PERMISSION_GRANTED
        if (w?.has("on") == true) { hears?.let { m.removeUpdates(it) }; hears = null; wish = if (w.getBoolean("on")) w else null; Hands.main.post { Run.seen?.window?.let { x -> val f = android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON; if (wish?.optBoolean("way") == true) x.addFlags(f) else x.clearFlags(f) } }
            if (w.getBoolean("on")) { val each = if (w.optBoolean("way")) 1000L else 4000L; val h = object : android.location.LocationListener { override fun onLocationChanged(l: Location) { val o = at; if (o != null && l.provider != o.provider && l.time - o.time < 9000 && l.accuracy > o.accuracy * 1.5f) return; at = l; Run.does { Engine.tell("news", "where") } }; override fun onProviderDisabled(p: String) {}; override fun onProviderEnabled(p: String) {}; @Deprecated("") override fun onStatusChanged(p: String?, s: Int, b: android.os.Bundle?) {} }
                hears = h; for (p in m.getProviders(true)) if (p == LocationManager.FUSED_PROVIDER || p == LocationManager.NETWORK_PROVIDER || p == LocationManager.GPS_PROVIDER && fine) runCatching { m.requestLocationUpdates(p, each, 0f, h, Hands.main.looper) } } }
        val l = at ?: m.getProviders(true).mapNotNull { runCatching { m.getLastKnownLocation(it) }.getOrNull() }.maxByOrNull { it.time } ?: return JSONObject().put("no", "yet")
        return JSONObject().put("lat", l.latitude).put("lon", l.longitude).put("acc", l.accuracy.toDouble()).put("head", if (l.hasBearing() && l.hasSpeed() && l.speed > 0.8f) l.bearing.toDouble() else JSONObject.NULL).put("speed", if (l.hasSpeed()) l.speed.toDouble() else 0.0).put("at", l.time / 1000.0).put("high", if (l.hasAltitude()) l.altitude else JSONObject.NULL)
    }
}

object Calls {
    /** Who may not call or write any more. The phone itself keeps the list, and turns them away before anything rings. */
    fun shut(c: Context): JSONArray { val o = JSONArray(); c.contentResolver.query(Blocked.CONTENT_URI, arrayOf(Blocked.COLUMN_ORIGINAL_NUMBER), null, null, null)?.use { q -> while (q.moveToNext()) q.getString(0)?.let(o::put) }; return o }
    fun shut(c: Context, n: String, on: Boolean) { if (on) c.contentResolver.insert(Blocked.CONTENT_URI, android.content.ContentValues().apply { put(Blocked.COLUMN_ORIGINAL_NUMBER, n) }) else BlockedNumberContract.unblock(c, n) }
    /** Nobody that is known: neither among the people nor called from here in the last month. Such calls do not ring, if the person wants it so (Settings, Phone). */
    fun strange(c: Context, n: String): Boolean {
        if (android.provider.Settings.Secure.getInt(c.contentResolver, "astra_quiet_calls", 0) != 1) return false; if (n.isEmpty()) return true
        fun any(u: Uri, w: String? = null, a: Array<String>? = null) = c.contentResolver.query(u, arrayOf("_id"), w, a, null)?.use { it.count > 0 } ?: false
        return runCatching { !any(Uri.withAppendedPath(android.provider.ContactsContract.PhoneLookup.CONTENT_FILTER_URI, Uri.encode(n))) && !any(Uri.withAppendedPath(CallLog.Calls.CONTENT_FILTER_URI, Uri.encode(n)), "type = ? AND date > ?", arrayOf("${CallLog.Calls.OUTGOING_TYPE}", "${System.currentTimeMillis() - 30L * 86_400_000}")) }.getOrDefault(false)
    }
    fun all(c: Context): JSONArray {
        may(c, Manifest.permission.READ_CALL_LOG); val land = c.getSystemService(android.telephony.TelephonyManager::class.java)?.networkCountryIso?.uppercase()?.ifEmpty { null } ?: java.util.Locale.getDefault().country; val o = JSONArray(); c.contentResolver.query(CallLog.Calls.CONTENT_URI, arrayOf(CallLog.Calls._ID, CallLog.Calls.NUMBER, CallLog.Calls.CACHED_NAME, CallLog.Calls.TYPE, CallLog.Calls.DATE, CallLog.Calls.DURATION), null, null, "${CallLog.Calls.DATE} DESC")?.use { q -> while (q.moveToNext() && o.length() < 300) o.put(JSONObject().put("id", "${q.getLong(0)}").put("number", q.getString(1) ?: "").put("shown", q.getString(1)?.let { n -> android.telephony.PhoneNumberUtils.formatNumber(n, land) }).put("name", q.getString(2) ?: "").put("how", when (q.getInt(3)) { CallLog.Calls.OUTGOING_TYPE -> "out"; CallLog.Calls.MISSED_TYPE -> "missed"; CallLog.Calls.REJECTED_TYPE -> "no"; CallLog.Calls.BLOCKED_TYPE -> "shut"; else -> "in" }).put("at", q.getLong(4)).put("secs", q.getLong(5))) }; return o
    }
}

/** Who the phone belongs to, if it is one of ours: only what the person has agreed to show to this app (astraID services). */
object Me {
    private val AT = Uri.parse("content://it.astraos.sysboard.id")
    /** `w`: nothing (what is known already), or what to ask for: {mail, client, proof, nonce}. Then the person sees a question, unless they have said yes before. */
    fun look(c: Context, w: JSONObject? = null): JSONObject? {
        if (w == null) return runCatching { c.contentResolver.call(AT, "who", null, null) }.getOrNull()?.takeIf { it.containsKey("me") }?.let { read(c, it) }
        val said = java.util.concurrent.LinkedBlockingQueue<Pair<Int, Bundle>>(); val ear = object : ResultReceiver(null) { override fun onReceiveResult(n: Int, b: Bundle?) { said.put(n to (b ?: Bundle.EMPTY)) } }
        // (what goes to another process must be the class that both know)
        val p = Parcel.obtain(); ear.writeToParcel(p, 0); p.setDataPosition(0); val out = ResultReceiver.CREATOR.createFromParcel(p); p.recycle()
        runCatching { c.contentResolver.call(AT, "ask", null, Bundle().apply { putParcelable("ear", out); putBoolean("mail", w.optBoolean("mail")); for (k in listOf("client", "proof", "nonce", "to")) putString(k, w.optString(k)) }) }.getOrNull() ?: throw Exception("astraID is only on astraOS")
        val (n, b) = said.poll(5, java.util.concurrent.TimeUnit.MINUTES) ?: throw Exception("Nobody has answered"); if (n != 1) throw Exception(b.getString("wrong") ?: "They have said no")
        return read(c, b)
    }
    /** `face`: their picture, as a file of this app. */
    private fun read(c: Context, b: Bundle) = JSONObject(b.getString("me") ?: "{}").apply {
        for (k in listOf("code", "to")) b.getString(k)?.let { put(k, it) }
        b.getByteArray("face")?.let { x -> val n = java.security.MessageDigest.getInstance("SHA-256").digest(x).take(6).joinToString("") { "%02x".format(it) }; val d = File(c.cacheDir, "me"); val f = File(d, "$n.jpg"); runCatching { if (!f.exists()) { d.mkdirs(); d.listFiles()?.forEach { it.delete() }; f.writeBytes(x) }; put("face", f.path) } }
    }
}
