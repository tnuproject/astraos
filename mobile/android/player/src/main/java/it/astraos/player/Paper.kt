package it.astraos.player

import android.graphics.Bitmap
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import java.io.File
import java.io.StringReader
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipOutputStream
import javax.xml.parsers.DocumentBuilderFactory
import org.json.JSONObject
import org.w3c.dom.Element
import org.xml.sax.InputSource

/** PDFs and archives: what a computer has programs for. */
object Paper {
    private fun <T> open(p: String, f: (PdfRenderer) -> T): T = try { ParcelFileDescriptor.open(File(p), ParcelFileDescriptor.MODE_READ_ONLY).use { d -> PdfRenderer(d).use(f) } } catch (e: SecurityException) { throw Exception("password") }
    fun about(p: String) = open(p) { r -> r.openPage(0).use { JSONObject().put("count", r.pageCount).put("w", it.width).put("h", it.height) } }
    fun page(p: String, at: Int, to: String, wide: Int) = open(p) { r -> r.openPage(at).use { g -> val b = Bitmap.createBitmap(wide, maxOf(1, wide * g.height / g.width), Bitmap.Config.ARGB_8888); b.eraseColor(-1); g.render(b, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY); val t = File("$to.part"); t.outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }; t.renameTo(File(to)) } }
    fun pack(l: List<File>, to: File) = ZipOutputStream(to.outputStream().buffered()).use { z -> for (f in l) { val from = f.parentFile!!; for (x in f.walkTopDown()) { val n = x.relativeTo(from).path; if (x.isDirectory) z.putNextEntry(ZipEntry("$n/")) else { z.putNextEntry(ZipEntry(n).apply { time = x.lastModified() }); x.inputStream().use { it.copyTo(z) } }; z.closeEntry() } } }
    /** A book (EPUB) is unpacked into this folder; who wrote it and what it looks like. */
    fun book(f: File, to: File): JSONObject {
        try { unpack(f, to) } catch (e: Exception) { to.deleteRecursively(); throw e }
        fun xml(x: File) = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }.newDocumentBuilder().apply { setEntityResolver { _, _ -> InputSource(StringReader("")) } }.parse(x).documentElement
        fun Element.all(n: String) = getElementsByTagNameNS("*", n).let { l -> List(l.length) { l.item(it) as Element } }
        try {
            // (what a shop has locked cannot be read; fonts that are only veiled can, the letters are then others)
            File(to, "META-INF/encryption.xml").takeIf { it.isFile }?.let { x -> if (xml(x).all("EncryptionMethod").any { m -> m.getAttribute("Algorithm").let { !it.contains("idpf.org/2008/embedding") && !it.contains("ns.adobe.com/pdf/enc") } }) throw Exception("locked") }
            val at = xml(File(to, "META-INF/container.xml")).all("rootfile").first().getAttribute("full-path"); val o = xml(File(to, at)); val dir = File(to, at).parentFile!!; val items = o.all("item")
            fun one(n: String) = o.all(n).firstOrNull()?.textContent?.trim()?.replace(Regex("\\s+"), " ") ?: ""
            val c = items.firstOrNull { "cover-image" in it.getAttribute("properties").split(" ") } ?: o.all("meta").firstOrNull { it.getAttribute("name") == "cover" }?.getAttribute("content")?.let { id -> items.firstOrNull { it.getAttribute("id") == id } } ?: items.firstOrNull { it.getAttribute("media-type").startsWith("image/") && it.getAttribute("href").contains("cover", true) }
            val p = c?.takeIf { it.getAttribute("media-type").startsWith("image/") }?.let { File(dir, android.net.Uri.decode(it.getAttribute("href"))).canonicalFile }?.takeIf { it.isFile && it.path.startsWith(to.canonicalPath + "/") }
            return JSONObject().put("title", one("title").ifEmpty { f.nameWithoutExtension }).put("by", o.all("creator").map { it.textContent.trim() }.filter { it.isNotEmpty() }.distinct().take(3).joinToString(", ")).put("lang", one("language")).put("about", one("description").replace(Regex("<[^>]*>"), "").trim()).put("cover", p?.path ?: "")
        } catch (e: Exception) { to.deleteRecursively(); throw if (e.message == "locked") e else Exception("no book") }
    }
    fun unpack(f: File, to: File) = ZipFile(f).use { z -> val top = to.canonicalPath + "/"; for (e in z.entries()) { val x = File(to, e.name); if (!(x.canonicalPath + "/").startsWith(top)) throw Exception("The archive has files that would lie outside its folder"); if (e.isDirectory) x.mkdirs() else { x.parentFile?.mkdirs(); z.getInputStream(e).use { i -> x.outputStream().use { i.copyTo(it) } } } } }
}
