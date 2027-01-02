package it.astraos.sysboard

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/** What the Market (mobile/sysboard/src/shop.rs) needs of the phone: lists and pictures from our server, and an app that is fetched,
 *  looked at and handed to Android. Nothing is installed whose sum is not the one that the server has said. */
class Shop(private val sh: Shell) {
    private class Wrong(why: String) : Exception(why)
    private class Stopped : Exception()
    /** Questions and pictures a few at a time, apps one after the other. */
    private val few = Executors.newFixedThreadPool(4); private val one = Executors.newSingleThreadExecutor(); private val clock = Executors.newSingleThreadScheduledExecutor()
    private val stops: MutableSet<String> = ConcurrentHashMap.newKeySet(); private val dir get() = File(sh.cacheDir, "shop")
    val answers = ConcurrentHashMap<Int, ArrayBlockingQueue<Pair<Int, String>>>()
    @Volatile private var told = 0
    /** Google Play is asked by itself, so that it never holds up the rest. */
    private val play by lazy { Play(sh) }; private val afar = Executors.newFixedThreadPool(3)

    fun begin() { clock.scheduleWithFixedDelay({ runCatching(::news) }, 5, 12 * 60, TimeUnit.MINUTES) }
    fun act(with: String) { val w = with.substringAfter(' ', ""); when (with.substringBefore(' ')) {
        "ask" -> (if (w.startsWith("/play/") && !pretended) afar else few).execute { val v = runCatching { text(w) }.onFailure { Log.w(Shell.TAG, "market: ${w.substringBefore('?')}: $it") }.getOrNull(); say("said", JSONArray().put(w).put(v ?: JSONObject.NULL)) }
        "pic" -> few.execute { runCatching { sh.picture(w, picture(w)) }.onFailure { Log.w(Shell.TAG, "market, a picture: $it") } }
        "get" -> { val o = JSONObject(w); val at = o.getString("at"); stops -= at; one.execute { get(o, at) } }
        "stop" -> { stops += w; job(w, 0f, "") }
        "drop" -> one.execute { drop(w) }
        // {app, stars, text}: what somebody thinks of it goes out under their name
        "rate" -> few.execute { val o = JSONObject(w); val r = runCatching { (sh.mine.asks("POST", "/api/market/rate", o) as? JSONObject)?.optString("wrong").orEmpty() }.getOrElse { "The Market cannot be reached. Check the connection." }; say("rated", JSONArray().put(o.optString("app")).put(r)) }
    } }
    private fun say(what: String, v: Any) = sh.tell("shop", JSONArray().put(what).put(v).toString())
    private fun job(at: String, far: Float, state: String) = say("job", JSONArray().put(at).put(far.toDouble()).put(state))

    // ---- asking
    private fun open(u: String): HttpURLConnection { val c = URL(u).openConnection() as HttpURLConnection; c.connectTimeout = 15_000; c.readTimeout = 30_000; c.setRequestProperty("User-Agent", "astraOS-mobile"); return c }
    /** Only our own server is asked: an address without a name in front. */
    private fun ours(p: String): String { if (!p.startsWith("/") || p.startsWith("//")) throw IOException("not ours"); return sh.mine.base() + p }
    private fun bytes(p: String, most: Int) = load(ours(p), most)
    private fun load(u: String, most: Int): ByteArray { val c = open(u); try { if (c.responseCode != 200) throw IOException("answer ${c.responseCode}"); val b = c.inputStream.use { it.readNBytes(most + 1) }; if (b.size > most) throw IOException("too much"); return b } finally { c.disconnect() } }
    /** The phone of the walk (mobile/try/market.py) has no internet: there the pretended server speaks for Google, too. */
    private val pretended get() = sh.testing && sh.mine.base().startsWith("http://localhost:")
    /** The page of an app of ours is asked for by name, when there is one: then it says what one has written there oneself. */
    private fun text(p: String): Any = if (p.startsWith("/play/") && !pretended) play.answer(p) else if (p.startsWith("/api/market/app/") && !pretended && sh.mine.signed()) sh.mine.asks("GET", p).let { if (it is JSONObject && it.has("id")) it else plain(p) } else plain(p)
    private fun plain(p: String): Any = org.json.JSONTokener(String(bytes(p, 4 shl 20), Charsets.UTF_8)).nextValue()
    /** As large as it is shown, no larger. */
    private fun picture(name: String): Bitmap { val most = if (name.startsWith("shopbig:") || name.startsWith("shopart:")) 900 else 192; val u = name.substringAfter(':'); val b = if (u.startsWith(GPIC)) load(if ('=' in u.substringAfterLast('/')) u else "$u=s$most", 16 shl 20) else bytes(u, 16 shl 20)
        if (b.firstOrNull { it > 32 } == '<'.code.toByte()) { val d = Rom.drawing(b) ?: throw java.io.IOException("a drawing that nobody can read: $u"); val m = Bitmap.createBitmap(d, 2, d[0], d[0], d[1], Bitmap.Config.ARGB_8888); return if (most > 512) m else Bitmap.createScaledBitmap(m, maxOf(1, d[0] / 2), maxOf(1, d[1] / 2), true) }
        return ImageDecoder.decodeBitmap(ImageDecoder.createSource(java.nio.ByteBuffer.wrap(b))) { d, i, _ -> d.allocator = ImageDecoder.ALLOCATOR_SOFTWARE; val z = maxOf(i.size.width, i.size.height); if (z > most) d.setTargetSize(maxOf(1, i.size.width * most / z), maxOf(1, i.size.height * most / z)) } }

