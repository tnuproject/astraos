package it.astraos.my

import android.Manifest
import android.accounts.AbstractAccountAuthenticator
import android.accounts.Account
import android.accounts.AccountAuthenticatorResponse
import android.accounts.AccountManager
import android.app.Service
import android.content.*
import android.database.ContentObserver
import android.os.Bundle
import android.os.IBinder
import android.provider.ContactsContract
import android.provider.ContactsContract.CommonDataKinds.*
import android.provider.ContactsContract.CommonDataKinds.Phone as Tel
import android.provider.ContactsContract.Data
import android.provider.ContactsContract.RawContacts
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors

/**
 * The people of the phone and those of the account are the same ones.
 * What comes from the account is kept under our own name in the phone's
 * contacts. People who were on the phone already (Google's, the phone's own) go
 * up, and what is changed about them on a computer is changed there; but they
 * are never deleted: that is done on the phone.
 */
object Contacts {
    val NEEDS = arrayOf(Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS)
    fun may() = may(*NEEDS)
    const val KIND = "it.astraos.my"
    private val one = Executors.newSingleThreadExecutor(); @Volatile private var waits = false; private val main = android.os.Handler(android.os.Looper.getMainLooper())
    private val file get() = File(Hub.app.filesDir, "contacts.json"); private val r get() = Hub.app.contentResolver
    private var watching = false; private val later = Runnable { sync() }
    @Volatile var said = ""; private set

    fun sync() { if (Hub.me == null || !may() || !Hub.flag("contacts") || waits) return; waits = true
        if (!watching) { watching = true; Hub.ui { r.registerContentObserver(ContactsContract.Contacts.CONTENT_URI, true, object : ContentObserver(main) { override fun onChange(self: Boolean) { main.removeCallbacks(later); main.postDelayed(later, 6000) } }) } }
        one.execute { waits = false; runCatching { both(Hub.me ?: return@execute) }.onSuccess { said = "" }.onFailure { Log.w("contacts", it); said = it.message ?: "" } } }
    /** Signed out: what was ours goes, what is the phone's own stays. */
    fun forget() { one.execute { file.delete(); if (may()) runCatching { AccountManager.get(Hub.app).removeAccountExplicitly(account(false) ?: return@runCatching) } } }
    private fun account(make: Boolean = true): Account? { val m = AccountManager.get(Hub.app); m.getAccountsByType(KIND).firstOrNull()?.let { return it }; if (!make) return null
        val a = Account(Hub.me?.mail ?: return null, KIND); if (!m.addAccountExplicitly(a, null, null)) return null; ContentResolver.setIsSyncable(a, ContactsContract.AUTHORITY, 1)
        r.insert(ContactsContract.Settings.CONTENT_URI, ContentValues().apply { put(ContactsContract.Settings.ACCOUNT_NAME, a.name); put(ContactsContract.Settings.ACCOUNT_TYPE, KIND); put(ContactsContract.Settings.UNGROUPED_VISIBLE, 1) }); return a }

