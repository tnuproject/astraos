package it.astraos.sysboard

import android.app.UiModeManager
import android.app.WallpaperManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.BitmapDrawable
import android.util.Log
import kotlin.math.roundToInt

/**
 * The picture behind everything. Ours come light or dark with the rest: some are stored, some are described in a few lines and painted
 * in the size of the screen (crates/gfx/src/art.rs). What somebody has chosen from the photos, or an app of Android has set, stays as it is.
 */
class Walls(private val sh: Shell) {
    private val all = WallpaperManager.FLAG_SYSTEM or WallpaperManager.FLAG_LOCK
    private val m get() = WallpaperManager.getInstance(sh)!!
    private val files by lazy { sh.assets.list("astra/wallpapers") ?: arrayOf() }
    val names by lazy { (listOf(FIRST) + files.filter { it.endsWith(".art") }.map { it.removeSuffix(".art") }.sorted() + files.filter { "_dark." in it }.map { it.substringBefore("_dark.") }.sorted()).distinct() }
    private var was: Boolean? = null
    fun dark() = sh.getSystemService(UiModeManager::class.java)?.nightMode != UiModeManager.MODE_NIGHT_NO
    /** Which of ours it is, or nothing. Android counts the pictures it is given: another number, and somebody else has set one since. */
    fun on(): String? {
        val s = sh.store(); val id = runCatching { m.getWallpaperId(WallpaperManager.FLAG_SYSTEM) }.getOrDefault(0); val n = s.getString("wall", null)?.substringBefore("_dark.")?.substringBefore("_light.")
        if (n == null) { s.edit().putString("wall", FIRST).putInt("wall.id", id).apply(); return FIRST }; if (n !in names) return null
        if (!s.contains("wall.id")) s.edit().putInt("wall.id", id).apply(); return if (id <= 0 || id == s.getInt("wall.id", id)) n else null
    }
    /** One of ours, in this size. */
    fun draw(n: String, dark: Boolean, w: Int, h: Int): Bitmap? {
        if ("$n.art" in files) { val t = sh.assets.open("astra/wallpapers/$n.art").use { it.readBytes().decodeToString() }; val p = Rom.art(t, dark, w, h) ?: return null; return Bitmap.createBitmap(p, w, h, Bitmap.Config.ARGB_8888) }
        val f = files.firstOrNull { it.startsWith(if (dark) "${n}_dark." else "${n}_light.") } ?: return null
        val b = sh.assets.open("astra/wallpapers/$f").use { BitmapFactory.decodeStream(it, null, BitmapFactory.Options().apply { inSampleSize = if (h < 900) 2 else 1 }) } ?: return null; return cut(b, w, h)
    }
    private fun cut(b: Bitmap, w: Int, h: Int): Bitmap { val k = maxOf(w.toFloat() / b.width, h.toFloat() / b.height); val ww = (w / k).roundToInt().coerceIn(1, b.width); val hh = (h / k).roundToInt().coerceIn(1, b.height); return Bitmap.createScaledBitmap(Bitmap.createBitmap(b, (b.width - ww) / 2, (b.height - hh) / 2, ww, hh), w, h, true) }
    /** What is chosen comes on the screen. */
    @Synchronized fun show() { val d = dark(); was = d; val n = on()
        val b = if (n != null) draw(n, d, sh.w, sh.h) else runCatching { if (m.wallpaperInfo == null) (m.drawable as? BitmapDrawable)?.bitmap?.let { cut(it, sh.w, sh.h) } else null }.getOrNull() ?: draw(FIRST, d, sh.w, sh.h); sh.picture("wall", b ?: return) }
    /** Light or dark has changed: ours change with it. */
    fun turn() { if (was == null || was == dark()) return; was = dark(); if (on() != null) Thread { runCatching { show() }.onFailure { Log.w(Shell.TAG, "wall: $it") } }.start() }
    /** One of ours, from now on. What Android draws by itself gets it as well. */
    @Synchronized fun take(n: String) { if (n !in names) return; val d = dark(); val b = draw(n, d, sh.w, sh.h) ?: return; was = d; sh.picture("wall", b); val id = m.setBitmap(b, null, true, all); sh.store().edit().putString("wall", n).putInt("wall.id", id).apply() }
    /** A picture of somebody's own. */
    @Synchronized fun photo(i: java.io.InputStream) { m.setStream(i, null, true, all); sh.store().edit().putString("wall", "photo").remove("wall.id").apply(); show() }
    companion object { const val FIRST = "wallpaper" }
}