    // ---- what is here
    private fun info(p: String) = runCatching { sh.packageManager.getPackageInfo(p, PackageManager.PackageInfoFlags.of(0)) }.getOrNull()
    /** Ours, by the name they have in the Market: where Packs wrote down who made them. */
    private fun made(id: String) = sh.store().getString("pack $id", null)?.split("\n")
    /** Every app that is not of the system. Only what came from here is brought up to date from here. */
    fun have() { few.execute { runCatching {
        val pm = sh.packageManager; val o = JSONObject(); val mine = HashSet<String>()
        for ((k, v) in sh.store().all) { if (!k.startsWith("pack ") || v !is String) continue; val p = v.split("\n").getOrNull(1) ?: continue; val i = info(p) ?: continue; mine += p; o.put("ours:${k.substring(5)}", JSONObject().put("version", i.versionName ?: "").put("home", sh.apps.idOf(p) ?: "")) }
        // those that came with the system are here, too. Newer ones come from here only when the same hand has signed them, and nobody takes them away
        for (i in pm.getInstalledPackages(PackageManager.PackageInfoFlags.of(0))) { val id = i.packageName.removePrefix("it.astraos."); if (i.packageName in mine || id == i.packageName || '.' in id || id in BOARD || (i.applicationInfo?.flags ?: 0) and ApplicationInfo.FLAG_SYSTEM == 0) continue
            mine += i.packageName; o.put("ours:$id", JSONObject().put("version", i.versionName ?: "").put("home", sh.apps.idOf(i.packageName) ?: "").put("fixed", true).put("kept", !byUs(i.packageName))) }
        for (i in pm.getInstalledPackages(PackageManager.PackageInfoFlags.of(0))) { if (i.packageName in mine || (i.applicationInfo?.flags ?: 0) and ApplicationInfo.FLAG_SYSTEM != 0) continue; val from = runCatching { pm.getInstallSourceInfo(i.packageName).installingPackageName }.getOrNull()
            // (an app of ours that nobody wrote down, because it was here before SysBoard was: `app.NAME`, and a player in it)
            if (i.packageName.startsWith("app.") && '.' !in i.packageName.substring(4) && runCatching { pm.getPackageInfo(i.packageName, PackageManager.PackageInfoFlags.of(PackageManager.GET_ACTIVITIES.toLong())).activities.orEmpty().any { it.name.startsWith("it.astraos.player.") } }.getOrDefault(false)) { o.put("ours:${i.packageName.substring(4)}", JSONObject().put("version", i.versionName ?: "").put("home", sh.apps.idOf(i.packageName) ?: "")); continue }
            o.put("${sh.store().getString("from ${i.packageName}", null) ?: "droid"}:${i.packageName}", JSONObject().put("version", i.versionName ?: "").put("code", if (from == sh.packageName) i.longVersionCode else Long.MAX_VALUE / 4).put("home", sh.apps.idOf(i.packageName) ?: "")) }
        say("have", o); last = o
    }.onFailure { Log.w(Shell.TAG, "market: $it") } } }
    @Volatile private var last = JSONObject()
    /** Signed by whoever signs what is in the Market: then one from there takes its place. A trial system is signed by nobody in particular. */
    private fun byUs(p: String) = sh.packageManager.hasSigningCertificate(p, MAKER.chunked(2).map { it.toInt(16).toByte() }.toByteArray(), PackageManager.CERT_INPUT_SHA256)

