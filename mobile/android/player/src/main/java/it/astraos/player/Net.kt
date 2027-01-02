package it.astraos.player

import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.ConnectException
import java.net.HttpURLConnection
import java.net.NoRouteToHostException
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException

/** What an app asks of the web (`http.get` and the like, and the pictures it shows from there): as the phone goes there, with its
 *  certificates, its proxy and its VPN. A question of `Hands`, so it is asked on a thread of its own. */
object Net {
    fun go(w: JSONObject): Any = try { ask(w) } catch (e: UnknownHostException) { throw Exception("There is no connection to the internet") } catch (e: ConnectException) { throw Exception("There is no connection to the internet") } catch (e: NoRouteToHostException) { throw Exception("There is no connection to the internet") } catch (e: SocketTimeoutException) { throw Exception("The answer took too long") }

    private fun ask(w: JSONObject): Any {
        var url = URL(w.getString("url")); val first = url; var body = if (w.has("body")) w.getString("body").toByteArray() else null; var how = w.optString("how").uppercase().ifEmpty { if (body != null) "POST" else "GET" }
        val to = w.optString("to").takeIf { it.isNotEmpty() }?.let { File(it) }; val most = w.optLong("most"); val had = to?.length() ?: 0L; val wait = (w.optDouble("wait", 30.0) * 1000).toLong().coerceIn(1000, 600_000); val end = System.currentTimeMillis() + wait
        val jar = JSONObject(); val heads = w.getJSONArray("headers").let { l -> List(l.length()) { l.getJSONArray(it).let { h -> h.getString(0) to h.getString(1) } } }
        repeat(12) {
            if (url.protocol != "https" && url.protocol != "http") throw Exception("This is not a valid web address"); val left = (end - System.currentTimeMillis()).coerceAtLeast(500).toInt()
            val c = url.openConnection() as HttpURLConnection; var done = false; try {
                c.instanceFollowRedirects = false; c.connectTimeout = left.coerceAtMost(20_000); c.readTimeout = left; c.useCaches = false
                // (what proves who somebody is does not go on to another house)
                for ((k, v) in heads) if (url.host == first.host || !k.equals("Authorization", true) && !k.equals("Cookie", true)) if (body != null || !k.equals("Content-Type", true)) c.setRequestProperty(k, v)
                if (to != null) { c.setRequestProperty("Accept-Encoding", "identity"); if (had > 0) c.setRequestProperty("Range", "bytes=$had-") }
                c.requestMethod = how; body?.let { b -> c.doOutput = true; c.outputStream.use { o -> o.write(b) } }
                // (what the site wants to be reminded of: some give a film only to whoever was on its page)
                c.headerFields.entries.filter { it.key.equals("Set-Cookie", true) }.flatMap { it.value }.forEach { s -> s.substringBefore(';').let { jar.put(it.substringBefore('=').trim(), it.substringAfter('=', "").trim()) } }
                val n = c.responseCode; val on = if (n in listOf(301, 302, 303, 307, 308)) c.getHeaderField("Location") else null
                if (on != null) { url = URL(url, on); if (n <= 303 && how != "GET" && how != "HEAD") { how = "GET"; body = null }; return@repeat }
                if (to != null) { save(c, n, to, had, most); done = true; return true }
                val b = (if (n >= 400) c.errorStream else c.inputStream)?.use { it.readBytes() } ?: ByteArray(0); done = true
                return JSONObject().put("status", n).put("ok", n in 200..299).put("type", c.contentType ?: "").put("text", String(b, Charsets.UTF_8)).put("url", "$url").put("cookies", jar)
            } finally { if (!done) c.disconnect() } // (else the way stays open for the next question)
        }
        throw Exception("The address leads round in a circle")
    }

    /** Goes on where an earlier try ended, if the other side can do that. */
    private fun save(c: HttpURLConnection, n: Int, to: File, had: Long, most: Long) {
        if (n == 416 && had > 0) { to.delete(); throw Exception("The download failed") }; if (n !in 200..299) throw Exception("The server answers $n")
        val more = n == 206; val size = c.contentLengthLong; val all = if (size < 0) 0 else size + if (more) had else 0; if (most > 0 && all > most) throw Exception("This is too large"); val note = File("$to.all"); if (all > 0) note.writeText("$all")
        var got = if (more) had else 0L; FileOutputStream(to, more).use { o -> c.inputStream.use { i -> val b = ByteArray(65536); while (true) { val k = i.read(b); if (k < 0) break; o.write(b, 0, k); got += k; if (most > 0 && got > most) { to.delete(); throw Exception("This is too large") } } } }
        if (all > 0 && got != all) throw Exception("The download failed")
    }
}
