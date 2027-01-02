package it.astraos.player

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.media.ExifInterface
import android.media.MediaScannerConnection
import android.net.Uri
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import androidx.media3.common.Effect
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.ChannelMixingAudioProcessor
import androidx.media3.common.audio.ChannelMixingMatrix
import androidx.media3.common.audio.SonicAudioProcessor
import androidx.media3.common.util.UnstableApi
import androidx.media3.effect.BitmapOverlay
import androidx.media3.effect.OverlayEffect
import androidx.media3.effect.Presentation
import androidx.media3.effect.RgbMatrix
import androidx.media3.effect.SpeedChangeEffect
import androidx.media3.effect.TextureOverlay
import androidx.media3.transformer.Composition
import androidx.media3.transformer.EditedMediaItem
import androidx.media3.transformer.EditedMediaItemSequence
import androidx.media3.transformer.Effects
import androidx.media3.transformer.ExportException
import androidx.media3.transformer.ExportResult
import androidx.media3.transformer.ProgressHolder
import androidx.media3.transformer.Transformer
import com.google.common.collect.ImmutableList
import java.io.File
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ExecutionException
import org.json.JSONArray
import org.json.JSONObject

/** The colours of a film: what each of the three becomes, from the three there were and a little that is added (4 x 4, by columns). */
@UnstableApi
class Tint(l: JSONArray) : RgbMatrix {
    private val m = FloatArray(16) { i -> if (i < l.length()) l.getDouble(i).toFloat() else if (i % 5 == 0) 1f else 0f }
    override fun getMatrix(us: Long, hdr: Boolean) = m
}

/**
 * Makes one film out of several, for the clients that put something of one's own somewhere: pieces of films and photos one after the
 * other, faster or slower, in other colours, with words and signs on it and a song below. Media3, Apache-2.0.
 *
 * {parts: [{path, from, to, photo}], speed, tint: [16], over: [{text, x, y, size, color, back, turn} or {line: [[x, y]], size, color}], song, songFrom, loud, songLoud, wide, high, to}
 * {do: "photo", path, turned, tint, over, wide, high, to}: the same with one photo, which stays one (JPEG).
 */
@UnstableApi
class Cut : Hands.More {
    @Volatile private var now: Transformer? = null
    override fun ask(w: JSONObject): Any? = when (w.optString("do")) {
        "far" -> { val f = CompletableFuture<Int>(); Hands.main.post { val h = ProgressHolder(); val t = now; f.complete(if (t != null && t.getProgress(h) == Transformer.PROGRESS_STATE_AVAILABLE) h.progress else 0) }; f.get() }
        "stop" -> { Hands.main.post { now?.cancel(); now = null; done?.completeExceptionally(Exception("stopped")) }; true }
        "photo" -> photo(w)
        else -> make(w)
    }
    private var done: CompletableFuture<Boolean>? = null
    /** As loud as wanted, in two channels. */
    private fun loud(v: Float): AudioProcessor = ChannelMixingAudioProcessor().apply { putChannelMixingMatrix(ChannelMixingMatrix(1, 2, floatArrayOf(v, v))); putChannelMixingMatrix(ChannelMixingMatrix(2, 2, floatArrayOf(v, 0f, 0f, v))) }
    private fun uri(p: String) = if (p.startsWith("/")) Uri.fromFile(File(p)) else Uri.parse(p)

