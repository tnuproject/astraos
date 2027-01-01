package it.astraos.my

import android.app.*
import android.content.*
import android.os.Build
import android.os.IBinder
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import androidx.compose.runtime.*
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject
import java.security.KeyStore
import java.util.concurrent.Executors
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Everything that goes on, whether something is on the screen or not. */
object Hub {
    lateinit var app: Context; private set
    val work = Executors.newCachedThreadPool(); private val main = android.os.Handler(android.os.Looper.getMainLooper())
    fun ui(f: () -> Unit) { main.post { f(); if (BuildConfig.SYSTEM) Board.push() } }
    fun later(ms: Long, f: () -> Unit) { main.postDelayed(f, ms) }
    lateinit var prefs: SharedPreferences; private set

    // ---- what the screen shows
    var me by mutableStateOf<Me?>(null); private set
    var on by mutableStateOf(false); private set
    var own by mutableStateOf<List<Peer>>(emptyList()); private set
    var near by mutableStateOf<List<Peer>>(emptyList()); private set
    val drops = mutableStateMapOf<String, Seen>()
    var news by mutableStateOf<Update?>(null)
    /** The last announcement, until it is put away: {title, text, link} */
    var word by mutableStateOf<JSONObject?>(null)
    /** Is the app being looked at? */
    var open = false; private set

    fun start(c: Context) { if (::app.isInitialized) return; app = c.applicationContext; prefs = app.getSharedPreferences("astra", Context.MODE_PRIVATE); speak(app); channels(); if (BuildConfig.SYSTEM) { Photos.start(); return Board.begin() }; me = load(); word = prefs.getString("word", null)?.let { runCatching { JSONObject(it) }.getOrNull() }; if (me != null) come(); Photos.start() }
    fun flag(k: String, d: Boolean = true) = prefs.getBoolean(k, d)
    fun flag(k: String, v: Boolean, then: () -> Unit) { prefs.edit().putBoolean(k, v).apply(); then(); Phone.hi() }

