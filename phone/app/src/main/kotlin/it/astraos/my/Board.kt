package it.astraos.my

import android.Manifest
import android.app.KeyguardManager
import android.app.NotificationManager
import android.app.Service
import android.content.*
import android.database.ContentObserver
import android.net.ConnectivityManager
import android.net.Network
import android.net.Uri
import android.os.Bundle
import android.os.IBinder
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.Executors

/**
 * MyAstra and PetalDrop as a part of astraOS for phones (the "system" flavour). There it has no face and no icon: SysBoard draws the
 * pages and has the account, this keeps the lines and does the work. Both talk through content providers that only apps with the
 * signature of the system reach. In the app for other phones nothing of this is there (BuildConfig.SYSTEM is false).
 */
object Board {
    private const val OURS = "it.astraos.permission.OURS"; private val THERE: Uri = Uri.parse("content://it.astraos.sysboard.me/me")
    @Volatile var base = BuildConfig.BASE; private set
    /** This phone, activated: the server wants to see it with everything that is asked in the name of the account. */
    @Volatile var pass = ""; private set
    @Volatile var name = ""; private set
    private val one = Executors.newSingleThreadExecutor()
    private val r get() = Hub.app.contentResolver

    fun begin() {
        val c = Hub.app; r.registerContentObserver(THERE, false, object : ContentObserver(null) { override fun onChange(self: Boolean) = read() })
        r.registerContentObserver(Settings.Secure.getUriFor("astra_petal"), false, object : ContentObserver(android.os.Handler(c.mainLooper)) { override fun onChange(self: Boolean) = Hub.look(Hub.open) })
        read(); Nets(c).begin(); Calls.start(); one.execute { if (!Ears.may()) ears() }; Hub.look(false)
    }
    /** Do those nearby see this phone? The switch is in the control centre. */
    val seen get() = Settings.Secure.getInt(r, "astra_petal", 1) == 1
    private fun tell(what: String, with: String? = null): Bundle? = runCatching { r.call(THERE, what, with, null) }.onFailure { Log.w("board, $what", it) }.getOrNull()
    fun page(p: String) { one.execute { tell("page", p) } }
    fun out() { one.execute { tell("out") } }
    /** Whose phone it is. */
    private fun read() { one.execute { val b = tell("me") ?: return@execute Hub.later(3000) { read() }; base = b.getString("base")?.trimEnd('/')?.ifEmpty { null } ?: BuildConfig.BASE; pass = b.getString("pass").orEmpty(); name = b.getString("name").orEmpty()
        val v = b.getString("me").orEmpty().let { if (it.isEmpty()) null else runCatching { JSONObject(it) }.getOrNull() }?.takeIf { it.optString("token").isNotEmpty() }
        // (the key for drops between one's own devices is made anew each time: the line says which it is)
        val m = v?.let { runCatching { Me(it.optString("id"), it.optString("name"), it.optString("mail"), it.optString("device"), it.getString("token"), Keys.unb64(it.getString("key")), Pair2.new()) }.getOrNull() }; Hub.ui { Hub.be(m) } } }
    /** With the pass where the server asks for it. */
    fun sign(b: okhttp3.Request.Builder) { if (pass.isNotEmpty()) b.header("X-Astra-Pass", pass); b.header("User-Agent", "astraOS-mobile/${BuildConfig.VERSION_NAME}") }

    // ---- what SysBoard shows
    private var waits = false; private val order = ArrayList<String>(); private var held: List<Thing> = emptyList(); private var words = ""
    /** Something is different now. (Of many changes in a row SysBoard hears the last.) */
    fun push() { if (waits) return; waits = true; Hub.later(60) { waits = false; val v = state().toString(); one.execute { tell("beside", v) } } }
    private fun state(): JSONObject {
        val own = Hub.own; val pcs = own.filter { it.kind == "computer" }; val near = own + Hub.near.filter { n -> own.none { it.name == n.name && it.kind == n.kind } }; for (x in Hub.drops.keys) if (x !in order) order += x; while (order.size > 8 && Hub.drops[order[0]]?.go?.over != false) Hub.drops.remove(order.removeAt(0)); order.removeAll { it !in Hub.drops }
        val may = ArrayList<String>(); val want = ArrayList<String>(); if (Ears.may()) may += "notes"; if (Calls.may()) may += "calls"; if (Contacts.may()) may += "contacts"; if (Photos.may()) { may += "photos"; may += "album" }; if (Texts.can()) may += "sms"; may += "screen"; if (may(Manifest.permission.RECORD_AUDIO)) may += "sound"; may += "touch"
        for (k in listOf("notes", "calls", "contacts", "photos", "album", "sms", "screen", "sound")) if (Hub.flag(k)) want += k; if (touches()) want += "touch"
        return JSONObject().put("on", Hub.on).put("computer", pcs.joinToString(", ") { it.name }).put("name", name).put("may", JSONArray(may)).put("want", JSONArray(want)).put("held", if (held.isEmpty()) words.take(80) else if (held.size == 1) held[0].name else t("{} files", held.size) + ", " + bytes(held.sumOf { it.size }))
            .put("near", JSONArray(near.map { JSONObject().put("id", it.id).put("name", it.name).put("kind", it.kind).put("own", it.own) }))
            .put("drops", JSONArray(order.reversed().mapNotNull { Hub.drops[it] }.filter { it.mine || it.go != Go.RING }.map { s -> val text = s.things.isEmpty()
                JSONObject().put("x", s.x).put("who", s.who.name).put("kind", s.who.kind).put("mine", s.mine).put("go", s.go.name.lowercase()).put("what", if (text) "" else if (s.things.size == 1) s.things[0].name + " · " + bytes(s.things[0].size) else Shade.say(s)).put("text", if (s.mine) "" else s.text.take(1500)).put("digits", s.digits).put("part", s.part.toDouble()).put("rate", s.rate).put("open", s.go == Go.DONE && !s.mine && (s.got.isNotEmpty() || text)) }))
    }
    /** Is the phone open, so that SysBoard's own sheet asks and no notice is needed? */
    val awake get() = !Hub.app.getSystemService(KeyguardManager::class.java).isKeyguardLocked && Hub.app.getSystemService(android.os.PowerManager::class.java).isInteractive

