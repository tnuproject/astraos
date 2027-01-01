package it.astraos.my

import android.Manifest
import android.content.ContentResolver
import android.content.ContentUris
import android.database.ContentObserver
import android.graphics.Bitmap
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.util.Size
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream

/** The gallery, for the computer: it asks for what it does not have yet. */
object Photos {
    val NEEDS = if (Build.VERSION.SDK_INT >= 34) arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) else if (Build.VERSION.SDK_INT == 33) arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO) else arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
    /** All of them, or those the person has chosen. */
    fun may() = NEEDS.any { may(it) }
    private val ALL = MediaStore.Files.getContentUri("external")
    private var watching = false; private val say = Runnable { if (may()) { Phone.hi(true) } }; private val main = android.os.Handler(android.os.Looper.getMainLooper())
    /** A new picture is there: the computer hears of it a moment later. */
    fun start() { if (watching || !may()) return; watching = true; Hub.app.contentResolver.registerContentObserver(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, true, object : ContentObserver(main) { override fun onChange(self: Boolean) { main.removeCallbacks(say); main.postDelayed(say, 4000) } }) }
    private const val KINDS = "(${MediaStore.Files.FileColumns.MEDIA_TYPE} IN (${MediaStore.Files.FileColumns.MEDIA_TYPE_IMAGE},${MediaStore.Files.FileColumns.MEDIA_TYPE_VIDEO}))"
    /** (What came from a computer does not go back there as a picture of the phone.) */
    private val OTHERS = if (Build.VERSION.SDK_INT >= 29) " AND (relative_path IS NULL OR relative_path NOT LIKE '${Album.DIR}/%')" else ""
    /** Those added at `since` (seconds) or later, 200 at a time, in the order they came; `after`: the last one that was had. */
    fun list(since: Long, after: Long): JSONObject { val l = JSONArray(); val f = MediaStore.Files.FileColumns._ID; val a = MediaStore.Files.FileColumns.DATE_ADDED; val q = Bundle().apply { putString(ContentResolver.QUERY_ARG_SQL_SELECTION, "$KINDS$OTHERS AND ($a > ? OR ($a = ? AND $f > ?))"); putStringArray(ContentResolver.QUERY_ARG_SQL_SELECTION_ARGS, arrayOf("$since", "$since", "$after")); putString(ContentResolver.QUERY_ARG_SQL_SORT_ORDER, "$a ASC, $f ASC"); putInt(ContentResolver.QUERY_ARG_LIMIT, 201) }
        Hub.app.contentResolver.query(ALL, arrayOf(f, MediaStore.Files.FileColumns.DISPLAY_NAME, a, MediaStore.Files.FileColumns.DATE_MODIFIED, MediaStore.Files.FileColumns.SIZE, MediaStore.Files.FileColumns.MIME_TYPE, "bucket_display_name"), q, null)?.use { c -> while (c.moveToNext() && l.length() < 201) l.put(JSONObject().put("id", c.getLong(0)).put("name", c.getString(1) ?: "").put("added", c.getLong(2)).put("time", c.getLong(3)).put("size", c.getLong(4)).put("kind", c.getString(5) ?: "").put("album", c.getString(6) ?: "")) }
        val more = l.length() > 200; if (more) l.remove(200); return JSONObject().put("list", l).put("more", more) }
    fun open(id: Long, small: Boolean): Pair<InputStream, Long>? = runCatching { val r = Hub.app.contentResolver; val u = ContentUris.withAppendedId(ALL, id)
        if (small && Build.VERSION.SDK_INT >= 29) { val b = ByteArrayOutputStream(); r.loadThumbnail(u, Size(320, 320), null).compress(Bitmap.CompressFormat.JPEG, 80, b); return ByteArrayInputStream(b.toByteArray()) to b.size().toLong() }
        val n = r.openAssetFileDescriptor(u, "r")!!.use { it.length }; r.openInputStream(u)!! to n }.onFailure { Log.w("photo", it) }.getOrNull()
}