    private fun make(w: JSONObject): Any {
        val wide = w.optInt("wide", 1080); val high = w.optInt("high", 1920); val speed = w.optDouble("speed", 1.0).toFloat(); val to = File(w.getString("to")); to.parentFile?.mkdirs(); to.delete()
        val loud = w.optDouble("loud", 1.0).toFloat(); val parts = w.getJSONArray("parts"); val song = w.optString("song"); var long = 0.0; val sheet = w.optJSONArray("over")?.takeIf { it.length() > 0 }?.let { draw(it, wide, high) }
        val looks = ArrayList<Effect>().apply { if (speed != 1f) add(SpeedChangeEffect(speed)); add(Presentation.createForWidthAndHeight(wide, high, Presentation.LAYOUT_SCALE_TO_FIT_WITH_CROP)); w.optJSONArray("tint")?.let { add(Tint(it)) }; sheet?.let { add(OverlayEffect(ImmutableList.of<TextureOverlay>(BitmapOverlay.createStaticBitmapOverlay(it)))) } }
        val l = List(parts.length()) { i -> val p = parts.getJSONObject(i); val photo = p.optBoolean("photo"); val from = p.optDouble("from", 0.0); val end = p.optDouble("to", 0.0); val m = MediaItem.Builder().setUri(uri(p.getString("path")))
            if (photo) { m.setImageDurationMs(((end - from).takeIf { it > 0 } ?: 3.0).times(1000).toLong()); m.setMimeType(MimeTypes.IMAGE_JPEG) } else if (from > 0 || end > 0) m.setClippingConfiguration(MediaItem.ClippingConfiguration.Builder().setStartPositionMs((from * 1000).toLong()).apply { if (end > 0) setEndPositionMs((end * 1000).toLong()) }.build())
            long += (end - from).coerceAtLeast(0.0) / speed
            val sounds = ArrayList<AudioProcessor>().apply { if (speed != 1f) add(SonicAudioProcessor().apply { setSpeed(speed) }); add(loud(loud)) }
            EditedMediaItem.Builder(m.build()).setEffects(Effects(sounds, looks)).setRemoveAudio(loud <= 0f).apply { if (photo) setFrameRate(30) }.build() }
        val rows = ArrayList<EditedMediaItemSequence>(); rows.add(EditedMediaItemSequence.Builder(l).build())
        if (song.isNotEmpty()) { val at = (w.optDouble("songFrom", 0.0) * 1000).toLong(); val m = MediaItem.Builder().setUri(uri(song)).setClippingConfiguration(MediaItem.ClippingConfiguration.Builder().setStartPositionMs(at).build()).build()
            rows.add(EditedMediaItemSequence.Builder(EditedMediaItem.Builder(m).setRemoveVideo(true).setEffects(Effects(listOf(loud(w.optDouble("songLoud", 0.8).toFloat())), emptyList())).build()).setIsLooping(true).build()) }
        val f = CompletableFuture<Boolean>(); done = f; Hands.main.post { runCatching {
            val t = Transformer.Builder(Hands.app).setVideoMimeType(MimeTypes.VIDEO_H264).setAudioMimeType(MimeTypes.AUDIO_AAC).addListener(object : Transformer.Listener {
                override fun onCompleted(c: Composition, r: ExportResult) { f.complete(true) }
                override fun onError(c: Composition, r: ExportResult, e: ExportException) { android.util.Log.w("Lyra", "film: ${e.errorCodeName} ${e.cause}"); f.completeExceptionally(Exception("The film could not be made (${e.errorCodeName})")) }
            }).build(); now = t; t.start(Composition.Builder(rows).build(), to.path) }.onFailure { f.completeExceptionally(it) } }
        try { f.get() } catch (e: ExecutionException) { to.delete(); throw Exception(e.cause?.message ?: "$e") } finally { now = null }
        if (w.optBoolean("keep")) MediaScannerConnection.scanFile(Hands.app, arrayOf(to.path), null, null); return to.path
    }