    // ---- what SysBoard wants
    fun hold(l: List<Thing>, s: String) { held = l; words = s; push() }
    fun give(p: Peer) { Hub.send(p, held, if (held.isEmpty()) words else ""); clear() }
    fun find(id: String) = (Hub.own + Hub.near).find { it.id == id }
    private fun clear() { held = emptyList(); words = ""; push() }
    /** Is nothing held or sent any more, so that what was shared need not be readable for longer? */
    val idle get() = held.isEmpty() && Hub.drops.values.none { it.mine && !it.go.over }
    private fun show(i: Intent) { Hub.app.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_ANIMATION)) }
    private fun room(what: String, with: String = "") = show(Intent(Hub.app, Room::class.java).putExtra("what", what).putExtra("with", with))
    fun act(what: String, x: String) { val s = Hub.drops[x]; when (what) {
        "see" -> Hub.look(x == "1"); "push" -> push(); "clear" -> clear(); "hand" -> room("hand"); "pick" -> room(x)
        "send" -> { val p = find(x) ?: return push(); if (held.isNotEmpty() || words.isNotEmpty()) give(p) else room("files", x) }
        "yes" -> s?.let(Hub::yes); "no" -> s?.let(Hub::no); "stop" -> s?.let(Hub::stop)
        "open" -> if (s != null) { if (s.things.isEmpty()) Hub.app.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("PetalDrop", s.text)) else show(if (s.got.size == 1) Intent(Intent.ACTION_VIEW).setDataAndType(s.got[0], s.things[0].type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION) else Intent(android.app.DownloadManager.ACTION_VIEW_DOWNLOADS)) }
        "want" -> { val k = x.substringBefore(' '); val on = x.endsWith(" 1"); if (k == "touch") one.execute { runCatching { touch(on) }.onFailure { Log.w("touch", it) }; Hub.ui {} } else { Hub.flag(k, on) { Contacts.sync(); Album.sync() }; push() } }
        "allow" -> if (x == "notes") one.execute { ears(); Hub.ui {} } else room("allow", x)
        else -> Log.i("not known: $what") } }

    // (what a person allows in Android's settings for apps, the system does for its own part when they switch it on)
    private fun ears() { runCatching { NotificationManager::class.java.getMethod("setNotificationListenerAccessGranted", ComponentName::class.java, Boolean::class.javaPrimitiveType).invoke(Hub.app.getSystemService(NotificationManager::class.java), ComponentName(Hub.app, Ears::class.java), true) }.onFailure { Log.w("notes", it) } }
    private val finger get() = ComponentName(Hub.app, Touch::class.java).flattenToString(); private fun hands() = Settings.Secure.getString(r, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty().split(':').filter { it.isNotEmpty() }
    private fun touches() = hands().any { ComponentName.unflattenFromString(it) == ComponentName.unflattenFromString(finger) }
    private fun touch(on: Boolean) { val l = hands().filter { ComponentName.unflattenFromString(it) != ComponentName.unflattenFromString(finger) } + if (on) listOf(finger) else emptyList(); Settings.Secure.putString(r, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES, l.joinToString(":")); Settings.Secure.putInt(r, Settings.Secure.ACCESSIBILITY_ENABLED, if (l.isEmpty()) 0 else 1) }

    /** The door for SysBoard. */
    class Door : ContentProvider() {
        override fun onCreate() = true
        // (the first call may come before the app has begun: on its main thread it has)
        override fun call(what: String, with: String?, more: Bundle?): Bundle? { context!!.enforceCallingOrSelfPermission(OURS, what); android.os.Handler(android.os.Looper.getMainLooper()).post { runCatching { act(what, with.orEmpty()) }.onFailure { Log.w("board, $what", it) } }; return null }
        override fun query(u: Uri, a: Array<String>?, s: String?, b: Array<String>?, o: String?) = null
        override fun getType(u: Uri): String? = null
        override fun insert(u: Uri, v: ContentValues?): Uri? = null
        override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
        override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
    }
    /** While something that was shared or chosen waits, or is on its way, it stays readable: Android ties that to whoever got it. */
    class Hold : Service() {
        override fun onBind(i: Intent?): IBinder? = null
        override fun onStartCommand(i: Intent?, f: Int, id: Int): Int { look(id); return START_NOT_STICKY }
        private fun look(id: Int) { Hub.later(20_000) { if (idle) stopSelf(id) else look(id) } }
    }
}