    // ---- what is on the phone
    private class Raw(val id: Long, val ours: Boolean, val v: JSONObject)
    /** Those whose app does not let others write (WhatsApp and the like), and the card in the phone, are left out. */
    private fun read(): Map<Long, Raw> { val shut = ContentResolver.getSyncAdapterTypes().filter { it.authority == ContactsContract.AUTHORITY && !it.supportsUploading() }.map { it.accountType }.toSet(); val o = LinkedHashMap<Long, Raw>(); val seen = HashMap<Long, Long>()
        r.query(RawContacts.CONTENT_URI, arrayOf(RawContacts._ID, RawContacts.ACCOUNT_TYPE, RawContacts.CONTACT_ID, RawContacts.STARRED), "${RawContacts.DELETED}=0", null, null)?.use { c -> while (c.moveToNext()) { val k = c.getString(1) ?: ""; if (k in shut || k.contains("sim", true) && k != KIND) continue; val id = c.getLong(0); val ours = k == KIND; val who = c.getLong(2)
            // (the same person twice in the phone's list is one person: ours comes first)
            val old = seen[who]; if (who != 0L && old != null) { if (!ours || o[old]?.ours == true) continue; o.remove(old) }; seen[who] = id
            o[id] = Raw(id, ours, JSONObject().put("first", "").put("last", "").put("company", "").put("phones", JSONArray()).put("mails", JSONArray()).put("birth", "").put("address", "").put("site", "").put("note", "").put("star", c.getInt(3) != 0)) } }
        r.query(Data.CONTENT_URI, arrayOf(Data.RAW_CONTACT_ID, Data.MIMETYPE, Data.DATA1, Data.DATA2, Data.DATA3), null, null, "${Data.IS_PRIMARY} DESC, ${Data._ID}")?.use { c -> while (c.moveToNext()) { val v = o[c.getLong(0)]?.v ?: continue; val a = c.getString(2)?.trim() ?: ""; if (a.isEmpty() && c.getString(1) != StructuredName.CONTENT_ITEM_TYPE) continue
            when (c.getString(1)) {
                StructuredName.CONTENT_ITEM_TYPE -> { val f = c.getString(3)?.trim() ?: ""; val l = c.getString(4)?.trim() ?: ""; v.put("first", if (f.isEmpty() && l.isEmpty()) a else f).put("last", l) }
                Organization.CONTENT_ITEM_TYPE -> if (v.optString("company").isEmpty()) v.put("company", a)
                Tel.CONTENT_ITEM_TYPE -> add(v.getJSONArray("phones"), when (c.getInt(3)) { Tel.TYPE_HOME -> "home"; Tel.TYPE_WORK, Tel.TYPE_WORK_MOBILE -> "work"; else -> "mobile" }, a, ::digits)
                Email.CONTENT_ITEM_TYPE -> add(v.getJSONArray("mails"), if (c.getInt(3) == Email.TYPE_WORK) "work" else "home", a, ::low)
                Event.CONTENT_ITEM_TYPE -> if (c.getInt(3) == Event.TYPE_BIRTHDAY && a.matches(Regex("\\d{4}-\\d\\d-\\d\\d"))) v.put("birth", a)
                StructuredPostal.CONTENT_ITEM_TYPE -> if (v.optString("address").isEmpty()) v.put("address", a)
                Website.CONTENT_ITEM_TYPE -> if (v.optString("site").isEmpty()) v.put("site", a)
                Note.CONTENT_ITEM_TYPE -> if (v.optString("note").isEmpty()) v.put("note", a)
            } } }
        return o.filterValues { val v = it.v; v.optString("first") + v.optString("last") + v.optString("company") != "" || v.getJSONArray("phones").length() + v.getJSONArray("mails").length() > 0 } }
    private fun digits(s: String) = s.filter { it.isDigit() || it == '+' }.ifEmpty { s }; private fun low(s: String) = s.lowercase()
    private fun list(a: JSONArray?) = (0 until (a?.length() ?: 0)).map { a!!.getJSONObject(it) }
    private fun add(l: JSONArray, k: String, v: String, same: (String) -> String) { if (list(l).none { same(it.optString("v")) == same(v) }) l.put(JSONObject().put("k", k).put("v", v)) }
    private val PLAIN = listOf("first", "last", "company", "birth", "address", "site", "note")
    /** What both sides know of a person, always written the same. */
    private fun mark(v: JSONObject): String = Keys.hex(Keys.sha((PLAIN.joinToString("\u0001") { v.optString(it).trim() } + "\u0002" + list(v.optJSONArray("phones")).map { it.optString("k") + digits(it.optString("v")) }.sorted() + list(v.optJSONArray("mails")).map { it.optString("k") + low(it.optString("v")) }.sorted() + v.optBoolean("star")).toByteArray())).take(24)
    private fun name(v: JSONObject) = (v.optString("first") + " " + v.optString("last")).trim().ifEmpty { v.optString("company") }.lowercase()
    /** The end of a number is enough: one has the country in front, the other does not. */
    private fun reach(v: JSONObject) = list(v.optJSONArray("phones")).map { digits(it.optString("v")).takeLast(8) }.toSet() + list(v.optJSONArray("mails")).map { low(it.optString("v")) }
    private fun same(a: JSONObject, b: JSONObject): Boolean { if (name(a) != name(b)) return false; val (x, y) = reach(a) to reach(b); return x.isEmpty() || y.isEmpty() || x.any { it in y } }

