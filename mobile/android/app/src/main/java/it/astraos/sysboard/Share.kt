package it.astraos.sysboard

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Intent
import android.content.IntentFilter
import android.content.IntentSender
import android.content.pm.PackageManager
import android.content.pm.ResolveInfo
import android.graphics.BitmapFactory
import android.media.Ringtone
import android.media.RingtoneManager
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject

/** The sheet with things to choose from (panel.rs, offer): one at a time, whoever asks for it hears what was tapped. "" is: put away. */
object Offers {
    private var by: ((String) -> Unit)? = null; private var turn = 0
    fun show(sh: Shell, o: JSONObject, by: (String) -> Unit) { this.by = by; turn++; again(sh, o); sh.tell("pack", "null") }
    fun again(sh: Shell, o: JSONObject) = sh.tell("sys", JSONObject().put("offer", o).toString())
    fun did(sh: Shell, id: String) { val b = by ?: return; if (!id.startsWith("=")) { by = null; val n = turn; sh.main.postDelayed({ if (n == turn) again(sh, JSONObject()) }, 700) }; b(id) }
    /** What was asked about has settled itself. */
    fun away(sh: Shell) { by = null; turn++; sh.tell("unpack", "null"); again(sh, JSONObject()) }
    fun row(vararg s: String) = JSONArray(s.toList())
}

/** Sharing, and which app opens something: Android starts this in place of its own sheet. */
class Share : Activity() {
    private companion object { /** What Android itself would do with it: PetalDrop is there for that. */ val HIDDEN = setOf("com.android.bluetooth", "com.android.nfc", "com.android.printspooler") }
    private lateinit var want: Intent; private var share = false; private var always = false; private var sent: IntentSender? = null
    private var there = listOf<ResolveInfo>(); private var sheet = JSONObject(); private val sh get() = Shell.now
    private fun name(i: ResolveInfo) = ComponentName(i.activityInfo.packageName, i.activityInfo.name)