    // ---- who we are. The box is closed with a key that never leaves the phone's safe
    private fun safe(): SecretKey { val s = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }; (s.getKey("astra", null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(KeyGenParameterSpec.Builder("astra", KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build()) }.generateKey() }
    private fun load(): Me? = runCatching { val b = Keys.unb64(prefs.getString("me", null) ?: return null); val c = Cipher.getInstance("AES/GCM/NoPadding"); c.init(Cipher.DECRYPT_MODE, safe(), GCMParameterSpec(128, b, 0, 12)); Me.of(JSONObject(String(c.doFinal(b, 12, b.size - 12)))) }.onFailure { Log.w("me", it) }.getOrNull()
    private fun keep(m: Me?) { if (m == null) { prefs.edit().remove("me").apply(); return }; val c = Cipher.getInstance("AES/GCM/NoPadding"); c.init(Cipher.ENCRYPT_MODE, safe()); prefs.edit().putString("me", Keys.b64(c.iv + c.doFinal(m.json().toString().toByteArray()))).apply() }
    /** What a notice leads to: our own window, or the page of the system. */
    fun face(page: String = ""): Intent = if (BuildConfig.SYSTEM) Intent(app, Room::class.java).putExtra("what", if (page == "drop") "petal" else page) else Intent(app, Main::class.java).apply { if (page.isNotEmpty()) putExtra("page", page) }
    /** (system) Whose phone it is, as SysBoard has just said. */
    fun be(m: Me?) { val was = me; if (m == null) { if (was != null) { leave(false); ui { look(open) } } } else if (m != was) { if (was != null && was.id != m.id) { Contacts.forget(); Album.forget() }; me = m; come() } else mine.now() }
    fun enter(m: Me) { keep(m); ui { me = m; come(); serve() } }
    fun leave(tell: Boolean = true) { val m = me ?: return; if (tell) work.execute { Net.leave(m) }; keep(null); prefs.edit().remove("news").remove("word").apply(); Contacts.forget(); Album.forget(); mine.shut(); around.shut(); app.stopService(Intent(app, Beside::class.java)); ui { me = null; word = null; on = false; own = emptyList(); near = emptyList(); drops.clear() } }

    // ---- the lines
    private val guest = Pair2.new()
    val ownDrop: Petal = Petal(true, { me!!.pair }, { mine }, ::saw)
    val nearDrop: Petal = Petal(false, { guest }, { around }, ::saw)
    val mine: Line = Line({ Net.line(Net.url("/api/live").newBuilder().apply { if (BuildConfig.SYSTEM) addQueryParameter("key", me!!.pair.public_) }.build()).header("Authorization", "Bearer ${me!!.token}").build() }, ::heard, { if (!ownDrop.take(it)) Phone.bytes(it) }, { up -> ui { on = up; if (!up) own = emptyList() }; if (up) news() else { ownDrop.gone(); Phone.gone() } }, { if (BuildConfig.SYSTEM) Board.out() else leave(false); note(t("Sign in again"), t("This phone is no longer signed in to your astraID.")) })
    val around: Line = Line({ Net.line(Net.url("/api/petal").newBuilder().addQueryParameter("name", name()).addQueryParameter("kind", "phone").addQueryParameter("key", guest.public_).build()).build() }, { v -> if (v.optString("t") == "who") nearDrop.who(v.getJSONArray("all")).let { l -> ui { near = l } } else nearDrop.hear(v) }, { nearDrop.take(it) }, { up -> if (!up) { nearDrop.gone(); ui { near = emptyList() } } })
    fun name(): String = if (BuildConfig.SYSTEM) Board.name.ifEmpty { Net.model() } else prefs.getString("name", null) ?: Net.model()
    private fun come() { mine.open(); work.execute { Contacts.sync(); Album.sync() } }
    private fun heard(v: JSONObject) { when (v.optString("t")) {
        "who" -> { val l = ownDrop.who(v.getJSONArray("all")); ui { own = l }; Phone.who(v.optString("me"), l, v.optLong("now")) }
        "sync" -> when (v.optString("kind")) { "contacts" -> Contacts.sync(); "photos" -> Album.sync() }
        "phone" -> Phone.hear(v)
        "news" -> v.optJSONObject("with")?.let(::tell) ?: news()
        else -> ownDrop.hear(v)
    } }
    /** What the makers of astraOS tell everybody who has an astraID; what was missed comes later. */
    private fun news() { val m = me ?: return; work.execute { runCatching { val last = prefs.getLong("news", 0); val v = Net.call("GET", "/api/news?since=$last", m.token) as JSONObject; val l = v.getJSONArray("news"); for (i in 0 until l.length()) tell(l.getJSONObject(i)); if (v.getLong("last") > last) prefs.edit().putLong("news", v.getLong("last")).apply() }.onFailure { Log.w("news", it) } } }
    private fun tell(w: JSONObject) { val u = w.optString("link"); prefs.edit().putString("word", w.toString()).apply(); ui { word = w }; note(w.optString("title"), w.optString("text"), 1000 + (w.optLong("id") % 100_000).toInt(), if (u.startsWith("https://")) Intent(Intent.ACTION_VIEW, android.net.Uri.parse(u)) else face(), "news") }
    fun read() { word = null; prefs.edit().remove("word").apply() }
    /** Whether those nearby see this phone also when the app is closed: yes, until it is switched off. */
    val always get() = if (BuildConfig.SYSTEM) Board.seen else flag("seen", true)
    /** Others around see this phone while the app is open, or always. */
    fun look(yes: Boolean) { open = yes; if (yes || always) { if (!around.on) around.open() } else if (drops.values.none { !it.who.own && !it.go.over }) around.shut(); if (yes) { mine.takeIf { me != null }?.now(); serve() } }

    // ---- PetalDrop
    private fun line(own: Boolean) = if (own) ownDrop else nearDrop
    fun send(to: Peer, l: List<Thing>, text: String) { work.execute { runCatching { line(to.own).send(to, l, text) }.onFailure { Log.w("send", it) } } }
    fun yes(s: Seen) { NotificationManagerCompat.from(app).cancel(s.x, DROP); work.execute { line(s.who.own).yes(s.x) } }
    fun no(s: Seen) { NotificationManagerCompat.from(app).cancel(s.x, DROP); work.execute { line(s.who.own).no(s.x) } }
    fun stop(s: Seen) { work.execute { line(s.who.own).stop(s.x) } }
    private fun saw(s: Seen) { ui { drops[s.x] = s; Shade.drop(s) } }

    // ---- staying there: a service, so that notifications and calls reach the computer
    fun serve() { if (me != null && !BuildConfig.SYSTEM) runCatching { ContextCompat.startForegroundService(app, Intent(app, Beside::class.java)) }.onFailure { Log.w("serve", it) } }
    const val DROP = 20
    private fun channels() { val m = app.getSystemService(NotificationManager::class.java); for ((i, n, l) in listOf(Triple("beside", "Connected to your computer", NotificationManager.IMPORTANCE_MIN), Triple("drop", "PetalDrop", NotificationManager.IMPORTANCE_HIGH), Triple("far", "File transfers", NotificationManager.IMPORTANCE_LOW), Triple("news", "Announcements", NotificationManager.IMPORTANCE_DEFAULT), Triple("say", "From your computer", NotificationManager.IMPORTANCE_HIGH))) m.createNotificationChannel(NotificationChannel(i, t(n), l).apply { setShowBadge(false) }) }
    fun note(title: String, text: String, id: Int = 3, go: Intent = face(), where: String = "say") { runCatching { NotificationManagerCompat.from(app).notify(id, NotificationCompat.Builder(app, where).setSmallIcon(R.drawable.mark).setColor(0xffe8097c.toInt()).setContentTitle(title).setContentText(text).setStyle(NotificationCompat.BigTextStyle().bigText(text)).setAutoCancel(true).setContentIntent(PendingIntent.getActivity(app, id, go, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)).build()) } }

    data class Update(val version: String, val file: String, val size: Long)
    /** Is there a newer MyAstra? It does not come from a store, so it looks itself. */
    fun update() { work.execute { runCatching { val l = Net.list("/api/tools"); val x = (0 until l.length()).map { l.getJSONObject(it) }.find { it.optString("system") == if (BuildConfig.FULL) "android-full" else "android" } ?: return@runCatching; if (newer(BuildConfig.VERSION_NAME, x.getString("version"))) ui { news = Update(x.getString("version"), x.getString("file"), x.getLong("size")) } } } }
    fun newer(old: String, new: String): Boolean { val f = { s: String -> s.split('.', '-').map { it.toIntOrNull() ?: 0 } }; val (a, b) = f(old) to f(new); for (i in 0 until maxOf(a.size, b.size)) { val d = (b.getOrNull(i) ?: 0) - (a.getOrNull(i) ?: 0); if (d != 0) return d > 0 }; return false }
}

class App : Application() { override fun onCreate() { super.onCreate(); Hub.start(this) } }

/** Keeps the line to the computers open. */
class Beside : Service() {
    private val nets by lazy { Nets(this) }
    override fun onBind(i: Intent?): IBinder? = null
    override fun onCreate() { super.onCreate(); nets.begin(); Calls.start() }
    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
        val n = NotificationCompat.Builder(this, "beside").setSmallIcon(R.drawable.mark).setColor(0xffe8097c.toInt()).setContentTitle(t("Connected to your computer")).setContentText(t("Notifications, calls and PetalDrop.")).setOngoing(true).setSilent(true).setContentIntent(PendingIntent.getActivity(this, 1, Intent(this, Main::class.java), PendingIntent.FLAG_IMMUTABLE)).build()
        try { if (Build.VERSION.SDK_INT >= 29) startForeground(1, n, android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE) else startForeground(1, n) } catch (e: Exception) { Log.w("beside", e); stopSelf(); return START_NOT_STICKY }
        if (Hub.me == null) { stopSelf(); return START_NOT_STICKY }; Hub.mine.now(); if (Hub.always) Hub.around.now(); return START_STICKY
    }
    override fun onDestroy() { nets.end(); Calls.stop(); super.onDestroy() }
}
class Boot : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { Hub.start(c); Hub.serve() } }