/** What needs a window of Android's for a moment: choosing files, a question of the system, moving the pointer of the computer. */
class Room : ComponentActivity() {
    private val what get() = intent.getStringExtra("what").orEmpty(); private val with get() = intent.getStringExtra("with").orEmpty()
    private val files = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { got(it) }
    private val photos = registerForActivityResult(ActivityResultContracts.PickMultipleVisualMedia()) { got(it) }
    private val ask = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { Calls.start(); Photos.start(); Contacts.sync(); Album.sync(); Phone.hi(true); away("myastra") }
    private fun away(p: String) { Board.push(); Board.page(p); finish() }
    private fun got(l: List<Uri>, words: String = "") { if (l.isNotEmpty()) keep(l); val to = with; val c = applicationContext
        Hub.work.execute { val v = l.mapNotNull { thing(c, it) }; Hub.ui { if (v.isNotEmpty() || words.isNotEmpty()) { Board.hold(v, words); Board.find(to)?.let(Board::give) } } }; away("petal") }
    private fun keep(l: List<Uri>) { runCatching { startService(Intent(this, Board.Hold::class.java).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION).apply { clipData = ClipData.newRawUri("", l[0]).also { c -> l.drop(1).forEach { c.addItem(ClipData.Item(it)) } } }) }.onFailure { Log.w("keep", it) } }

    @Suppress("DEPRECATION") override fun onCreate(b: Bundle?) { super.onCreate(b); if (b != null) return; Phone.ring(false)
        // (this door is open to every app: through it come only things to be sent)
        if (componentName.className != Room::class.java.name) when (intent.action) { Intent.ACTION_SEND, Intent.ACTION_SEND_MULTIPLE -> { val l = if (intent.action == Intent.ACTION_SEND) listOfNotNull(intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)) else intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty()
            // (only what another app has let us read: a path of our own files could be meant)
            return got(l.filter { it.scheme == "content" && it.authority?.startsWith(packageName) != true }, if (l.isEmpty()) intent.getStringExtra(Intent.EXTRA_TEXT).orEmpty().take(200_000) else "") }
            else -> return finish() }
        when (what) {
            "photos" -> photos.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageAndVideo)); "files" -> files.launch(arrayOf("*/*"))
            "allow" -> ask.launch(when (with) { "calls" -> Calls.NEEDS + Contacts.NEEDS; "contacts" -> Contacts.NEEDS; "photos", "album" -> Photos.NEEDS; else -> arrayOf(Manifest.permission.RECORD_AUDIO) })
            "hand" -> { enableEdgeToEdge(); setContent { CompositionLocalProvider(LocalTones provides Tones(isSystemInDarkTheme())) { Box(Modifier.fillMaxSize().background(tones.back)) { HandPage { away("myastra") } } } } }
            else -> away(what.ifEmpty { "myastra" })
        } }
}

/** The network and the battery, as long as there is somebody who wants to know. */
class Nets(private val c: Context) {
    private val net = object : ConnectivityManager.NetworkCallback() { override fun onAvailable(network: Network) { // (what was open went over the network of before: it is dead, though nobody says so)
        val other = was != null && was != network; was = network; if (Hub.me != null) { if (other) Hub.mine.open() else Hub.mine.now(); Album.sync() }; if (Hub.open || Hub.always) { if (other) Hub.around.open() else Hub.around.now() }; Phone.hi() }
        private var was: Network? = null }
    private val battery = object : BroadcastReceiver() { override fun onReceive(c: Context?, i: Intent?) { Phone.hi() } }
    fun begin() { runCatching { c.getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(net) }; c.registerReceiver(battery, IntentFilter().apply { addAction(Intent.ACTION_POWER_CONNECTED); addAction(Intent.ACTION_POWER_DISCONNECTED); addAction(Intent.ACTION_BATTERY_LOW); addAction(Intent.ACTION_BATTERY_OKAY) }) }
    fun end() { runCatching { c.getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(net) }; runCatching { c.unregisterReceiver(battery) } }
}
