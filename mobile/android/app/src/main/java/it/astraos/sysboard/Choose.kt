package it.astraos.sysboard

import android.app.Activity
import android.content.ClipData
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Environment
import android.provider.ContactsContract
import android.provider.ContactsContract.CommonDataKinds as Kind
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.provider.MediaStore
import android.util.Log
import android.webkit.MimeTypeMap
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Another app asks for photos, files, a folder, a person or a place to keep something. Our own page for that is an app
 * (it.astraos.choose); what is chosen there goes on as an address that only the app that asked can open.
 */
class Choose : Activity() {
    companion object {
        const val PAGE = "it.astraos.choose"; private const val FILES = "com.android.externalstorage.documents"
        val ASKS = setOf(Intent.ACTION_OPEN_DOCUMENT, Intent.ACTION_CREATE_DOCUMENT, Intent.ACTION_OPEN_DOCUMENT_TREE, Intent.ACTION_GET_CONTENT, MediaStore.ACTION_PICK_IMAGES)
        private val families = mapOf(
            "image" to listOf("png", "jpg", "jpeg", "webp", "gif", "bmp", "heic", "heif", "avif", "dng"), "video" to listOf("mp4", "mkv", "mov", "webm", "avi", "m4v", "ogv", "3gp"),
            "audio" to listOf("mp3", "flac", "ogg", "opus", "m4a", "wav", "aac", "amr", "mid"), "text" to listOf("txt", "md", "csv", "html", "htm", "xml", "json", "log", "css", "js", "vcf", "ics"))
        /** The endings that belong to what an app takes. Nothing: any file. */
        fun kinds(l: List<String>): List<String>? {
            val o = LinkedHashSet<String>(); for (m in l) { val a = m.substringBefore('/').lowercase(); if (a == "*" || a.isEmpty() || !m.contains('/')) return null
                if (m.endsWith("/*")) o += families[a] ?: return null else { val e = MimeTypeMap.getSingleton().getExtensionFromMimeType(m.lowercase()); if (e != null) o += e; families[a]?.filter { MimeTypeMap.getSingleton().getMimeTypeFromExtension(it) == m.lowercase() }?.let { o += it }; if (e == null && a !in families) return null } }
            return o.toList().ifEmpty { null }
        }
        private val home get() = Environment.getExternalStorageDirectory().path
        /** The name that Android's keeper of files has for a file: "primary:Download/a.pdf". */
        fun id(p: String): String? { val f = File(p).canonicalPath; val h = File(home).canonicalPath; return if (f == h) "primary:" else if (f.startsWith("$h/")) "primary:" + f.substring(h.length + 1) else Regex("/storage/([0-9A-Fa-f-]{4,})(/.*)?").matchEntire(f)?.let { it.groupValues[1] + ":" + it.groupValues[2].drop(1) } }
        fun doc(p: String): Uri? = id(p)?.let { DocumentsContract.buildDocumentUri(FILES, it) }
        private fun path(u: Uri?): String? = runCatching { if (u?.authority != FILES) return null; val i = if (DocumentsContract.isTreeUri(u) && !DocumentsContract.isDocumentUri(null, u)) DocumentsContract.getTreeDocumentId(u) else DocumentsContract.getDocumentId(u); val v = i.substringBefore(':'); (if (v == "primary") home else "/storage/$v") + "/" + i.substringAfter(':') }.getOrNull()
        /** A photo or a film as the collection knows it: so it goes without the place where it was taken. */
        private fun media(c: Context, p: String): Uri? { val t = MimeTypeMap.getSingleton().getMimeTypeFromExtension(p.substringAfterLast('.').lowercase()).orEmpty(); val o = if (t.startsWith("image/")) MediaStore.Images.Media.EXTERNAL_CONTENT_URI else if (t.startsWith("video/")) MediaStore.Video.Media.EXTERNAL_CONTENT_URI else return null
            return c.contentResolver.query(o, arrayOf("_id"), "_data=?", arrayOf(File(p).canonicalPath), null)?.use { q -> if (q.moveToFirst()) ContentUris.withAppendedId(o, q.getLong(0)) else null } }
    }
    private var saving = false; private var folder = false; private var person: String? = null; private var most = Int.MAX_VALUE
    override fun onCreate(b: Bundle?) { super.onCreate(b); setResult(RESULT_CANCELED); if (b == null) runCatching { ask("") }.onFailure { Log.w(Shell.TAG, "choose: $it"); finish() } }
    private fun ask(title: String) {
        val i = intent; val q = JSONObject().put("from", path(i.getParcelableExtra(DocumentsContract.EXTRA_INITIAL_URI, Uri::class.java))?.let { if (File(it).isDirectory) it else File(it).parent } ?: "~").put("name", "").put("title", title).put("yes", "").put("filters", JSONArray()).put("filter", 0)
        saving = i.action == Intent.ACTION_CREATE_DOCUMENT; folder = i.action == Intent.ACTION_OPEN_DOCUMENT_TREE; val t = i.type ?: runCatching { i.data?.let(contentResolver::getType) }.getOrNull() ?: ""
        if (i.action == Intent.ACTION_PICK && (t.startsWith("vnd.android.cursor.dir/") || i.data?.authority == ContactsContract.AUTHORITY) && !t.endsWith("/image") && !t.endsWith("/video")) { person = when { "phone" in t || "phone" in "${i.data}" -> "phones"; "email" in t || "email" in "${i.data}" -> "mails"; else -> "" }; q.put("people", person) }
        else {
            val want = i.getStringArrayExtra(Intent.EXTRA_MIME_TYPES)?.toList()?.takeIf { it.isNotEmpty() } ?: listOf(if (t.endsWith("dir/image")) "image/*" else if (t.endsWith("dir/video")) "video/*" else if (i.action == MediaStore.ACTION_PICK_IMAGES && t.isEmpty()) "photos/*" else t.ifEmpty { "*/*" })
            val k = if (want == listOf("photos/*") || want.toSet() == setOf("image/*", "video/*")) families["image"]!! + families["video"]!! else kinds(want)
            if (i.action == MediaStore.ACTION_PICK_IMAGES) most = i.getIntExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, 1); val many = i.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE, false) || i.action == MediaStore.ACTION_PICK_IMAGES && most > 1
            if (saving) q.put("name", (i.getStringExtra(Intent.EXTRA_TITLE) ?: "").replace('/', '-')); q.put("many", many); if (k != null && !saving && !folder) q.put("filters", JSONArray().put(JSONObject().put("name", "").put("kinds", JSONArray(k))))
        }
        q.put("saving", saving).put("folder", folder)
        startActivityForResult(Intent("it.astraos.action.CHOOSE").setClassName(PAGE, "it.astraos.player.Give").putExtra("wants", q.toString()), 1)
    }
    override fun onActivityResult(n: Int, r: Int, d: Intent?) {
        val l = runCatching { JSONArray(d?.getStringExtra("files") ?: "[]").let { a -> List(a.length()) { a.getString(it) } } }.getOrDefault(listOf()).take(most); if (r != RESULT_OK || l.isEmpty()) { finish(); return }
        Thread { val o = runCatching { if (person != null) listOf(someone(l[0])) else if (folder) listOf(tree(l[0]) ?: return@Thread runOnUiThread { ask("Choose another folder") }) else if (saving) listOf(fresh(l[0])) else l.mapNotNull(::given) }.onFailure { Log.w(Shell.TAG, "choose: $it") }.getOrDefault(listOf())
            runOnUiThread { if (o.isNotEmpty()) { val w = Intent().setData(o[0]); w.clipData = ClipData.newRawUri("", o[0]).also { c -> o.drop(1).forEach { c.addItem(ClipData.Item(it)) } }
                val docs = person == null && intent.action != Intent.ACTION_PICK && intent.action != MediaStore.ACTION_PICK_IMAGES && intent.action != Intent.ACTION_GET_CONTENT
                w.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or (if (person == null) Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION else 0) or (if (docs) Intent.FLAG_GRANT_WRITE_URI_PERMISSION else 0) or (if (folder) Intent.FLAG_GRANT_PREFIX_URI_PERMISSION else 0)); setResult(RESULT_OK, w) }; finish() }
        }.start()
    }
    private fun given(p: String): Uri? = (if (intent.action == Intent.ACTION_OPEN_DOCUMENT) null else media(this, p)) ?: doc(p)
    /** Folders that hold everything, or what belongs to other apps, are not given away as a whole: the keeper of files says which. */
    private fun tree(p: String): Uri? { val u = doc(p) ?: return null; val f = contentResolver.query(u, arrayOf(Document.COLUMN_FLAGS), null, null, null)?.use { if (it.moveToFirst()) it.getInt(0) else 0 } ?: 0; return if (f and Document.FLAG_DIR_BLOCKS_OPEN_DOCUMENT_TREE != 0) null else DocumentsContract.buildTreeDocumentUri(FILES, id(p)) }
    private fun fresh(p: String): Uri { val f = File(p); if (f.exists()) return doc(p)!!.also { contentResolver.openOutputStream(it, "wt")?.close() }; return DocumentsContract.createDocument(contentResolver, doc(f.parent!!)!!, intent.type?.takeIf { '*' !in it } ?: "application/octet-stream", f.name)!! }
    /** "person:ID|number" → the line of the contacts that says so. */
    private fun someone(s: String): Uri { val c = s.removePrefix("person:").substringBefore('|').toLong(); val v = s.substringAfter('|', "")
        if (person == "phones" || person == "mails") contentResolver.query(if (person == "phones") Kind.Phone.CONTENT_URI else Kind.Email.CONTENT_URI, arrayOf("_id", "data1"), "contact_id=?", arrayOf("$c"), null)?.use { while (it.moveToNext()) if (it.getString(1) == v) return ContentUris.withAppendedId(ContactsContract.Data.CONTENT_URI, it.getLong(0)) }
        val u = ContentUris.withAppendedId(ContactsContract.Contacts.CONTENT_URI, c); return ContactsContract.Contacts.getLookupUri(contentResolver, u) ?: u }
}