    override fun onCreate(b: Bundle?) { super.onCreate(b); val s = sh; if (s == null || b != null) { finish(); return }
        val i = intent; share = i.action == Intent.ACTION_CHOOSER; want = if (share) i.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java) ?: run { finish(); return } else Intent(i).setComponent(null).apply { flags = flags and Intent.FLAG_ACTIVITY_EXCLUDE_FROM_RECENTS.inv() }
        sent = i.getParcelableExtra(Intent.EXTRA_CHOSEN_COMPONENT_INTENT_SENDER, IntentSender::class.java)
        // (photos and files to choose have a page of their own)
        if (want.action in Choose.ASKS && want.component == null) { start(Intent(want).setClass(this, Choose::class.java)); return }
        Thread { runCatching { find(s) }.onFailure { Log.w(Shell.TAG, "share: $it"); runOnUiThread { finish() } } }.start()
    }
    private fun find(s: Shell) {
        val pm = packageManager; val no = intent.getParcelableArrayExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, ComponentName::class.java)?.toSet().orEmpty(); val used = s.store().getString("shares", "")!!.split("\n")
        val all = pm.queryIntentActivities(want, PackageManager.ResolveInfoFlags.of((PackageManager.MATCH_DEFAULT_ONLY or PackageManager.GET_RESOLVED_FILTER).toLong())).filter { (it.activityInfo.exported || it.activityInfo.packageName == callingPackage) && name(it) !in no && it.activityInfo.packageName !in HIDDEN }
        val petal = all.firstOrNull { it.activityInfo.packageName == "it.astraos.beside" }; there = all.filter { it != petal && it.activityInfo.packageName != packageName }.sortedWith(compareBy({ used.indexOf(name(it).flattenToShortString()).let { n -> if (n < 0) 999 else n } }, { !it.activityInfo.packageName.startsWith("it.astraos.") }))
        // one app, nothing to ask
        if (!share && there.size <= 1) { val o = there.firstOrNull(); runOnUiThread { if (o != null) go(name(o)) else nobody(s) }; return }
        val goods = JSONArray(); for (r in there) { val c = name(r); val p = c.packageName; val ours = s.apps.known(p); val twice = there.count { it.activityInfo.packageName == p } > 1
            if (ours == null) runCatching { s.picture("app.$p", s.apps.face(r.activityInfo.applicationInfo.loadIcon(pm))) }
            goods.put(Offers.row(c.flattenToShortString(), if (ours != null && !twice) ours.first else Apps.plain((if (twice || ours == null) r.loadLabel(pm) else ours.first).toString()), ours?.second ?: "plate:app.$p")) }
        val more = JSONArray(); val u = goods(); val text = want.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()
        if (share) { if (petal != null) more.put(Offers.row("petal", "PetalDrop", "flower-lotus")); if (u.isEmpty() && !text.isNullOrEmpty()) more.put(Offers.row("copy", "Copy", "copy")); if (u.isNotEmpty() && u.all(::its)) more.put(Offers.row("keep", "Save to Files", "folder")) }
        else if (want.action == Intent.ACTION_VIEW || want.action == Intent.ACTION_EDIT) more.put(Offers.row("=always", "Always use the app I choose", "circle"))
        sheet = about(s, u, text).put("goods", goods).put("more", more)
        runOnUiThread { Offers.show(s, sheet) { x -> tapped(s, x, petal, text, u) } }
    }
    private fun goods(): List<Uri> = (if (want.action == Intent.ACTION_SEND_MULTIPLE) want.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java).orEmpty() else listOfNotNull(want.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java))).filterNotNull()
    /** We may read more than the app that asks: what it may not read itself is neither shown nor kept for it. */
    private fun its(u: Uri): Boolean { val who = launchedFromUid; val a = u.authority ?: return false; if (u.scheme != "content" || who < 0) return false; val o = packageManager.resolveContentProvider(a, 0)?.applicationInfo?.uid
        return o == who || checkUriPermission(u, -1, who, Intent.FLAG_GRANT_READ_URI_PERMISSION) == PackageManager.PERMISSION_GRANTED || a == "media" && listOf(android.Manifest.permission.READ_MEDIA_IMAGES, android.Manifest.permission.READ_MEDIA_VIDEO, android.Manifest.permission.READ_MEDIA_AUDIO).all { checkPermission(it, -1, who) == PackageManager.PERMISSION_GRANTED } }
    private fun called(u: Uri): Pair<String, Long> { var n = u.lastPathSegment?.substringAfterLast('/') ?: ""; var z = 0L; if (its(u)) runCatching { contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { q -> if (q.moveToFirst()) { q.getString(0)?.let { n = it }; z = q.getLong(1) } } }; return n to z }
    /** What it is about: its name, how large it is, what it looks like. */
    private fun about(s: Shell, u: List<Uri>, text: String?): JSONObject {
        val o = JSONObject(); val v = want.data; val one = u.singleOrNull() ?: v?.takeIf { it.scheme == "content" }
        if (one != null) { val (n, z) = called(one); val t = want.type ?: contentResolver.getType(one).orEmpty(); o.put("title", n.ifEmpty { "One file" }).put("text", if (!share) "Open with" else if (z > 0) android.text.format.Formatter.formatShortFileSize(this, z) else "")
            if (t.startsWith("image/") && its(one) && runCatching { contentResolver.openInputStream(one)!!.use { i -> BitmapFactory.decodeStream(i, null, BitmapFactory.Options().apply { inSampleSize = maxOf(1, (z / 700_000).toInt().coerceAtMost(8)) }) }!!.let { b -> val m = minOf(b.width, b.height); s.picture("offer", android.graphics.Bitmap.createScaledBitmap(android.graphics.Bitmap.createBitmap(b, (b.width - m) / 2, (b.height - m) / 2, m, m), 192, 192, true)) } }.isSuccess) return o.put("face", "plate:offer")
            return o.put("face", if (t.startsWith("video/")) "videos" else if (t.startsWith("audio/")) "music" else "filemanager") }
        if (u.size > 1) return o.put("title", w("{} items", u.size)).put("text", "").put("face", if (want.type?.startsWith("image/") == true) "photos" else "filemanager")
        val x = text ?: v?.toString().orEmpty(); val link = x.startsWith("http://") || x.startsWith("https://"); val h = if (link) Uri.parse(x).host.orEmpty().removePrefix("www.") else ""
        return o.put("title", if (!share) "Open with" else (want.getStringExtra(Intent.EXTRA_SUBJECT) ?: intent.getCharSequenceExtra(Intent.EXTRA_TITLE)?.toString())?.takeIf { it.isNotBlank() } ?: if (link) h else x.take(80).ifBlank { "Share" }).put("text", if (link) x.take(120) else if (!share) v?.scheme.orEmpty() else "").put("face", if (link) "browser" else "")
    }
    private fun tapped(s: Shell, x: String, petal: ResolveInfo?, text: String?, u: List<Uri>) { when (x) {
        "" -> finish()
        "=always" -> { always = !always; sheet.put("more", JSONArray().put(Offers.row("=always", "Always use the app I choose", if (always) "check-circle.fill" else "circle"))); Offers.again(s, sheet) }
        "copy" -> { getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("", text)); finish() }
        "petal" -> go(name(petal!!), true)
        "keep" -> if (!u.all(::its)) finish() else if (u.size == 1) startActivityForResult(Intent(this, Choose::class.java).setAction(Intent.ACTION_CREATE_DOCUMENT).setType(contentResolver.getType(u[0]) ?: want.type).putExtra(Intent.EXTRA_TITLE, called(u[0]).first), 1) else startActivityForResult(Intent(this, Choose::class.java).setAction(Intent.ACTION_OPEN_DOCUMENT_TREE), 2)
        else -> { val c = ComponentName.unflattenFromString(x)!!; if (there.any { name(it) == c }) { val l = listOf(c.flattenToShortString()) + s.store().getString("shares", "")!!.split("\n").filter { it.isNotEmpty() && it != c.flattenToShortString() }; s.store().edit().putString("shares", l.take(20).joinToString("\n")).apply(); if (always) keep(c); go(c) } else finish() }
    } }
    override fun onActivityResult(n: Int, r: Int, d: Intent?) { val to = d?.data; val u = goods(); if (r != RESULT_OK || to == null) { finish(); return }
        Thread { runCatching { if (n == 1) copy(u[0], to) else { val f = android.provider.DocumentsContract.buildDocumentUriUsingTree(to, android.provider.DocumentsContract.getTreeDocumentId(to)); for (x in u) copy(x, android.provider.DocumentsContract.createDocument(contentResolver, f, contentResolver.getType(x) ?: "application/octet-stream", called(x).first)!!) } }.onFailure { Log.w(Shell.TAG, "keep: $it") }; runOnUiThread { finish() } }.start() }
    private fun copy(a: Uri, b: Uri) = contentResolver.openInputStream(a)!!.use { i -> contentResolver.openOutputStream(b, "wt")!!.use { i.copyTo(it) } }
    /** From now on without asking. */
    @Suppress("DEPRECATION") private fun keep(c: ComponentName) { runCatching {
        val f = IntentFilter(want.action); f.addCategory(Intent.CATEGORY_DEFAULT); want.categories?.forEach(f::addCategory); val t = want.type ?: want.data?.let { if (it.scheme == "content") contentResolver.getType(it) else null }; var m = IntentFilter.MATCH_CATEGORY_EMPTY
        if (t != null) { f.addDataType(t); m = IntentFilter.MATCH_CATEGORY_TYPE } else want.data?.let { d -> f.addDataScheme(d.scheme); m = IntentFilter.MATCH_CATEGORY_SCHEME; if (d.scheme == "http" || d.scheme == "https") d.host?.let { h -> f.addDataAuthority(h, null); m = IntentFilter.MATCH_CATEGORY_HOST } }
        packageManager.addPreferredActivity(f, there.maxOf { it.match }.let { if (it and IntentFilter.MATCH_CATEGORY_MASK != 0) it else m }, there.map(::name).toTypedArray(), c)
    }.onFailure { Log.w(Shell.TAG, "always: $it") } }
    private fun nobody(s: Shell) { val v = want.data; if (want.action == Intent.ACTION_VIEW && v != null) { val n = if (v.scheme == "content") called(v).first else "$v"; Offers.show(s, JSONObject().put("title", n.take(80).ifEmpty { "One file" }).put("text", "No app on this phone opens this.").put("face", "filemanager").put("goods", JSONArray()).put("more", JSONArray().put(Offers.row("market", "Search in Market", "storefront")))) { x -> if (x == "market") s.tell("market", "\"home\""); finish() } } else finish() }
    /** The other app gets it as if the first one had started it: with what that one may do, and no more. */
    private fun go(c: ComponentName, plain: Boolean = false) {
        val o = Intent(want).setComponent(c); if (!plain) intent.getBundleExtra(Intent.EXTRA_REPLACEMENT_EXTRAS)?.getBundle(c.packageName)?.let(o::putExtras); start(o); runCatching { sent?.sendIntent(this, 0, Intent().putExtra(Intent.EXTRA_CHOSEN_COMPONENT, c), null, null) }
    }
    private fun start(o: Intent) {
        o.addFlags(Intent.FLAG_ACTIVITY_FORWARD_RESULT or Intent.FLAG_ACTIVITY_PREVIOUS_IS_TOP)
        runCatching { val m = Activity::class.java.getMethod("startActivityAsCaller", Intent::class.java, Bundle::class.java, Boolean::class.javaPrimitiveType, Int::class.javaPrimitiveType); m.invoke(this, o, null, false, -10000) }
            .onFailure { Log.w(Shell.TAG, "as whoever asked: ${it.cause ?: it}") }
        finish(); @Suppress("DEPRECATION") overridePendingTransition(0, 0)
    }
}