    // ---- writing
    private fun put(raw: Long, v: JSONObject, old: JSONObject?) { val ops = ArrayList<ContentProviderOperation>(); val new = raw == 0L
        if (new) ops += ContentProviderOperation.newInsert(RawContacts.CONTENT_URI).withValue(RawContacts.ACCOUNT_TYPE, KIND).withValue(RawContacts.ACCOUNT_NAME, account()?.name ?: throw IllegalStateException("no account")).withValue(RawContacts.SOURCE_ID, v.getString("id")).withValue(RawContacts.STARRED, if (v.optBoolean("star")) 1 else 0).build()
        else if (old == null || old.optBoolean("star") != v.optBoolean("star")) ops += ContentProviderOperation.newUpdate(ContentUris.withAppendedId(RawContacts.CONTENT_URI, raw)).withValue(RawContacts.STARRED, if (v.optBoolean("star")) 1 else 0).build()
        fun insert(mime: String, vararg a: Pair<String, Any>) { ops += ContentProviderOperation.newInsert(Data.CONTENT_URI).apply { if (new) withValueBackReference(Data.RAW_CONTACT_ID, 0) else withValue(Data.RAW_CONTACT_ID, raw) }.withValue(Data.MIMETYPE, mime).apply { a.forEach { withValue(it.first, it.second) } }.build() }
        fun drop(mime: String, more: String = "", vararg a: String) { if (!new) ops += ContentProviderOperation.newDelete(Data.CONTENT_URI).withSelection("${Data.RAW_CONTACT_ID}=? AND ${Data.MIMETYPE}=?$more", arrayOf("$raw", mime, *a)).build() }
        val was = { k: String -> old?.optString(k)?.trim() ?: "" }; val now = { k: String -> v.optString(k).trim() }
        if (was("first") != now("first") || was("last") != now("last")) { drop(StructuredName.CONTENT_ITEM_TYPE); insert(StructuredName.CONTENT_ITEM_TYPE, StructuredName.GIVEN_NAME to now("first"), StructuredName.FAMILY_NAME to now("last")) }
        for ((k, mime) in listOf("company" to Organization.CONTENT_ITEM_TYPE, "address" to StructuredPostal.CONTENT_ITEM_TYPE, "site" to Website.CONTENT_ITEM_TYPE, "note" to Note.CONTENT_ITEM_TYPE)) if (was(k) != now(k)) { if (was(k).isNotEmpty()) drop(mime, " AND ${Data.DATA1}=?", was(k)); if (now(k).isNotEmpty()) insert(mime, Data.DATA1 to now(k)) }
        if (was("birth") != now("birth")) { if (was("birth").isNotEmpty()) drop(Event.CONTENT_ITEM_TYPE, " AND ${Data.DATA2}=?", "${Event.TYPE_BIRTHDAY}"); if (now("birth").isNotEmpty()) insert(Event.CONTENT_ITEM_TYPE, Event.START_DATE to now("birth"), Event.TYPE to Event.TYPE_BIRTHDAY) }
        fun many(k: String, mime: String, same: (String) -> String, kind: (String) -> Int) { val a = list(old?.optJSONArray(k)); val b = list(v.optJSONArray(k)); val key = { x: JSONObject -> x.optString("k") + same(x.optString("v")) }
            for (x in a) if (b.none { key(it) == key(x) }) drop(mime, " AND ${Data.DATA1}=?", x.optString("v")); for (x in b) if (x.optString("v").isNotBlank() && a.none { key(it) == key(x) }) insert(mime, Data.DATA1 to x.optString("v").trim(), Data.DATA2 to kind(x.optString("k"))) }
        many("phones", Tel.CONTENT_ITEM_TYPE, ::digits) { when (it) { "home" -> Tel.TYPE_HOME; "work" -> Tel.TYPE_WORK; else -> Tel.TYPE_MOBILE } }; many("mails", Email.CONTENT_ITEM_TYPE, ::low) { if (it == "work") Email.TYPE_WORK else Email.TYPE_HOME }
        if (ops.isNotEmpty()) r.applyBatch(ContactsContract.AUTHORITY, ops) }
    private fun delete(raw: Long) { r.delete(RawContacts.CONTENT_URI.buildUpon().appendPath("$raw").appendQueryParameter(ContactsContract.CALLER_IS_SYNCADAPTER, "true").build(), null, null) }
    private fun find(id: String): Long = r.query(RawContacts.CONTENT_URI, arrayOf(RawContacts._ID), "${RawContacts.ACCOUNT_TYPE}=? AND ${RawContacts.SOURCE_ID}=? AND ${RawContacts.DELETED}=0", arrayOf(KIND, id), null)?.use { if (it.moveToFirst()) it.getLong(0) else 0L } ?: 0L