/** What PetalDrop shows when the app is not open. */
object Shade {
    private fun act(s: Seen, what: String, n: Int) = PendingIntent.getBroadcast(Hub.app, s.x.hashCode() * 4 + n, Intent(Hub.app, Pressed::class.java).setAction(what).putExtra("x", s.x), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    fun drop(s: Seen) {
        val here = if (BuildConfig.SYSTEM) Board.awake else Hub.open; val m = NotificationManagerCompat.from(Hub.app); if (s.go == Go.RING || s.mine && s.go != Go.MOVING || here && s.go != Go.MOVING && s.go != Go.DONE) { if (s.go.over) m.cancel(s.x, Hub.DROP); return }
        if (s.go.over && s.go != Go.DONE) { m.cancel(s.x, Hub.DROP); return }
        val what = say(s); val b = NotificationCompat.Builder(Hub.app, if (s.go == Go.ASKED) "drop" else "far").setSmallIcon(R.drawable.mark).setColor(0xffe8097c.toInt()).setOnlyAlertOnce(true).setContentIntent(PendingIntent.getActivity(Hub.app, 2, Hub.face("drop"), PendingIntent.FLAG_IMMUTABLE))
        when (s.go) {
            Go.ASKED -> b.setContentTitle(t("{} wants to share with you", s.who.name)).setContentText(what + " · " + s.digits).addAction(0, t("Decline"), act(s, "no", 1)).addAction(0, t("Accept"), act(s, "yes", 2)).setTimeoutAfter(120_000)
            Go.MOVING -> b.setContentTitle(if (s.mine) t("To {}", s.who.name) else t("From {}", s.who.name)).setContentText(what).setProgress(1000, (s.part * 1000).toInt(), false).setOngoing(true).addAction(0, t("Stop"), act(s, "stop", 3))
            else -> { b.setContentTitle(t("From {}", s.who.name)).setContentText(if (s.things.isEmpty()) s.text else t("{} is in your downloads", what)).setAutoCancel(true); s.got.singleOrNull()?.let { u -> b.setContentIntent(PendingIntent.getActivity(Hub.app, s.x.hashCode(), Intent(Intent.ACTION_VIEW).setDataAndType(u, s.things[0].type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), PendingIntent.FLAG_IMMUTABLE)) } }
        }
        runCatching { m.notify(s.x, Hub.DROP, b.build()) }
    }
    fun say(s: Seen) = when { s.things.isEmpty() -> t("A text"); s.things.size == 1 -> s.things[0].name; else -> t("{} files", s.things.size) + ", " + bytes(s.things.sumOf { it.size }) }
}
class Pressed : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { val s = Hub.drops[i.getStringExtra("x")] ?: return NotificationManagerCompat.from(c).cancel(i.getStringExtra("x"), Hub.DROP); when (i.action) { "yes" -> Hub.yes(s); "no" -> Hub.no(s); "stop" -> Hub.stop(s) } } }