    /** One photo with its colours, words and lines, filling the given shape. `turned`: left and right change places, as in a mirror. */
    private fun photo(w: JSONObject): Any {
        val wide = w.optInt("wide", 1080); val high = w.optInt("high", 1920); val from = w.getString("path"); val to = File(w.getString("to")); to.parentFile?.mkdirs()
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }; BitmapFactory.decodeFile(from, size); if (size.outWidth <= 0) throw Exception("This is not a picture")
        var n = 1; while (minOf(size.outWidth, size.outHeight) / (n * 2) >= minOf(wide, high)) n *= 2
        val b = BitmapFactory.decodeFile(from, BitmapFactory.Options().apply { inSampleSize = n }) ?: throw Exception("This is not a picture")
        val how = runCatching { ExifInterface(from).getAttributeInt(ExifInterface.TAG_ORIENTATION, 1) }.getOrDefault(1); val turn = when (how) { 3, 4 -> 180f; 5, 6 -> 90f; 7, 8 -> 270f; else -> 0f }; val flip = (how == 2 || how == 4 || how == 5 || how == 7) != w.optBoolean("turned")
        val lies = turn == 90f || turn == 270f; val bw = (if (lies) b.height else b.width).toFloat(); val bh = (if (lies) b.width else b.height).toFloat(); val k = maxOf(wide / bw, high / bh)
        val m = Matrix().apply { postTranslate(-b.width / 2f, -b.height / 2f); postRotate(turn); if (flip) postScale(-1f, 1f); postScale(k, k); postTranslate(wide / 2f, high / 2f) }
        val o = Bitmap.createBitmap(wide, high, Bitmap.Config.ARGB_8888); val c = Canvas(o); c.drawColor(0xff000000.toInt()); val p = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
        w.optJSONArray("tint")?.takeIf { it.length() == 16 }?.let { l -> fun a(row: Int, col: Int) = l.getDouble(col * 4 + row).toFloat()
            p.colorFilter = ColorMatrixColorFilter(ColorMatrix(FloatArray(20) { i -> val row = i / 5; val col = i % 5; if (row == 3) (if (col == 3) 1f else 0f) else if (col < 3) a(row, col) else if (col == 4) a(row, 3) * 255f else 0f })) }
        c.drawBitmap(b, m, p); b.recycle(); w.optJSONArray("over")?.takeIf { it.length() > 0 }?.let { c.drawBitmap(draw(it, wide, high), 0f, 0f, null) }
        val t = File("${to.path}.part"); t.outputStream().use { o.compress(Bitmap.CompressFormat.JPEG, 92, it) }; if (!t.renameTo(to)) throw Exception("It cannot be kept"); return to.path
    }

    /** Words and signs, as they were laid on the picture: places from 0 to 1, the size of a letter as a part of the width. */
    private fun draw(l: JSONArray, wide: Int, high: Int): Bitmap {
        val b = Bitmap.createBitmap(wide, high, Bitmap.Config.ARGB_8888); val c = Canvas(b)
        for (i in 0 until l.length()) { val o = l.getJSONObject(i); val d = o.optJSONArray("line"); if (d != null) { line(c, d, o, wide, high); continue }; val p = TextPaint(Paint.ANTI_ALIAS_FLAG); p.textSize = (o.optDouble("size", 0.07) * wide).toFloat(); p.color = colour(o.optString("color", "#ffffff")); p.typeface = Typeface.create("sans-serif", if (o.optBoolean("thin")) Typeface.NORMAL else Typeface.BOLD)
            val back = o.optString("back"); if (back.isEmpty()) p.setShadowLayer(p.textSize * 0.12f, 0f, p.textSize * 0.03f, 0x90000000.toInt())
            val s = o.getString("text"); val most = (wide * 0.9f).toInt(); val need = s.split("\n").maxOf { p.measureText(it) }.toInt() + 2; val t = StaticLayout.Builder.obtain(s, 0, s.length, p, minOf(most, need)).setAlignment(Layout.Alignment.ALIGN_CENTER).build()
            c.save(); c.translate((o.optDouble("x", 0.5) * wide).toFloat(), (o.optDouble("y", 0.5) * high).toFloat()); c.rotate(o.optDouble("turn", 0.0).toFloat()); c.translate(-t.width / 2f, -t.height / 2f)
            if (back.isNotEmpty()) { val k = p.textSize * 0.32f; val g = Paint(Paint.ANTI_ALIAS_FLAG); g.color = colour(back); c.drawRoundRect(RectF(-k, -k * 0.6f, t.width + k, t.height + k * 0.6f), k, k, g) }
            t.draw(c); c.restore() }
        return b
    }
    /** What was drawn with the finger. */
    private fun line(c: Canvas, d: JSONArray, o: JSONObject, wide: Int, high: Int) {
        if (d.length() == 0) return; val p = Paint(Paint.ANTI_ALIAS_FLAG); p.style = Paint.Style.STROKE; p.strokeCap = Paint.Cap.ROUND; p.strokeJoin = Paint.Join.ROUND; p.strokeWidth = (o.optDouble("size", 0.015) * wide).toFloat(); p.color = colour(o.optString("color", "#ffffff"))
        fun x(i: Int) = (d.getJSONArray(i).getDouble(0) * wide).toFloat()
        fun y(i: Int) = (d.getJSONArray(i).getDouble(1) * high).toFloat()
        val way = Path(); way.moveTo(x(0), y(0)); if (d.length() == 1) way.lineTo(x(0) + 0.1f, y(0)) else for (i in 1 until d.length()) way.lineTo(x(i), y(i)); c.drawPath(way, p)
    }
    private fun colour(s: String) = runCatching { android.graphics.Color.parseColor(s) }.getOrDefault(-1)
}