    // ---- both ways
    /** For each person: `rev` (the server's number), `raw` (the phone's), `here` (how it was on the phone), `v` (all that is known). */
    private fun both(me: Me) {
        var st = runCatching { JSONObject(file.readText()) }.getOrNull()?.takeIf { it.optString("who") == me.id } ?: JSONObject().put("who", me.id).put("since", 0L).put("items", JSONObject()); account()
        for (turn in 0 until 4) { val items = st.getJSONObject("items"); val phone = HashMap(read()); val byRaw = HashMap<Long, String>(); for (id in items.keys()) byRaw[items.getJSONObject(id).getLong("raw")] = id
            // (one that was joined with another on the phone is still that one)
            val a = Net.post("/api/sync", JSONObject().put("kind", "contacts").put("since", st.getLong("since")).put("put", JSONArray()), me.token)
            for (i in list(a.getJSONArray("items"))) { val id = i.getString("id"); val rev = i.getLong("rev"); val old = items.optJSONObject(id); if (old != null && old.getLong("rev") >= rev) continue
                if (i.optBoolean("gone")) { if (old != null) { val raw = phone[old.getLong("raw")]; if (raw?.ours == true) { delete(raw.id); items.remove(id) } else old.put("rev", rev).put("quiet", true) }; continue }
                val v = me.open("contacts", id, i.getString("data")) ?: continue; v.put("id", id)
                val raw = old?.let { phone[it.getLong("raw")] } ?: if (old == null) phone.values.firstOrNull { it.id !in byRaw && same(it.v, v) } else null
                var full = v; if (raw != null && old == null) { full = JSONObject(v.toString()); for (k in PLAIN) if (full.optString(k).isBlank()) full.put(k, raw.v.optString(k)); for ((k, f) in listOf<Pair<String, (String) -> String>>("phones" to ::digits, "mails" to ::low)) { if (full.optJSONArray(k) == null) full.put(k, JSONArray()); list(raw.v.getJSONArray(k)).forEach { add(full.getJSONArray(k), it.optString("k"), it.optString("v"), f) } } }
                put(raw?.id ?: 0L, full, raw?.v); val at = raw?.id ?: find(id); byRaw[at] = id
                items.put(id, JSONObject().put("rev", rev).put("raw", at).put("here", if (mark(full) == mark(v)) "" else "more").put("v", v)) }
            // how it looks on the phone now is what later changes are measured against
            val now = read(); for (id in items.keys()) { val o = items.getJSONObject(id); val p = now[o.getLong("raw")]; if (o.optString("here") == "" && p != null) o.put("here", mark(p.v)) }
            val put = JSONArray(); val sent = HashMap<String, Pair<Long, JSONObject?>>()
            for (p in now.values) { val id = byRaw[p.id]; val o = id?.let { items.getJSONObject(it) }; if (o != null && (o.optBoolean("quiet") || o.optString("here") == mark(p.v))) continue
                val n = id ?: java.util.UUID.randomUUID().toString(); val v = JSONObject((o?.optJSONObject("v") ?: JSONObject().put("face", "")).toString()).put("id", n).put("time", System.currentTimeMillis() / 1000); for (k in p.v.keys()) v.put(k, p.v.get(k)); sent[n] = p.id to v; put.put(JSONObject().put("id", n).put("rev", o?.getLong("rev") ?: 0L).put("data", me.close("contacts", n, v))); if (put.length() >= 400) break }
            val away = items.keys().asSequence().toList().filter { !items.getJSONObject(it).optBoolean("quiet") && items.getJSONObject(it).getLong("raw") !in now }
            // so many at once is a mistake, not a wish
            if (away.size <= 10 || away.size * 2 <= items.length()) for (id in away) { sent[id] = 0L to null; put.put(JSONObject().put("id", id).put("rev", items.getJSONObject(id).getLong("rev")).put("gone", true)) }
            st.put("since", a.getLong("at")); file.writeText(st.toString()); if (put.length() == 0) return
            val b = Net.post("/api/sync", JSONObject().put("kind", "contacts").put("since", a.getLong("at")).put("put", put), me.token); val clash = list(b.getJSONArray("clash")).map { it.getString("id") }.toSet()
            for (i in list(b.getJSONArray("items"))) { val (raw, v) = sent[i.getString("id")] ?: continue; if (i.getString("id") in clash) continue; if (v == null) items.remove(i.getString("id")) else items.put(i.getString("id"), JSONObject().put("rev", i.getLong("rev")).put("raw", raw).put("here", mark(now[raw]!!.v)).put("v", v)) }
            // (what others changed in the meantime comes with the next look)
            file.writeText(st.toString()); if (clash.isEmpty() && put.length() < 400) return; st = JSONObject(file.readText()) }
    }
}

