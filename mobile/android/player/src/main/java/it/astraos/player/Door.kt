package it.astraos.player

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import java.io.File
import org.json.JSONArray

/** Hands a file on to another app: only the one that was given the address, and only for reading. */
class Door : ContentProvider() {
    override fun onCreate() = true
    private fun file(u: Uri) = File(u.getQueryParameter("f") ?: "")
    override fun getType(u: Uri) = kind(file(u).path)
    override fun openFile(u: Uri, m: String): ParcelFileDescriptor = ParcelFileDescriptor.open(file(u), ParcelFileDescriptor.MODE_READ_ONLY)
    override fun query(u: Uri, p: Array<String>?, s: String?, a: Array<String>?, o: String?): MatrixCursor { val f = file(u); val c = (p ?: arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE, "_data")).filter { it in setOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE, "_data") }; return MatrixCursor(c.toTypedArray(), 1).apply { addRow(c.map { when (it) { OpenableColumns.DISPLAY_NAME -> f.name; OpenableColumns.SIZE -> f.length(); else -> f.path } }) } }
    override fun insert(u: Uri, v: ContentValues?) = null
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
    companion object {
        fun of(c: Context, p: String): Uri = Uri.Builder().scheme("content").authority("${c.packageName}.door").path(File(p).name).appendQueryParameter("f", p).build()
        fun kind(p: String) = MimeTypeMap.getSingleton().getMimeTypeFromExtension(p.substringAfterLast('.', "").lowercase()) ?: "application/octet-stream"
        /** The files that somebody has opened this app with, as paths. What has none is copied to a place of our own. */
        fun taken(c: Context, i: Intent): List<String> {
            Give.word(i)?.let { return listOf(it) }
            i.getStringExtra("files")?.let { s -> val a = runCatching { JSONArray(s) }.getOrDefault(JSONArray()); i.removeExtra("files"); return List(a.length()) { a.getString(it) } }
            val l = ArrayList<Uri>(); when (i.action) { Intent.ACTION_VIEW, Intent.ACTION_EDIT, Intent.ACTION_SENDTO, Intent.ACTION_DIAL -> i.data?.let(l::add); Intent.ACTION_SEND -> i.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)?.let(l::add); Intent.ACTION_SEND_MULTIPLE -> i.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)?.let(l::addAll) }
            return l.mapNotNull { runCatching { path(c, it) }.getOrNull() }
        }
        private fun path(c: Context, u: Uri): String {
            if (u.scheme == "file") return u.path!!; if (u.scheme != "content") return "$u"; var name = u.lastPathSegment?.substringAfterLast('/') ?: "file"
            c.contentResolver.query(u, null, null, null, null)?.use { q -> if (q.moveToFirst()) { val d = q.getColumnIndex("_data"); if (d >= 0) q.getString(d)?.let { if (File(it).canRead()) return it }; val n = q.getColumnIndex(OpenableColumns.DISPLAY_NAME); if (n >= 0) q.getString(n)?.let { name = it } } }
            val t = File(File(c.cacheDir, "opened").apply { mkdirs() }, name.replace('/', '-')); c.contentResolver.openInputStream(u)!!.use { a -> t.outputStream().use { a.copyTo(it) } }; return t.path
        }
    }
}
