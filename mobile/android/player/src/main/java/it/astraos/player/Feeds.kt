package it.astraos.player

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.Log
import android.util.Xml
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.text.SimpleDateFormat
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject
import org.xmlpull.v1.XmlPullParser

/** Where something new comes out now and then (a podcast): it is looked at every few hours, also when the app is closed, and what is
 *  new is said in a notice. The app tells which: `board.ask("feeds", [name:, list: [[id:, name:, url:, art:, last:, when:], …]])`, with
 *  the title of the newest that it knows and when that came out. A tap opens the app with `feed:ID`. */
object Feeds {
    private const val JOB = 71
    private fun store(c: Context) = c.getSharedPreferences("feeds", 0)
    private fun list(c: Context): List<JSONObject> { val a = runCatching { JSONArray(store(c).getString("list", "[]")) }.getOrDefault(JSONArray()); return List(a.length()) { a.getJSONObject(it) } }
    private fun put(c: Context, l: List<JSONObject>) = store(c).edit().putString("list", JSONArray(l).toString()).commit()

    @Synchronized fun keep(c: Context, o: JSONObject) {
        val a = o.optJSONArray("list") ?: JSONArray(); val old = list(c).associateBy { it.optString("id") }
        // (what was said here already is not said again, also if the app has not seen it yet)
        put(c, List(a.length()) { a.getJSONObject(it) }.map { n -> old[n.optString("id")]?.let { b -> if (b.optDouble("when", 0.0) > n.optDouble("when", 0.0)) { n.put("when", b.optDouble("when")); n.put("last", b.optString("last")) }; if (b.optString("url") == n.optString("url")) { n.put("tag", b.optString("tag")); n.put("since", b.optString("since")) } }; n })
        store(c).edit().putString("name", o.optString("name")).apply(); val js = c.getSystemService(JobScheduler::class.java)
        if (a.length() == 0) js.cancel(JOB) else if (js.getPendingJob(JOB) == null) js.schedule(JobInfo.Builder(JOB, ComponentName(c, Round::class.java)).setPeriodic(4 * 3600_000L).setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).setRequiresBatteryNotLow(true).setPersisted(true).build())
    }

    fun look(c: Context, stop: () -> Boolean) {
        for (f in list(c)) { if (stop()) return; try {
            val h = open(f.getString("url"), f) ?: continue; try {
                val n = h.inputStream.use { first(it) } ?: continue; f.put("tag", h.getHeaderField("ETag") ?: ""); f.put("since", h.getHeaderField("Last-Modified") ?: ""); val (name, at) = n; val now = System.currentTimeMillis()
                // (new is what came out later and is called otherwise; what is older than two weeks was only put in order there)
                val new = name.isNotEmpty() && name != f.optString("last") && at > f.optDouble("when", 0.0) * 1000 + 60_000 && at < now + 86_400_000 && now - at < 14 * 86_400_000L
                if (new) { f.put("last", name); f.put("when", at / 1000.0); say(c, f) }; mark(c, f)
            } finally { h.disconnect() }
        } catch (e: Exception) { Log.w("Lyra", "feed: $e") } }
    }
    /** One of them has changed. (The app may have told others in the meantime.) */
    @Synchronized private fun mark(c: Context, f: JSONObject) { val id = f.optString("id"); put(c, list(c).map { if (it.optString("id") == id) f else it }) }

    /** null: nothing has changed there since the last time. */
    private fun open(at: String, f: JSONObject?): HttpURLConnection? {
        var u = URL(at); repeat(6) {
            if (u.protocol != "https" && u.protocol != "http") return null; val h = u.openConnection() as HttpURLConnection; h.instanceFollowRedirects = false; h.connectTimeout = 15_000; h.readTimeout = 20_000; h.setRequestProperty("User-Agent", "astraOS/27 (feeds)")
            f?.optString("tag")?.let { if (it.isNotEmpty()) h.setRequestProperty("If-None-Match", it) }; f?.optString("since")?.let { if (it.isNotEmpty()) h.setRequestProperty("If-Modified-Since", it) }
            val n = h.responseCode; if (n == 200) return h; val to = if (n in listOf(301, 302, 303, 307, 308)) h.getHeaderField("Location") else null; h.disconnect(); u = URL(u, to ?: return null)
        }; return null
    }
    /** The newest stands at the top: what it is called, and when it came out. The rest is not even fetched. */
    private fun first(i: InputStream): Pair<String, Long>? {
        val x = Xml.newPullParser(); x.setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, false); x.setInput(i, null); var on = false; var name = ""; var day = ""
        while (true) {
            val k = x.next(); if (k == XmlPullParser.END_DOCUMENT) break; if (k == XmlPullParser.END_TAG && x.name == "item") return name to date(day); if (k != XmlPullParser.START_TAG) continue
            if (x.name == "item") on = true else if (on && x.name == "title" && name.isEmpty()) name = x.nextText().trim() else if (on && x.name == "pubDate") day = x.nextText().trim()
        }
        return null
    }
    private fun date(s: String): Long = listOf("EEE, d MMM yyyy HH:mm:ss z", "EEE, d MMM yyyy HH:mm z", "d MMM yyyy HH:mm:ss z").firstNotNullOfOrNull { runCatching { SimpleDateFormat(it, Locale.US).parse(s)?.time }.getOrNull() } ?: 0

    private fun say(c: Context, f: JSONObject) {
        val m = c.getSystemService(NotificationManager::class.java); val id = f.optString("id"); val label = c.applicationInfo.loadLabel(c.packageManager)
        m.createNotificationChannel(NotificationChannel("feeds", store(c).getString("name", "").orEmpty().ifEmpty { "$label" }, NotificationManager.IMPORTANCE_DEFAULT))
        val to = PendingIntent.getActivity(c, ("feed$id").hashCode(), Intent(c, Main::class.java).setAction("feed:$id").putExtra("files", JSONArray().put("feed:$id").toString()), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val b = Notification.Builder(c, "feeds").setSmallIcon(android.R.drawable.ic_popup_reminder).setContentTitle(f.optString("name").ifEmpty { "$label" }).setContentText(f.optString("last")).setWhen((f.optDouble("when", 0.0) * 1000).toLong()).setShowWhen(true).setAutoCancel(true).setContentIntent(to).setCategory(Notification.CATEGORY_RECOMMENDATION)
        face(f.optString("art"))?.let { b.setLargeIcon(it) }; m.notify(id, 8, b.build())
    }
    private fun face(at: String): Bitmap? = runCatching { if (at.isEmpty()) null else open(at, null)?.let { h -> try { if (h.contentLengthLong > 2_000_000) null else BitmapFactory.decodeStream(h.inputStream) } finally { h.disconnect() } } }.getOrNull()
}
class Round : JobService() {
    @Volatile private var off = false
    override fun onStartJob(p: JobParameters): Boolean { off = false; Thread { try { Feeds.look(this) { off } } finally { jobFinished(p, false) } }.start(); return true }
    override fun onStopJob(p: JobParameters): Boolean { off = true; return false }
}