/** Android wants to know whose contacts these are. One signs in in the app. */
class Owner : Service() {
    private val it_ by lazy { object : AbstractAccountAuthenticator(this) {
        override fun editProperties(r: AccountAuthenticatorResponse?, t: String?): Bundle? = null
        override fun addAccount(r: AccountAuthenticatorResponse?, t: String?, a: String?, f: Array<out String>?, o: Bundle?) = Bundle().apply { putParcelable(AccountManager.KEY_INTENT, Hub.face()) }
        override fun confirmCredentials(r: AccountAuthenticatorResponse?, a: Account?, o: Bundle?): Bundle? = null
        override fun getAuthToken(r: AccountAuthenticatorResponse?, a: Account?, t: String?, o: Bundle?): Bundle? = null
        override fun getAuthTokenLabel(t: String?): String? = null
        override fun updateCredentials(r: AccountAuthenticatorResponse?, a: Account?, t: String?, o: Bundle?): Bundle? = null
        override fun hasFeatures(r: AccountAuthenticatorResponse?, a: Account?, f: Array<out String>?) = Bundle().apply { putBoolean(AccountManager.KEY_BOOLEAN_RESULT, false) }
    } }
    override fun onBind(i: Intent?): IBinder? = it_.iBinder
}
/** "Synchronise now" in the phone's settings. */
class InStep : Service() {
    private val it_ by lazy { object : AbstractThreadedSyncAdapter(this, true) { override fun onPerformSync(a: Account?, e: Bundle?, s: String?, p: ContentProviderClient?, r: SyncResult?) = Contacts.sync() } }
    override fun onBind(i: Intent?): IBinder? = it_.syncAdapterBinder
}
