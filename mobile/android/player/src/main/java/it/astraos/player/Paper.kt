package it.astraos.player

import android.graphics.Bitmap
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import java.io.File
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipOutputStream
import org.json.JSONObject

/** PDFs and archives: what a computer has programs for. */
object Paper {
    private fun <T> open(p: String, f: (PdfRenderer) -> T): T = try { ParcelFileDescriptor.open(File(p), ParcelFileDescriptor.MODE_READ_ONLY).use { d -> PdfRenderer(d).use(f) } } catch (e: SecurityException) { throw Exception("password") }
    fun about(p: String) = open(p) { r -> r.openPage(0).use { JSONObject().put("count", r.pageCount).put("w", it.width).put("h", it.height) } }
    fun page(p: String, at: Int, to: String, wide: Int) = open(p) { r -> r.openPage(at).use { g -> val b = Bitmap.createBitmap(wide, maxOf(1, wide * g.height / g.width), Bitmap.Config.ARGB_8888); b.eraseColor(-1); g.render(b, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY); val t = File("$to.part"); t.outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }; t.renameTo(File(to)) } }
    fun pack(l: List<File>, to: File) = ZipOutputStream(to.outputStream().buffered()).use { z -> for (f in l) { val from = f.parentFile!!; for (x in f.walkTopDown()) { val n = x.relativeTo(from).path; if (x.isDirectory) z.putNextEntry(ZipEntry("$n/")) else { z.putNextEntry(ZipEntry(n).apply { time = x.lastModified() }); x.inputStream().use { it.copyTo(z) } }; z.closeEntry() } } }
    fun unpack(f: File, to: File) = ZipFile(f).use { z -> val top = to.canonicalPath + "/"; for (e in z.entries()) { val x = File(to, e.name); if (!(x.canonicalPath + "/").startsWith(top)) throw Exception("The archive has files that would lie outside its folder"); if (e.isDirectory) x.mkdirs() else { x.parentFile?.mkdirs(); z.getInputStream(e).use { i -> x.outputStream().use { i.copyTo(it) } } } } }
}