/** Which sound: for a call, a message, an alarm. Every tap lets it be heard. */
class Rings : Activity() {
    private var plays: Ringtone? = null
    override fun onCreate(b: Bundle?) { super.onCreate(b); setResult(RESULT_CANCELED); val s = Shell.now; if (s == null || b != null) { finish(); return }; val i = intent
        Thread { runCatching {
            val kind = i.getIntExtra(RingtoneManager.EXTRA_RINGTONE_TYPE, RingtoneManager.TYPE_RINGTONE); val m = RingtoneManager(applicationContext).apply { setType(kind) }; val l = ArrayList<Pair<String, Uri?>>()
            if (i.getBooleanExtra(RingtoneManager.EXTRA_RINGTONE_SHOW_SILENT, true)) l += "None" to null; if (i.getBooleanExtra(RingtoneManager.EXTRA_RINGTONE_SHOW_DEFAULT, true)) l += "The usual one" to (i.getParcelableExtra(RingtoneManager.EXTRA_RINGTONE_DEFAULT_URI, Uri::class.java) ?: RingtoneManager.getDefaultUri(kind))
            val c = m.cursor; while (c.moveToNext()) l += c.getString(RingtoneManager.TITLE_COLUMN_INDEX) to m.getRingtoneUri(c.position)
            var on = l.indexOfFirst { it.second == i.getParcelableExtra(RingtoneManager.EXTRA_RINGTONE_EXISTING_URI, Uri::class.java) }; val first = on
            fun sheet() = JSONObject().put("title", i.getCharSequenceExtra(RingtoneManager.EXTRA_RINGTONE_TITLE)?.toString()?.ifBlank { null } ?: if (kind == RingtoneManager.TYPE_ALARM) "Alarm sound" else if (kind == RingtoneManager.TYPE_NOTIFICATION) "Notification sound" else "Ringtone").put("more", JSONArray().apply { l.forEachIndexed { n, x -> put(Offers.row("=$n", x.first, if (n == on) "check-circle.fill" else "circle")) } })
            runOnUiThread { Offers.show(s, sheet()) { x -> plays?.stop(); if (x == "") { if (on != first && on >= 0) setResult(RESULT_OK, Intent().putExtra(RingtoneManager.EXTRA_RINGTONE_PICKED_URI, l[on].second)); finish() } else { on = x.drop(1).toInt(); Offers.again(s, sheet()); plays = l[on].second?.let { RingtoneManager.getRingtone(applicationContext, it) }?.also { it.play() } } } }
        }.onFailure { Log.w(Shell.TAG, "sounds: $it"); runOnUiThread { finish() } } }.start() }
    override fun onStop() { super.onStop(); plays?.stop() }
}