    // ---- fetching
    private fun get(o: JSONObject, at: String) {
        if (at in stops) return job(at, 0f, ""); val f = File(dir, "new"); val apk = File(dir, "app.apk"); val lock = sh.getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "astra:market"); lock.acquire(3600_000L)
        val end = try {
            dir.mkdirs(); f.delete(); apk.delete(); val droid = o.optString("kind") == "droid"; if (o.optString("kind") == "play") far(o, at) else { val size = o.optLong("size"); if (dir.usableSpace < size * 3 + (200L shl 20)) throw Wrong("There is not enough free space.")
            val id = o.getString("id"); val from = o.getString("file").let { if (droid) { if (!it.startsWith("https://f-droid.org/repo/") && !(sh.testing && it.startsWith("http://localhost:"))) throw IOException("from elsewhere"); it } else ours(it) }
            job(at, 0f, "comes"); fetch(from, f, size, o.getString("sum")) { if (at in stops) throw Stopped(); job(at, it, "comes") }; if (at in stops) throw Stopped(); job(at, 1f, "lays")
            if (droid) lay(listOf(f), id, o.optLong("code"), at, "", "droid") else { val r = JSONObject(Rom.pack(f.path, apk.path)); r.optString("wrong").let { if (it.isNotEmpty()) throw Wrong(it) }; val key = r.optString("key"); if (key != o.optString("key") || r.optString("id") != o.optString("id")) throw Wrong("The download could not be verified. Try again."); f.delete(); lay(listOf(apk), id, 0, at, key, "ours") } }; ""
        } catch (e: Stopped) { "" } catch (e: Play.No) { e.message!! } catch (e: Wrong) { e.message!! } catch (e: IOException) { Log.w(Shell.TAG, "market, $at: $e"); "The download stopped. Check the connection and try again." } catch (e: Exception) { Log.w(Shell.TAG, "market, $at: $e"); "The app could not be installed." }
        f.delete(); apk.delete(); dir.listFiles()?.forEach { if (it.name.startsWith("part")) it.delete() }; job(at, 0f, end); runCatching { lock.release() }; have()
    }
    /** From Google Play: the app and its parts, and before it the libraries that it cannot do without. */
    private fun far(o: JSONObject, at: String) {
        job(at, 0f, "comes"); val id = o.getString("id"); val lots = if (pretended) seen(id) else play.files(id); if (at in stops) throw Stopped()
        val had = runCatching { sh.packageManager.getSharedLibraries(PackageManager.PackageInfoFlags.of(0)).map { it.name to it.longVersion } }.getOrDefault(emptyList()); val due = lots.filter { it.id == id || (it.id to it.code) !in had }
        val all = due.sumOf { l -> l.parts.sumOf { it.size } }; if (dir.usableSpace < all * 3 + (200L shl 20)) throw Wrong("There is not enough free space.")
        if (due.any { l -> l.parts.isEmpty() || l.parts.any { it.size <= 0 || it.sum.isEmpty() || !(it.url.startsWith("https://") || pretended && it.url.startsWith("http://localhost:")) } }) throw IOException("no such file")
        var done = 0L; var n = 0; val files = due.map { l -> l to l.parts.map { p -> val f = File(dir, "part${n++}"); f.delete(); fetch(p.url, f, p.size, p.sum) { if (at in stops) throw Stopped(); job(at, ((done + it * p.size) / maxOf(1L, all)).toFloat().coerceIn(0f, 1f), "comes") }; done += p.size; p to f } }
        if (at in stops) throw Stopped(); job(at, 1f, "lays")
        for ((l, fs) in files) { lay(fs.filter { !it.first.beside }.map { it.second }, l.id, l.code, at, "", "play", l.id != id)
            for ((p, f) in fs) if (p.beside) { val d = File(android.os.Environment.getExternalStorageDirectory(), "Android/obb/$id"); d.mkdirs(); f.copyTo(File(d, p.name.replace('/', '_')), true) } }
    }
    private fun seen(id: String): List<Play.Lot> { val v = text("/play/files/$id") as JSONArray; return (0 until v.length()).map { i -> val l = v.getJSONObject(i); val p = l.getJSONArray("parts"); Play.Lot(l.getString("id"), l.getLong("code"), (0 until p.length()).map { k -> p.getJSONObject(k).let { Play.Part(it.getString("name"), it.getString("url"), it.getLong("size"), it.getString("sum"), it.optBoolean("beside")) } }) } }
    /** The whole of it, with the sum it should have. What broke off goes on where it was. */
    private fun fetch(u: String, f: File, size: Long, sum: String, far: (Float) -> Unit) {
        var tries = 0; var said = 0f; while (true) { val had = f.length(); try {
            val c = open(u); if (had > 0) c.setRequestProperty("Range", "bytes=$had-"); c.setRequestProperty("Accept-Encoding", "identity"); val code = c.responseCode; if (code != 200 && code != 206) throw IOException("answer $code"); val all = if (size > 0) size else c.contentLengthLong + if (code == 206) had else 0
            RandomAccessFile(f, "rw").use { o -> if (code == 206) o.seek(had) else o.setLength(0); c.inputStream.use { i -> val b = ByteArray(1 shl 17); while (true) { val n = i.read(b); if (n < 0) break; o.write(b, 0, n); if (size > 0 && o.filePointer > size) throw Wrong("The download could not be verified. Try again."); val k = if (all > 0) o.filePointer.toFloat() / all else 0f; if (k - said >= 0.01f || k < said) { said = k; far(k) } } } }; c.disconnect(); if (size <= 0 || f.length() >= size) break
        } catch (e: IOException) { if (f.length() <= had && ++tries > 3) throw e; far(said); Thread.sleep(1500) } }
        val m = MessageDigest.getInstance(if (sum.length == 40) "SHA-1" else "SHA-256"); f.inputStream().use { i -> val b = ByteArray(1 shl 20); while (true) { val n = i.read(b); if (n < 0) break; m.update(b, 0, n) } }
        if (!m.digest().joinToString("") { "%02x".format(it) }.equals(sum, true)) throw Wrong("The download could not be verified. Try again.")
    }
    /** Android gets it, when it is the app that was meant: the first file is the app, the others are parts of it. */
    private fun lay(apks: List<File>, id: String, code: Long, at: String, key: String, kind: String, library: Boolean = false) {
        val pm = sh.packageManager; val i = apks.firstNotNullOfOrNull { f -> pm.getPackageArchiveInfo(f.path, PackageManager.PackageInfoFlags.of(0)) } ?: throw Wrong("This app is damaged."); val p = i.packageName
        if (key.isEmpty() && (p != id || i.longVersionCode != code)) throw Wrong("The download could not be verified. Try again.")
        if (p == sh.packageName || (info(p)?.applicationInfo?.flags ?: 0) and ApplicationInfo.FLAG_SYSTEM != 0 && !(key.isNotEmpty() && p == "it.astraos.$id" && id !in BOARD && byUs(p))) throw Wrong("This app uses the name of a system app and will not be opened.")
        if (key.isNotEmpty()) made(id)?.let { if (it[0] != key && info(it.getOrElse(1) { "" }) != null) throw Wrong("An app with this name from another developer is already installed. Remove it first.") }
        val pi = pm.packageInstaller; val n = pi.createSession(PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply { setAppPackageName(p); setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED); setInstallReason(PackageManager.INSTALL_REASON_USER); setInstallerPackageName(sh.packageName); setSize(apks.sumOf { it.length() }) })
        val r = wait(n) { to -> pi.openSession(n).use { s -> apks.forEachIndexed { k, apk -> s.openWrite("app$k", 0, apk.length()).use { w -> apk.inputStream().use { it.copyTo(w) }; s.fsync(w) } }; s.commit(to) } }
        if (r.first != PackageInstaller.STATUS_SUCCESS) { Log.w(Shell.TAG, "market, $at: ${r.first} ${r.second}"); throw Wrong(if (r.first == PackageInstaller.STATUS_FAILURE_STORAGE) "There is not enough free space." else if (r.first == PackageInstaller.STATUS_FAILURE_CONFLICT) "An app with this name from another developer is already installed. Remove it first." else "The app could not be installed.") }
        if (library) return; if (key.isNotEmpty()) sh.store().edit().putString("pack $id", "$key\n$p").apply() else sh.store().edit().putString("from $p", kind).apply(); for (k in 0..60) { if (sh.apps.idOf(p) != null) break; Thread.sleep(50) }; Log.i(Shell.TAG, "market: $p ${i.versionName} is here")
    }
    /** Takes an app away. Whoever calls it waits. */
    fun away(p: String) { if ((info(p)?.applicationInfo?.flags ?: return) and ApplicationInfo.FLAG_SYSTEM != 0) return; wait(p.hashCode() or Int.MIN_VALUE) { sh.packageManager.packageInstaller.uninstall(p, it) }; have() }
    private fun drop(at: String) { val id = at.substringAfter(':'); val p = (if (at.startsWith("ours:")) made(id)?.getOrNull(1) else id) ?: return; if ((info(p)?.applicationInfo?.flags ?: return) and ApplicationInfo.FLAG_SYSTEM != 0) return; val r = wait(p.hashCode() or Int.MIN_VALUE) { sh.packageManager.packageInstaller.uninstall(p, it) }; if (r.first != PackageInstaller.STATUS_SUCCESS) Log.w(Shell.TAG, "market, $p stays: ${r.second}"); have() }
    private fun wait(n: Int, go: (android.content.IntentSender) -> Unit): Pair<Int, String> { val q = ArrayBlockingQueue<Pair<Int, String>>(1); answers[n] = q; try { go(PendingIntent.getBroadcast(sh, n, Intent(sh, Shopped::class.java).putExtra("n", n), PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT).intentSender); return q.poll(4, TimeUnit.MINUTES) ?: (-99 to "no answer") } finally { answers.remove(n) } }

    // ---- newer ones
    /** Twice a day, without a sound: how many apps have something newer. Nothing is fetched for it. */
    private fun news() {
        if (!sh.mine.signed()) return; fun list(k: String, f: (JSONObject) -> String) = last.keys().asSequence().filter { it.startsWith("$k:") && !last.getJSONObject(it).optBoolean("kept") }.joinToString(",") { "${it.substring(k.length + 1)}:${f(last.getJSONObject(it))}" }
        var n = 0; for ((p, h) in listOf("/api/market/updates" to list("ours") { it.optString("version") }, "/api/droid/updates" to list("droid") { it.optString("code") }, "/play/updates" to list("play") { it.optString("code") })) { if (h.isEmpty()) continue; n += (runCatching { text("$p?on=phone&cpu=${if (android.os.Build.SUPPORTED_ABIS[0].startsWith("x86")) "x86_64" else "arm64-v8a"}&have=${Uri.encode(h)}") as? JSONArray }.getOrNull() ?: continue).length() }
        val m = sh.getSystemService(NotificationManager::class.java); if (n == 0) { told = 0; m.cancel(2); return }; if (n == told) return; told = n; m.createNotificationChannel(NotificationChannel("apps", "Market", NotificationManager.IMPORTANCE_LOW))
        m.notify(2, Notification.Builder(sh, "apps").setSmallIcon(android.R.drawable.stat_sys_download_done).setContentTitle("Market").setContentText(Rom.word("{} apps can be updated").replace("{}", n.toString())).setContentIntent(PendingIntent.getActivity(sh, 2, Intent(sh, Goods::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)).setAutoCancel(true).build())
    }
}
/** SysBoard and what belongs to it: no apps, and never from here. */
private val BOARD = setOf("sysboard", "beside", "choose", "player")
/** The signature of astraOS for apps, as `apksigner verify --print-certs` says it. */
private const val MAKER = "8786b0df8175a0176629c47f8390ad5784624698c883505a366a35e63011612b"
private const val GPIC = "https://play-lh.googleusercontent.com/"
/** What Android says when an app was put there or taken away. */
class Shopped : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { Shell.now?.shop?.answers?.get(i.getIntExtra("n", 0))?.offer(i.getIntExtra(PackageInstaller.EXTRA_STATUS, -1) to i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE).orEmpty()) } }
/** The Market, at its updates: from the notice. */
class Goods : Activity() { override fun onCreate(b: Bundle?) { super.onCreate(b); Shell.now?.tell("market", "\"updates\""); finish() } }