/** A picture for the wall, from Photos or from an app that offers it: asked once more, with the picture in front of the eyes. */
class Hang : Activity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); val s = Shell.now; val u = intent.data; if (s == null || u == null || b != null) { finish(); return }
        Thread { runCatching {
            val bytes = contentResolver.openInputStream(u)!!.use { i -> val o = java.io.ByteArrayOutputStream(); val a = ByteArray(65536); while (true) { val n = i.read(a); if (n < 0) break; if (o.size() > 60_000_000) throw Exception("too large"); o.write(a, 0, n) }; o.toByteArray() }
            val z = BitmapFactory.Options().apply { inJustDecodeBounds = true }; BitmapFactory.decodeByteArray(bytes, 0, bytes.size, z); val small = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = maxOf(1, minOf(z.outWidth, z.outHeight) / 300) })!!
            val m = minOf(small.width, small.height); s.picture("offer", android.graphics.Bitmap.createBitmap(small, (small.width - m) / 2, (small.height - m) / 2, m, m))
            runOnUiThread { Offers.show(s, JSONObject().put("title", "Wallpaper").put("text", "For the home screen and the lock screen.").put("face", "plate:offer").put("goods", JSONArray()).put("more", JSONArray().put(Offers.row("set", "Use as wallpaper", "image")))) { x ->
                finish(); if (x == "set") Thread { runCatching { bytes.inputStream().use { android.app.WallpaperManager.getInstance(s).setStream(it) }; s.store().edit().putString("wall", "photo").apply(); s.wall() }.onFailure { Log.w(Shell.TAG, "wall: $it") } }.start() } }
        }.onFailure { Log.w(Shell.TAG, "wall: $it"); runOnUiThread { finish() } } }.start() }
}
