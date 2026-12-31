package it.astraos.sysboard

import android.app.Activity
import android.app.NotificationManager
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothClass
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.hardware.fingerprint.FingerprintManager
import android.media.AudioManager
import android.media.Ringtone
import android.media.RingtoneManager
import android.net.ConnectivityManager
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.Process
import android.os.SystemClock
import android.provider.MediaStore
import android.provider.BlockedNumberContract.BlockedNumbers as Blocked
import android.provider.Settings
import android.telephony.TelephonyManager
import android.text.format.DateFormat
import android.util.Log
import android.util.Size
import android.view.inputmethod.InputMethodManager
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale
import java.util.TimeZone

/** A word with something in it: the engine puts it into the language first, then the rest into its place. */
internal fun w(word: String, vararg with: Any) = (listOf(word) + with.map { it.toString() }).joinToString("\u001f")

/** What a page behind the settings says (deep.rs draws it). */
internal class Leaf(val title: String = "") {
    val groups = JSONArray()
    fun group(head: String = "", foot: String = "", f: Lines.() -> Unit) { val l = Lines(); l.f(); if (l.items.length() > 0) groups.put(JSONObject().put("head", head).put("foot", foot).put("items", l.items)) }
    fun json(page: String) = JSONObject().put("page", page).put("title", title).put("groups", groups)
}
internal class Lines {
    val items = JSONArray()
    fun line(kind: String, id: String, name: String, vararg more: Pair<String, Any?>) { val o = JSONObject().put("kind", kind).put("id", id).put("name", name); for ((k, v) in more) if (v != null) o.put(k, if (v is Float) v.toDouble() else v); items.put(o) }
    fun switch(id: String, name: String, on: Boolean, vararg more: Pair<String, Any?>) = line("switch", id, name, "on" to on, *more)
    fun go(id: String, name: String, vararg more: Pair<String, Any?>) = line("go", id, name, *more)
    fun act(id: String, name: String, vararg more: Pair<String, Any?>) = line("act", id, name, *more)
    fun pick(id: String, name: String, on: Boolean, vararg more: Pair<String, Any?>) = line("pick", id, name, "on" to on, *more)
    fun slide(id: String, name: String, v: Float, sym: String, vararg more: Pair<String, Any?>) = line("slide", id, name, "v" to v, "sym" to sym, *more)
    fun info(name: String, now: String?, vararg more: Pair<String, Any?>) { if (!now.isNullOrEmpty()) line("info", "", name, "now" to now, *more) }
}

/** The pages behind the settings: what there is on the phone, how it stands, and what happens when somebody touches it. Only the page
 *  that is looked at is kept fresh. */
class Deep(private val sh: Shell) {
    private fun <T> get(c: Class<T>): T? = sh.getSystemService(c)
    private val back = HandlerThread("deep").apply { start() }.let { Handler(it.looper) }
    private val wifi = get(WifiManager::class.java); private val tel = get(TelephonyManager::class.java); private val audio = get(AudioManager::class.java)!!
    private val bt: BluetoothAdapter? = get(BluetoothManager::class.java)?.adapter
    private val rest = DeepApps(sh) { fresh() }; private val aid = Aid(sh)
    @Volatile private var page = ""
    private val r get() = sh.contentResolver
    private fun safe(what: String, f: () -> Unit) { try { f() } catch (e: Throwable) { Log.w(Shell.TAG, "settings, $what: $e") } }
    private fun <T> or(d: T, f: () -> T): T = runCatching(f).getOrDefault(d)

    fun act(with: String) { val what = with.substringBefore(' '); val x = with.substringAfter(' ', ""); back.post { when (what) {
        "look" -> { leave(); page = x; come(); show() }
        "still" -> { leave(); page = ""; sh.vault.shut() }
        "do" -> { val p = page; safe("$p, ${x.substringBefore(' ')}") { did(p, x.substringBefore(' '), x.substringAfter(' ', "")) }; soon() }
    } } }
    /** Something changed that may stand on the page that is looked at. */
    fun fresh() { if (page.isNotEmpty()) soon() }
    private val shows = Runnable { show() }
    private fun soon(ms: Long = 120) { back.removeCallbacks(shows); back.postDelayed(shows, ms) }
    private fun show() { val p = page; if (p.isEmpty()) return; safe(p) { val l = leaf(p); if (p == page) sh.tell("sys", JSONObject().put("deep", l.json(p)).toString()) }; val again = when (p.substringBefore(' ')) { "wifi" -> 5000L; "bt" -> 4000L; "net", "dev", "cell", "spot", "battery" -> 6000L; else -> 0L }; if (again > 0) soon(again) }

    // names travel in the way to a page, where ">" means one step deeper
    private fun esc(s: String) = s.replace("%", "%25").replace(">", "%3E")
    private fun raw(s: String) = s.replace("%3E", ">").replace("%25", "%")

    /** The page comes into sight. */
    private fun come() { when (page.substringBefore(' ')) {
        "wifi" -> { hears(); safe("scan") { wifi?.startScan() } }
        "bt" -> { hears(); if (bt?.isEnabled == true) seek(true) }
        "dev" -> hears()
        "general", "sound" -> hears()
    } }
    private fun leave() { val p = page.substringBefore(' '); if (p == "bt") seek(false); if (p == "tone") quiet(); heard?.let { safe("ears") { sh.unregisterReceiver(it) } }; heard = null }
    private var heard: BroadcastReceiver? = null
    private fun hears() { if (heard != null) return; val h = object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { if (i.action == BluetoothDevice.ACTION_FOUND) { i.getParcelableExtra<BluetoothDevice>(BluetoothDevice.EXTRA_DEVICE)?.let { d -> synchronized(near) { near[d.address] = d } } }; if (i.action == BluetoothAdapter.ACTION_STATE_CHANGED && page == "bt" && bt?.isEnabled == true) back.post { seek(true) }; soon() } }
        val f = IntentFilter(); listOf(WifiManager.SCAN_RESULTS_AVAILABLE_ACTION, WifiManager.WIFI_STATE_CHANGED_ACTION, WifiManager.NETWORK_STATE_CHANGED_ACTION, BluetoothDevice.ACTION_FOUND, BluetoothDevice.ACTION_BOND_STATE_CHANGED, BluetoothDevice.ACTION_NAME_CHANGED, BluetoothDevice.ACTION_ACL_CONNECTED, BluetoothDevice.ACTION_ACL_DISCONNECTED, BluetoothAdapter.ACTION_STATE_CHANGED, BluetoothAdapter.ACTION_DISCOVERY_FINISHED, "android.media.VOLUME_CHANGED_ACTION").forEach(f::addAction)
        heard = h; sh.registerReceiver(h, f, null, back, Context.RECEIVER_EXPORTED) }

    private fun leaf(p: String): Leaf { val x = p.substringAfter(' ', ""); return when (p.substringBefore(' ')) {
        "wifi" -> wifi(); "net" -> net(raw(x)); "share" -> share(raw(x)); "bt" -> bt(); "dev" -> dev(x); "cell" -> cell(); "kind" -> kinds(); "spot" -> spot()
        "lock" -> lock(); "aid" -> aid.leaf(); "sound" -> sound(); "tone" -> tone(x); "calls" -> calls(); "focus" -> focus(); "display" -> display(); "off" -> off(); "wall" -> wall(); "clockface" -> clockface(); "photo" -> photo()
        "access" -> access(); "colours" -> colours(); "general" -> general(); "about" -> about(); "rights" -> rights(); "right" -> right(x); "clock" -> clock(); "zone" -> zone(); "lang" -> lang(); "region" -> region(); "tools" -> tools(); "keyboard" -> keyboard(); "writes" -> writes(); "keys" -> sh.vault.leaf(); "keyone" -> sh.vault.one(x); "keynew" -> sh.vault.new()
        else -> rest.leaf(p) ?: Leaf()
    } }
    private fun did(p: String, id: String, x: String) { val on = x == "1"; val arg = p.substringAfter(' ', ""); when (p.substringBefore(' ')) {
        "wifi" -> when (id) { "on" -> sh.sys.set("wifi", if (on) 1.0 else 0.0); "join" -> { sh.first.act("join " + JSONObject().put("name", raw(x.removeSuffix(" 1"))).put("word", "")) } }
        "net" -> netDid(raw(arg), id, x, on); "bt" -> btDid(id, x, on); "dev" -> devDid(arg, id, on); "cell" -> cellDid(id, on); "kind" -> kindDid(id); "spot" -> spotDid(id, x, on)
        "lock" -> lockDid(id, x); "sound" -> soundDid(id, x, on); "tone" -> toneDid(arg, id, x); "calls" -> callsDid(id, x, on); "focus" -> focusDid(id, x, on); "display" -> displayDid(id, x, on); "off" -> Settings.System.putInt(r, Settings.System.SCREEN_OFF_TIMEOUT, id.toInt())
        "wall", "photo" -> wallDid(id, x); "clockface" -> clockDid(id, x); "access" -> accessDid(id, x, on); "colours" -> colourDid(id); "clock" -> clockDid(id, on); "zone" -> if (id == "seek") seekZone = x else sh.first.act("zone $id")
        "lang" -> sh.first.act("lang $id"); "region" -> if (id == "seek") seekLand = x else sh.first.act("region $id"); "about" -> if (id == "name" && x.isNotBlank()) named(x.trim().take(40)); "tools" -> toolDid(id, on); "keyboard" -> keyDid(id, x, on); "writes" -> writeDid(id, on); "aid" -> aid.did(id, x, on); "keys", "keyone", "keynew", "share" -> sh.vault.did(p, id, x)
        else -> rest.did(p, id, x)
    } }

    // ---- Wi-Fi
    @Suppress("DEPRECATION") private fun wifi(): Leaf { val l = Leaf("Wi-Fi"); val up = wifi?.isWifiEnabled == true; l.group { switch("on", "Wi-Fi", up) }; if (!up) return l
        val nets = sh.first.around(); l.group("Networks") { for (n in nets) { val name = n.getString("name"); val on = n.getBoolean("on"); val known = n.getBoolean("known"); val bars = when (n.getInt("bars")) { 3 -> "wifi-high.bold"; 2 -> "wifi-medium.bold"; else -> "wifi-low.bold" }
            val now = when { on -> "Connected"; sh.first.joins == name -> "Connecting…"; known -> "Saved"; else -> null }
            if (!on && !known && !n.getBoolean("locked")) act("join ${esc(name)}", name, "raw" to true, "sym" to bars, "col" to GREY, "now" to (now ?: "No password")) else go("net ${esc(name)}", name, "raw" to true, "sym" to bars, "col" to if (on) BLUE else GREY, "now" to now) }
            if (nets.isEmpty()) line("busy", "", "Looking for networks…") }
        return l }
    @Suppress("DEPRECATION") private fun conf(n: String) = wifi?.configuredNetworks.orEmpty().firstOrNull { it.SSID.trim('"') == n }
    @Suppress("DEPRECATION") private fun net(n: String): Leaf { val l = Leaf(n); val e = sh.first.around().firstOrNull { it.getString("name") == n }; val c = conf(n); val on = e?.getBoolean("on") == true; val goes = sh.first.joins == n; val wrong = sh.first.wrong.takeIf { sh.first.wanted == n }.orEmpty()
        if (goes) l.group { line("busy", "", "Connecting…") } else if (!on && (c == null || wrong.isNotEmpty()) && e?.getBoolean("locked") != false) l.group(foot = wrong) { line("word", "join", "Password", "v" to 8f, "on" to true) } else if (!on && e != null) l.group { act("again", "Connect") }
        if (c != null) l.group { switch("auto", "Connect automatically", or(true) { c.javaClass.getField("allowAutojoin").getBoolean(c) }) }
        if (on) l.group { val m = get(ConnectivityManager::class.java)!!; val i = wifi!!.connectionInfo; val p = m.allNetworks.firstOrNull { m.getNetworkCapabilities(it)?.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI) == true }?.let { m.getLinkProperties(it) }
            info("IP address", p?.linkAddresses?.map { it.address }?.firstOrNull { it is java.net.Inet4Address }?.hostAddress); info("Router", p?.routes?.firstOrNull { it.isDefaultRoute && it.gateway is java.net.Inet4Address }?.gateway?.hostAddress); info("DNS", p?.dnsServers?.firstOrNull()?.hostAddress)
            info("Speed", if (i.linkSpeed > 0) "${i.linkSpeed} Mbit/s" else null); info("Band", when { i.frequency > 5925 -> "6 GHz"; i.frequency > 4900 -> "5 GHz"; i.frequency > 2000 -> "2.4 GHz"; else -> null }) }
        if (c != null) l.group { go("share ${esc(n)}", "Share this network", "sym" to "qr-code.bold", "col" to BLUE) }
        l.group { info("Security", e?.optString("safe")) }
        if (c != null) l.group { line("ask", "forget", "Forget this network", "red" to true, "now" to "Forget", "note" to "The phone does not connect to it any more, and its password is deleted.") }
        return l }
    /** A code that says how one gets into a network: another phone reads it with the camera. For the hotspot of this one the name is empty. */
    @Suppress("DEPRECATION") private fun share(n: String): Leaf { val l = Leaf("Share this network"); val mine = n.isEmpty(); if (!mine && !sh.vault.free()) return sh.vault.ask(l)
        val c = if (mine) null else (Hidden.call(wifi, "getPrivilegedConfiguredNetworks") as? List<*>)?.filterIsInstance<android.net.wifi.WifiConfiguration>()?.firstOrNull { it.SSID.trim('"') == n }; val a = if (mine) ap() else null
        val name = if (mine) Hidden.call(a, "getSsid") as? String ?: "" else n; val word = if (mine) Hidden.call(a, "getPassphrase") as? String ?: "" else c?.preSharedKey?.trim('"') ?: ""; val new = c != null && c.allowedKeyManagement[8] && !c.allowedKeyManagement[1]
        val q = { s: String -> s.replace(Regex("([\\\\;,:\"])"), "\\\\$1") }
        l.group("", "Point the camera of the other phone at it.") { line("qr", "", name, "raw" to true, "now" to if (word.isEmpty()) "WIFI:T:nopass;S:${q(name)};;" else "WIFI:T:${if (new) "SAE" else "WPA"};S:${q(name)};P:${q(word)};;") }
        if (word.isNotEmpty()) l.group { info("Password", word, "raw" to false) }; return l }
    @Suppress("DEPRECATION") private fun netDid(n: String, id: String, x: String, on: Boolean) { when (id) { "join" -> sh.first.act("join " + JSONObject().put("name", n).put("word", x)); "again" -> sh.first.act("join " + JSONObject().put("name", n).put("word", "")); "auto" -> conf(n)?.let { Hidden.call(wifi, "allowAutojoin", it.networkId, on) }; "forget" -> conf(n)?.let { wifi!!.removeNetwork(it.networkId); sh.tell("page", "\"x>wifi\"") } } }

    // ---- Bluetooth
    private val near = HashMap<String, BluetoothDevice>()
    private fun seek(y: Boolean) = safe("looks for devices") { if (y) { synchronized(near) { near.clear() }; Hidden.call(bt, "setScanMode", BluetoothAdapter.SCAN_MODE_CONNECTABLE_DISCOVERABLE); bt!!.startDiscovery() } else { bt?.cancelDiscovery(); Hidden.call(bt, "setScanMode", BluetoothAdapter.SCAN_MODE_CONNECTABLE) } }
    private fun face(d: BluetoothDevice): Pair<String, Int> = when (d.bluetoothClass?.majorDeviceClass) { BluetoothClass.Device.Major.AUDIO_VIDEO -> "headphones.fill" to BLUE; BluetoothClass.Device.Major.PHONE -> "device-mobile.fill" to 0x32c75a; BluetoothClass.Device.Major.COMPUTER -> "laptop.fill" to 0x5a54d8; BluetoothClass.Device.Major.WEARABLE -> "watch.fill" to 0xff9f0a; BluetoothClass.Device.Major.PERIPHERAL -> "keyboard.fill" to GREY; else -> "bluetooth.bold" to BLUE }
    private fun on(d: BluetoothDevice) = Hidden.call(d, "isConnected") == true
    private fun power(d: BluetoothDevice): Int = (Hidden.call(d, "getBatteryLevel") as? Int) ?: -1
    private fun called(d: BluetoothDevice) = (Hidden.call(d, "getAlias") as? String) ?: d.name ?: d.address
    private fun bt(): Leaf { val l = Leaf("Bluetooth"); val up = bt?.isEnabled == true; l.group(foot = if (up) "Other devices can see this phone while this page is open." else "") { switch("on", "Bluetooth", up) }; if (!up) return l
        asked?.let { a -> l.group(w("“{}” wants to connect", called(a.first))) { if (a.second.isNotEmpty()) line("hero", "", a.second, "raw" to true, "sym" to "bluetooth.bold", "col" to BLUE, "note" to "Is this number on the other device, too?"); if (a.third) line("text", "pin", "Its code", "v" to 1f, "on" to true) else act("yes", "Connect"); act("no", "Cancel", "red" to true) } }
        val mine = bt!!.bondedDevices.orEmpty().sortedWith(compareBy({ !on(it) }, { called(it).lowercase() })); l.group("My devices") { for (d in mine) { val f = face(d); go("dev ${d.address}", called(d), "raw" to true, "sym" to f.first, "col" to f.second, "now" to if (on(d)) power(d).let { if (it in 0..100) "$it %" else "Connected" } else null) } }
        val v = synchronized(near) { near.values.toList() }.filter { it.bondState != BluetoothDevice.BOND_BONDED && !it.name.isNullOrEmpty() }.sortedBy { it.name.lowercase() }
        l.group("Nearby") { for (d in v) { val f = face(d); act("pair ${d.address}", d.name, "raw" to true, "sym" to f.first, "col" to f.second, "now" to if (d.bondState == BluetoothDevice.BOND_BONDING) "Connecting…" else null) }; if (bt.isDiscovering || v.isEmpty()) line("busy", "", "Looking for devices…") }
        l.group { info("Name of this phone", bt.name) }
        return l }
    private fun btDid(id: String, x: String, on: Boolean) { when (id) { "on" -> sh.sys.set("bt", if (on) 1.0 else 0.0); "pair" -> { bt!!.cancelDiscovery(); bt.getRemoteDevice(x.substringBefore(' ')).createBond() }
        "yes" -> { asked?.first?.setPairingConfirmation(true); asked = null }; "no" -> { asked?.first?.let { Hidden.call(it, "cancelBondProcess") }; asked = null }; "pin" -> { asked?.first?.setPin(x.trim().toByteArray()); asked = null } } }
    private fun dev(a: String): Leaf { val d = bt!!.getRemoteDevice(a); val f = face(d); val l = Leaf(called(d)); l.group { line("hero", "", called(d), "raw" to true, "sym" to f.first, "col" to f.second, "note" to if (on(d)) power(d).let { if (it in 0..100) w("Connected · {} %", it) else "Connected" } else "Not connected") }
        l.group { if (on(d)) act("off", "Disconnect") else act("on", "Connect") }; l.group { line("ask", "forget", "Forget this device", "red" to true, "now" to "Forget", "note" to "To use it again, it has to be paired once more.") }; return l }
    private fun devDid(a: String, id: String, on: Boolean) { val d = bt!!.getRemoteDevice(a); when (id) { "on" -> Hidden.call(d, "connect"); "off" -> Hidden.call(d, "disconnect"); "forget" -> if (on) { Hidden.call(d, "removeBond"); sh.tell("page", "\"x>bt\"") } } }
    /** Somebody wants to pair: the number to compare, and whether a code has to be written. */
    private var asked: Triple<BluetoothDevice, String, Boolean>? = null
    /** (Android's own window for it stays away: we hear it first, and it goes no further) */
    fun begin() = safe("pairing") { sh.registerReceiver(object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { val d = i.getParcelableExtra<BluetoothDevice>(BluetoothDevice.EXTRA_DEVICE) ?: return; val k = i.getIntExtra(BluetoothDevice.EXTRA_PAIRING_VARIANT, -1); val n = i.getIntExtra(BluetoothDevice.EXTRA_PAIRING_KEY, -1)
        if (isOrderedBroadcast) abortBroadcast(); asked = Triple(d, if (n >= 0) "%06d".format(Locale.ROOT, n).let { it.take(3) + " " + it.drop(3) } else "", k == BluetoothDevice.PAIRING_VARIANT_PIN || k == 1); if (page != "bt") sh.tell("page", "\"x>bt\"") else soon(0) } }, IntentFilter(BluetoothDevice.ACTION_PAIRING_REQUEST).apply { priority = IntentFilter.SYSTEM_HIGH_PRIORITY - 1 }, null, back, Context.RECEIVER_EXPORTED) }

    // ---- the mobile network
    private val all = 0xfffffL; private val lte = (1L shl 12) or (1L shl 18); private val nr = 1L shl 19; private val three = (1L shl 2) or (1L shl 7) or (1L shl 8) or (1L shl 9) or (1L shl 14) or (1L shl 4) or (1L shl 5) or (1L shl 11) or (1L shl 13) or (1L shl 16); private val two = 1L or 2L or (1L shl 15) or (1L shl 3) or (1L shl 6)
    private fun allowed(): Long = (Hidden.call(tel, "getAllowedNetworkTypesForReason", 0) as? Long) ?: all
    private fun kind(): String { val a = allowed(); return when { a and nr != 0L -> "5G"; a and lte != 0L -> "4G"; a and three != 0L -> "3G"; else -> "2G" } }
    private fun there() = tel != null && tel.simState == TelephonyManager.SIM_STATE_READY
    private fun cell(): Leaf { val l = Leaf("Mobile network"); if (tel != null && tel.simState in listOf(TelephonyManager.SIM_STATE_PIN_REQUIRED, TelephonyManager.SIM_STATE_PUK_REQUIRED)) { l.group { line("hero", "", "This SIM card is locked", "sym" to "lock-key.fill", "col" to 0xff9f0a, "note" to "Calls, messages and mobile data need its PIN.") }; l.group { act("sim", "Enter the PIN") }; return l }
        if (!there()) { l.group { line("hero", "", "No SIM card", "sym" to "sim-card.fill", "col" to GREY, "note" to "Put one in to call, to write and to go online anywhere.") }; return l }
        l.group { switch("data", "Mobile data", tel!!.isDataEnabled); switch("roam", "Data abroad", or(false) { tel.isDataRoamingEnabled }, "note" to "Outside of your country this can cost more.") }
        l.group(foot = "Older networks are easier to listen to. Without 2G some calls in remote places may not go through.") { go("kind", "Network type", "now" to kind()); switch("two", "Allow 2G", allowed() and two != 0L) }
        l.group { go("spot", "Personal hotspot", "now" to if (hot()) "On" else null) }
        l.group("SIM card") { info("Provider", tel!!.simOperatorName.ifEmpty { tel.networkOperatorName }); info("Number", or("") { tel.line1Number }); info("Roaming", if (tel.isNetworkRoaming) "Yes" else null) }
        val shut = sh.first.carded(); l.group("SIM PIN", "With it nobody else can use your number in another phone.") { switch("simlock", "Ask for the PIN after a restart", shut); if (shut) act("simnew", "Change the PIN") }
        return l }
    private fun cellDid(id: String, on: Boolean) { when (id) { "data" -> sh.sys.set("cell", if (on) 1.0 else 0.0); "roam" -> Hidden.call(tel, "setDataRoamingEnabled", on); "two" -> Hidden.call(tel, "setAllowedNetworkTypesForReason", 0, if (on) allowed() or two else allowed() and two.inv()) } }
    private fun kinds(): Leaf { val l = Leaf("Network type"); val k = kind(); l.group(foot = "The phone uses the fastest one that is there, up to the one chosen here.") { pick("5G", "5G", k == "5G"); pick("4G", "4G", k == "4G"); pick("3G", "3G", k == "3G") }; return l }
    private fun kindDid(id: String) { val low = allowed() and two; Hidden.call(tel, "setAllowedNetworkTypesForReason", 0, low or when (id) { "5G" -> nr or lte or three; "4G" -> lte or three; else -> three }) }
    private fun hot() = Hidden.call(wifi, "isWifiApEnabled") == true
    private fun ap(): Any? = Hidden.call(wifi, "getSoftApConfiguration")
    private fun spot(): Leaf { val l = Leaf("Personal hotspot"); val c = ap(); l.group(foot = "Other devices go online with the mobile data of this phone.") { switch("on", "Share the connection", hot()) }
        l.group("Name") { line("text", "name", "Name", "v" to 1f, "now" to (Hidden.call(c, "getSsid") as? String).orEmpty()) }; l.group("Password", "At least 8 characters.") { line("text", "pass", "Password", "v" to 8f, "now" to (Hidden.call(c, "getPassphrase") as? String).orEmpty()) }; l.group { go("share ", "Share this network", "sym" to "qr-code.bold", "col" to BLUE) }; return l }
    private fun spotDid(id: String, x: String, on: Boolean) { if (id == "on") { val t = sh.getSystemService("tethering"); if (!on) { Hidden.call(t, "stopTethering", 0); return }
            val k = Hidden.cls("android.net.TetheringManager\$StartTetheringCallback")!!; val h = java.lang.reflect.Proxy.newProxyInstance(k.classLoader, arrayOf(k)) { p, m, a -> when (m.name) { "hashCode" -> System.identityHashCode(p); "equals" -> p === a?.get(0); "toString" -> "hotspot"; else -> { soon(); null } } }
            val b = Hidden.cls("android.net.TetheringManager\$TetheringRequest\$Builder")!!.getConstructor(Int::class.javaPrimitiveType).newInstance(0); Hidden.call(t, "startTethering", Hidden.call(b, "build"), sh.mainExecutor, h); return }
        val c = ap() ?: return; val b = Hidden.cls("android.net.wifi.SoftApConfiguration\$Builder")!!.getConstructor(c.javaClass).newInstance(c); if (id == "name") Hidden.call(b, "setSsid", x) else if (x.length in 8..63) Hidden.call(b, "setPassphrase", x, 1); val n = Hidden.call(b, "build") ?: return; Hidden.call(wifi, "setSoftApConfiguration", n)
        if (hot()) { spotDid("on", "", false); Thread.sleep(700); spotDid("on", "", true) } }

    // ---- the code and the fingers
    private fun fingers(): List<Any> = (Hidden.call(get(FingerprintManager::class.java), "getEnrolledFingerprints") as? List<*>)?.filterNotNull().orEmpty()
    private fun faces(): List<Any> = if (sh.sys.faced()) (Hidden.call(sh.getSystemService("face"), "getEnrolledFaces", 0) as? List<*>)?.filterNotNull().orEmpty() else emptyList()
    private fun lock(): Leaf { val l = Leaf("Passcode"); val safe = get(android.app.KeyguardManager::class.java)!!.isDeviceSecure; val touch = sh.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_FINGERPRINT)
        l.group(foot = if (safe) "" else "With a passcode nobody else opens your phone, and what is on it stays encrypted.") { if (safe) { act("code", "Change the passcode"); act("nocode", "Turn the passcode off", "red" to true) } else act("code", "Set a passcode") }
        if (sh.sys.faced()) l.group("Face", "Your face opens the phone, and confirms who you are in apps.") { val f = faces(); f.forEach { line("ask", "unface ${Hidden.call(it, "getBiometricId")}", w("My face"), "now" to "Delete", "red" to true, "note" to "It does not open the phone any more.") }; if (f.isEmpty()) act("face", "Add a face") }
        if (touch) l.group("Fingerprint", "A finger opens the phone, and confirms who you are in apps.") { fingers().forEachIndexed { n, f -> line("ask", "drop ${Hidden.call(f, "getBiometricId")}", ((Hidden.call(f, "getName") as? CharSequence)?.toString().orEmpty()).ifEmpty { w("Finger {}", n + 1) }, "now" to "Delete", "red" to true, "note" to "It does not open the phone any more.") }; if (fingers().size < 5) act("finger", "Add a fingerprint") }
        l.group(foot = "Blood group, allergies, whom to call: helpers find it without the code.") { go("aid", "Emergency information", "sym" to "first-aid-kit.fill", "col" to 0xff3b30) }
        return l }
    private fun lockDid(id: String, x: String) { if (id == "unface") { val n = x.substringBefore(' ').toInt(); faces().firstOrNull { Hidden.call(it, "getBiometricId") == n }?.let { Hidden.call(sh.getSystemService("face"), "remove", it, 0, null) }; soon(900); return }; if (id == "drop") { val n = x.substringBefore(' ').toInt(); fingers().firstOrNull { Hidden.call(it, "getBiometricId") == n }?.let { Hidden.call(get(FingerprintManager::class.java), "remove", it, 0, null) }; soon(900) } }

    // ---- sounds
    private val streams = listOf(Triple("ring", "Ringtone", AudioManager.STREAM_RING), Triple("note", "Notifications", AudioManager.STREAM_NOTIFICATION), Triple("media", "Media", AudioManager.STREAM_MUSIC), Triple("alarm", "Alarms", AudioManager.STREAM_ALARM), Triple("talk", "Calls", AudioManager.STREAM_VOICE_CALL))
    private fun loud(s: Int) = audio.getStreamVolume(s) / audio.getStreamMaxVolume(s).coerceAtLeast(1).toFloat()
    private fun flag(k: String, d: Int = 1) = Settings.System.getInt(r, k, d) != 0
    private val tones = mapOf("ring" to RingtoneManager.TYPE_RINGTONE, "note" to RingtoneManager.TYPE_NOTIFICATION, "alarm" to RingtoneManager.TYPE_ALARM)
    private fun toneName(k: String): String { val u = RingtoneManager.getActualDefaultRingtoneUri(sh, tones.getValue(k)) ?: return "None"; return or("") { RingtoneManager.getRingtone(sh, u)?.getTitle(sh).orEmpty() } }
    /** Who may not call, and who does not make it ring. The list is the phone's own: calls and SMS both ask it. */
    private fun shut(): List<String> = or(emptyList()) { r.query(Blocked.CONTENT_URI, arrayOf(Blocked.COLUMN_ORIGINAL_NUMBER), null, null, null)?.use { q -> generateSequence { if (q.moveToNext()) q.getString(0).orEmpty() else null }.filter { it.isNotEmpty() }.toList() } ?: emptyList() }
    private fun whose(n: String): String? = or(null) { r.query(Uri.withAppendedPath(android.provider.ContactsContract.PhoneLookup.CONTENT_FILTER_URI, Uri.encode(n)), arrayOf("display_name"), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } }
    private fun calls(): Leaf { val l = Leaf("Phone")
        l.group("", "Calls from numbers that are not among your contacts, and that you have not called lately, do not ring. They are among the missed calls.") { switch("quiet", "Silence unknown callers", Settings.Secure.getInt(r, "astra_quiet_calls", 0) == 1) }
        l.group("Blocked", "Calls and SMS from these numbers do not arrive. They are not told.") { shut().forEachIndexed { i, n -> line("ask", "free $i", whose(n)?.let { "$it, $n" } ?: n, "raw" to true, "now" to "Unblock", "note" to "They can call and write to you again.") }; line("text", "add", "Block a number", "v" to 3f) }; return l }
    private fun callsDid(id: String, x: String, on: Boolean) { when (id) { "quiet" -> Settings.Secure.putInt(r, "astra_quiet_calls", if (on) 1 else 0); "free" -> shut().getOrNull(x.trim().substringBefore(' ').toInt())?.let { android.provider.BlockedNumberContract.unblock(sh, it) }
        "add" -> { val n = x.filter { it.isDigit() || it in "+*#" }; if (n.length > 2) r.insert(Blocked.CONTENT_URI, android.content.ContentValues().apply { put(Blocked.COLUMN_ORIGINAL_NUMBER, n) }) } } }
    private fun sound(): Leaf { val l = Leaf("Sound"); val m = audio.ringerMode; l.group { pick("mode 2", "Ring", m == AudioManager.RINGER_MODE_NORMAL); pick("mode 1", "Vibrate", m == AudioManager.RINGER_MODE_VIBRATE); pick("mode 0", "Silent", m == AudioManager.RINGER_MODE_SILENT) }
        l.group("Volume") { for ((k, n, s) in streams) slide("vol-$k", n, loud(s), "speaker") }
        l.group { go("tone ring", "Ringtone", "now" to toneName("ring")); go("tone note", "Notification sound", "now" to toneName("note")); go("tone alarm", "Alarm sound", "now" to toneName("alarm")) }
        l.group { switch("vibrate_when_ringing", "Vibrate when it rings", flag("vibrate_when_ringing", 0)); switch("haptic_feedback_enabled", "Vibrate on touch", flag("haptic_feedback_enabled")); switch("sound_effects_enabled", "Sounds on touch", flag("sound_effects_enabled")); switch("dtmf_tone", "Sounds of the number pad", flag("dtmf_tone")); switch("charge", "Sound when charging starts", Settings.Secure.getInt(r, "charging_sounds_enabled", 1) == 1) }
        return l }
    private fun soundDid(id: String, x: String, on: Boolean) { when { id == "mode" -> audio.ringerMode = x.substringBefore(' ').toInt(); id == "charge" -> Settings.Secure.putInt(r, "charging_sounds_enabled", if (on) 1 else 0)
        id.startsWith("vol-") -> { val s = streams.first { it.first == id.drop(4) }.third; val n = Math.round(x.toFloat() * audio.getStreamMaxVolume(s)).coerceAtLeast(audio.getStreamMinVolume(s)); if (n != audio.getStreamVolume(s)) { audio.setStreamVolume(s, n, 0); if (s != AudioManager.STREAM_MUSIC) audio.playSoundEffect(AudioManager.FX_KEY_CLICK) } }
        else -> { Settings.System.putInt(r, id, if (on) 1 else 0); if (id == "sound_effects_enabled") if (on) audio.loadSoundEffects() else audio.unloadSoundEffects() } } }
    private var plays: Ringtone? = null
    private fun quiet() { plays?.stop(); plays = null }
    private val had = HashMap<String, List<Pair<String, Uri>>>()
    private fun tone(k: String): Leaf { val l = Leaf(when (k) { "ring" -> "Ringtone"; "note" -> "Notification sound"; else -> "Alarm sound" }); val now = RingtoneManager.getActualDefaultRingtoneUri(sh, tones.getValue(k))
        val v = had.getOrPut(k) { val m = RingtoneManager(sh).apply { setType(tones.getValue(k)) }; val c = m.cursor; val o = ArrayList<Pair<String, Uri>>(); while (c.moveToNext()) o += c.getString(RingtoneManager.TITLE_COLUMN_INDEX) to m.getRingtoneUri(c.position); o }
        l.group { pick("none", "None", now == null); v.forEachIndexed { n, (t, u) -> pick("t$n", t, now != null && or(false) { u.lastPathSegment == now.lastPathSegment }, "raw" to true) } }; return l }
    private fun toneDid(k: String, id: String, x: String) { quiet(); val u = if (id == "none") null else had[k]?.getOrNull(id.drop(1).toInt())?.second ?: return; RingtoneManager.setActualDefaultRingtoneUri(sh, tones.getValue(k), u); if (u != null) plays = RingtoneManager.getRingtone(sh, u)?.apply { if (k == "alarm") audioAttributes = android.media.AudioAttributes.Builder().setUsage(android.media.AudioAttributes.USAGE_ALARM).build(); isLooping = false; play() } }

    // ---- focus
    private val notes = get(NotificationManager::class.java)!!
    private fun focus(): Leaf { val l = Leaf("Focus"); val p = notes.notificationPolicy; val c = p.priorityCategories; fun has(k: Int) = c and k != 0
        val who = if (!has(NotificationManager.Policy.PRIORITY_CATEGORY_CALLS)) "nobody" else when (p.priorityCallSenders) { NotificationManager.Policy.PRIORITY_SENDERS_ANY -> "any"; NotificationManager.Policy.PRIORITY_SENDERS_CONTACTS -> "known"; else -> "star" }
        l.group(foot = "Nothing rings and no notification lights up the screen, except for what is allowed here.") { switch("on", "Focus", notes.currentInterruptionFilter > NotificationManager.INTERRUPTION_FILTER_ALL, "sym" to "moon.fill", "col" to 0x5a54d8) }
        l.group(foot = "Whoever turns it on or off by hand is obeyed until the next time.") { switch("night", "Every night", sh.night.wanted()); if (sh.night.wanted()) hours("Begins at", sh.night.from(), "Ends at", sh.night.to()) }
        l.group("Calls and messages from") { pick("any", "Everybody", who == "any"); pick("known", "My contacts", who == "known"); pick("star", "My favourites", who == "star"); pick("nobody", "Nobody", who == "nobody") }
        l.group { switch("twice", "Whoever calls twice", has(NotificationManager.Policy.PRIORITY_CATEGORY_REPEAT_CALLERS), "note" to "A second call within 15 minutes comes through."); switch("alarms", "Alarms", has(NotificationManager.Policy.PRIORITY_CATEGORY_ALARMS)); switch("media", "Media", has(NotificationManager.Policy.PRIORITY_CATEGORY_MEDIA)); switch("events", "Reminders and events", has(NotificationManager.Policy.PRIORITY_CATEGORY_REMINDERS)) }
        return l }
    private fun focusDid(id: String, x: String, on: Boolean) { when (id) { "on" -> return sh.sys.set("focus", if (on) 1.0 else 0.0); "night" -> return sh.night.want(on); "from" -> return sh.night.hours(from = Night.of(x.toFloat())); "to" -> return sh.night.hours(to = Night.of(x.toFloat())) }; val p = notes.notificationPolicy; var c = p.priorityCategories; var who = p.priorityCallSenders; val talk = NotificationManager.Policy.PRIORITY_CATEGORY_CALLS or NotificationManager.Policy.PRIORITY_CATEGORY_MESSAGES; fun put(k: Int) { c = if (on) c or k else c and k.inv() }
        when (id) { "any" -> { c = c or talk; who = NotificationManager.Policy.PRIORITY_SENDERS_ANY }; "known" -> { c = c or talk; who = NotificationManager.Policy.PRIORITY_SENDERS_CONTACTS }; "star" -> { c = c or talk; who = NotificationManager.Policy.PRIORITY_SENDERS_STARRED }; "nobody" -> c = c and talk.inv()
            "twice" -> put(NotificationManager.Policy.PRIORITY_CATEGORY_REPEAT_CALLERS); "alarms" -> put(NotificationManager.Policy.PRIORITY_CATEGORY_ALARMS); "media" -> put(NotificationManager.Policy.PRIORITY_CATEGORY_MEDIA); "events" -> put(NotificationManager.Policy.PRIORITY_CATEGORY_REMINDERS or NotificationManager.Policy.PRIORITY_CATEGORY_EVENTS) }
        notes.notificationPolicy = NotificationManager.Policy(c, who, who, p.suppressedVisualEffects) }

    // ---- the screen
    private val offs = listOf(15_000 to "15 seconds", 30_000 to "30 seconds", 60_000 to "1 minute", 120_000 to "2 minutes", 300_000 to "5 minutes", 600_000 to "10 minutes")
    private fun offNow() = Settings.System.getInt(r, Settings.System.SCREEN_OFF_TIMEOUT, 30_000)
    private val fast by lazy { or(60f) { get(android.hardware.display.DisplayManager::class.java)!!.getDisplay(0).supportedModes.maxOf { it.refreshRate } } }
    private fun words() = (((Settings.System.getFloat(r, Settings.System.FONT_SCALE, 1f)) - 0.85f) / 0.55f).coerceIn(0f, 1f)
    private var spoken: Runnable? = null
    /** (all apps draw themselves again for it: so only when the finger stands still) */
    private fun letters(v: Float) { spoken?.let(back::removeCallbacks); val x = Runnable { Settings.System.putFloat(r, Settings.System.FONT_SCALE, Math.round((0.85f + v * 0.55f) * 20) / 20f) }; spoken = x; back.postDelayed(x, 350) }
    private fun dark() = sh.sys.dark(); private val mode get() = get(android.app.UiModeManager::class.java)!!; private fun minutes(t: java.time.LocalTime) = t.hour * 60 + t.minute
    /** Two hours of the day, each on a slide. */
    private fun Lines.hours(a: String, from: Int, b: String, to: Int) { slide("from", a, Night.at(from), "hour", "now" to Night.say(sh, from)); slide("to", b, Night.at(to), "hour", "now" to Night.say(sh, to)) }
    private fun display(): Leaf { val l = Leaf("Display"); val d = dark(); val alone = mode.nightMode == android.app.UiModeManager.MODE_NIGHT_CUSTOM; l.group("Appearance") { pick("light", "Light", !d && !alone); pick("dark", "Dark", d && !alone); pick("byhour", "Light by day, dark at night", alone); if (alone) hours("Dark from", minutes(mode.customNightModeStart), "Light from", minutes(mode.customNightModeEnd)) }
        l.group("Brightness") { slide("bright", "", sh.sys.light(), "sun"); switch("auto", "Adjust automatically", Settings.System.getInt(r, Settings.System.SCREEN_BRIGHTNESS_MODE, 0) == 1) }
        val warm = Settings.Secure.getInt(r, "night_display_color_temperature", 2850); val auto = Settings.Secure.getInt(r, "night_display_auto_mode", 0) == 2
        l.group(foot = "Fewer blue tones are easier on the eyes in the evening.") { switch("night", "Night light", Settings.Secure.getInt(r, "night_display_activated", 0) == 1); switch("dusk", "From sunset to sunrise", auto); slide("warm", "Warmth", ((4082 - warm) / 1486f).coerceIn(0f, 1f), "moon") }
        l.group { go("off", "Turn the screen off after", "now" to (offs.minByOrNull { Math.abs(it.first - offNow()) }!!.second)); if (fast > 65) switch("smooth", "Smooth motion", Settings.System.getFloat(r, "peak_refresh_rate", fast) > 65, "note" to w("Up to {} pictures a second. Without it the battery lasts longer.", Math.round(fast))); switch("turn", "Rotate automatically", Settings.System.getInt(r, Settings.System.ACCELEROMETER_ROTATION, 0) == 1) }
        if (Doze.can(sh)) l.group(foot = "The time and who has written stay to be seen, very dark, while the phone rests.") { switch("rests", "Always-on display", Doze.wanted(sh)) }
        l.group(foot = "On its side at the charger the phone shows a large clock, a month or the day.") { switch("stand", "Bedside clock", sh.stand.wanted()) }
        l.group("Text size", "Apps follow it as well.") { slide("text", "", words(), "text") }
        return l }
    private fun displayDid(id: String, x: String, on: Boolean) { when (id) { "light", "dark" -> { mode.nightMode = if (id == "dark") android.app.UiModeManager.MODE_NIGHT_YES else android.app.UiModeManager.MODE_NIGHT_NO; sh.walls.turn() }; "byhour" -> { if (sh.store().getInt("dark.from", -1) < 0) { sh.store().edit().putInt("dark.from", 1).apply(); mode.customNightModeStart = Night.time(20 * 60); mode.customNightModeEnd = Night.time(7 * 60) }; mode.nightMode = android.app.UiModeManager.MODE_NIGHT_CUSTOM }; "from" -> { mode.customNightModeStart = Night.time(Night.of(x.toFloat())) }; "to" -> { mode.customNightModeEnd = Night.time(Night.of(x.toFloat())) }; "bright" -> sh.sys.set("light", x.toDouble()); "auto" -> Settings.System.putInt(r, Settings.System.SCREEN_BRIGHTNESS_MODE, if (on) 1 else 0); "night" -> sh.sys.set("night", if (on) 1.0 else 0.0)
        "dusk" -> Hidden.call(sh.getSystemService("color_display"), "setNightDisplayAutoMode", if (on) 2 else 0); "warm" -> Hidden.call(sh.getSystemService("color_display"), "setNightDisplayColorTemperature", (4082 - x.toFloat() * 1486).toInt()); "smooth" -> { Settings.System.putFloat(r, "peak_refresh_rate", if (on) fast else 60f); Settings.System.putFloat(r, "min_refresh_rate", 0f) }
        "rests" -> Doze.want(sh, on); "stand" -> sh.stand.want(on); "turn" -> sh.sys.set("turn", if (on) 1.0 else 0.0); "text" -> letters(x.toFloat()) } }
    private fun off(): Leaf { val l = Leaf("Turn the screen off after"); val n = offs.minByOrNull { Math.abs(it.first - offNow()) }!!.first; l.group { for ((ms, t) in offs) pick("$ms", t, ms == n) }; return l }

    // ---- the picture behind everything
    private val shown = HashSet<String>()
    private fun wall(): Leaf { val l = Leaf("Wallpaper"); val on = sh.walls.on(); val d = dark(); val k = if (d) "dark" else "light"; for (n in sh.walls.names) if (shown.add("$n.$k")) safe(n) { sh.walls.draw(n, d, 360, 360 * sh.h / sh.w)?.let { sh.picture("pic.wall.$n.$k", it) } }
        l.group("", "They turn light or dark with the rest of the phone.") { line("pics", "take", "", "pics" to JSONArray(sh.walls.names.map { JSONArray(listOf(it, "pic.wall.$it.$k", it == on)) })) }; l.group { go("photo", "Choose a photo", "sym" to "images-square.fill", "col" to 0x7f63e8); go("clockface", "Lock Screen", "sym" to "clock.fill", "col" to 0x2f8bf0) }; return l }
    private fun clockface(): Leaf { val l = Leaf("Lock Screen"); val s = sh.sys; val f = s.face(); val h = s.heavy(f); val on = sh.walls.on().orEmpty(); val k = if (dark()) "dark" else "light"; val now = java.util.Calendar.getInstance(); val time = "${now[java.util.Calendar.HOUR_OF_DAY]}:${"%02d".format(java.util.Locale.ROOT, now[java.util.Calendar.MINUTE])}"
        if (on in sh.walls.names && shown.add("$on.$k")) safe(on) { sh.walls.draw(on, dark(), 360, 360 * sh.h / sh.w)?.let { sh.picture("pic.wall.$on.$k", it) } }
        l.group { line("clock", "", android.text.format.DateFormat.format(android.text.format.DateFormat.getBestDateTimePattern(java.util.Locale.getDefault(), "EEEEdMMMM"), now).toString().replaceFirstChar { it.uppercase() }, "raw" to true, "note" to time, "now" to f.first, "v" to h.toFloat(), "col" to s.shade(), "icon" to if (on in sh.walls.names) "pic.wall.$on.$k" else "") }
        l.group { slide("weight", "Font weight", (h - f.second) / (f.third - f.second).toFloat(), "text") }
        l.group("Colour") { line("inks", "ink", "", "col" to s.shade()) }
        l.group("Clock") { line("faces", "font", "", "note" to time, "pics" to JSONArray(s.clocks.map { JSONArray(listOf(it.first, "${s.heavy(it)}", it == f)) })) }; return l }
    private fun clockDid(id: String, x: String) { val s = sh.sys; val f = s.face(); val e = sh.store().edit(); when (id) { "weight" -> e.putInt("clock ${f.first}", Math.round((f.second + x.toFloat() * (f.third - f.second)) / 50f) * 50); "ink" -> e.putInt("clock ink", x.toInt()); "font" -> e.putString("clock", x) }; e.apply(); s.letters() }
    private fun photo(): Leaf { val l = Leaf("Choose a photo"); val u = MediaStore.Images.Media.EXTERNAL_CONTENT_URI; val v = ArrayList<Long>(); r.query(u, arrayOf("_id"), null, null, "date_added DESC")?.use { while (it.moveToNext() && v.size < 60) v += it.getLong(0) }
        for (n in v) if (shown.add("photo.$n")) safe("photo") { sh.picture("pic.photo.$n", r.loadThumbnail(Uri.withAppendedPath(u, "$n"), Size(360, 640), null)) }
        if (v.isEmpty()) l.group { line("hero", "", "No photos yet", "sym" to "images-square.fill", "col" to 0x7f63e8, "note" to "What you take with the camera appears here.") } else l.group { line("pics", "photo", "", "pics" to JSONArray(v.map { JSONArray(listOf("$it", "pic.photo.$it", false)) })) }; return l }
    private fun wallDid(id: String, x: String) { val n = x.removeSuffix(" 1"); if (id == "take") sh.walls.take(n) else { r.openInputStream(Uri.withAppendedPath(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, n))!!.use { sh.walls.photo(it) }; sh.tell("page", "\"x>wall\"") } }

    // ---- easier to see, to hear and to touch
    private fun secure(k: String, d: Int = 0) = Settings.Secure.getInt(r, k, d)
    private fun helpers() = get(android.view.accessibility.AccessibilityManager::class.java)!!.installedAccessibilityServiceList
    private fun helping() = Settings.Secure.getString(r, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty().split(':').filter { it.isNotEmpty() }
    private val filters = listOf(-1 to "Off", 0 to "Shades of grey", 11 to "Weak red", 12 to "Weak green", 13 to "Weak blue")
    private fun filter() = if (secure("accessibility_display_daltonizer_enabled") == 1) secure("accessibility_display_daltonizer", 12) else -1
    private fun access(): Leaf { val l = Leaf("Accessibility"); l.group("Text size") { slide("text", "", words(), "text"); switch("bold", "Bold text", secure("font_weight_adjustment") >= 300) }
        l.group("Seeing") { switch("contrast", "Text with more contrast", secure("high_text_contrast_enabled") == 1); switch("invert", "Inverted colours", secure("accessibility_display_inversion_enabled") == 1); go("colours", "Colour filters", "now" to (filters.firstOrNull { it.first == filter() }?.second ?: "Off")); switch("calm", "Less motion in apps", Settings.Global.getFloat(r, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f) }
        l.group("Hearing") { switch("mono", "Both sides the same", Settings.System.getInt(r, "master_mono", 0) == 1, "note" to "Left and right play the same, for whoever hears with one ear."); slide("balance", "Balance", ((Settings.System.getFloat(r, "master_balance", 0f) + 1) / 2), "speaker") }
        val t = secure("long_press_timeout", 400); l.group("How long a touch is held") { pick("hold 400", "Short", t < 700); pick("hold 1000", "Medium", t in 700..1200); pick("hold 1500", "Long", t > 1200) }
        val on = helping(); l.group("Helpers", "They read what is on the screen and can act for you. Turn on only those you trust.") { for (s in helpers()) { val c = android.content.ComponentName.unflattenFromString(s.id) ?: continue; switch("help ${c.flattenToString()}", s.resolveInfo.loadLabel(sh.packageManager).toString(), c.flattenToString() in on || c.flattenToShortString() in on, "raw" to true) } }
        return l }
    private fun accessDid(id: String, x: String, on: Boolean) { fun put(k: String) = Settings.Secure.putInt(r, k, if (on) 1 else 0)
        when (id) { "text" -> letters(x.toFloat()); "bold" -> Settings.Secure.putInt(r, "font_weight_adjustment", if (on) 300 else 0); "contrast" -> put("high_text_contrast_enabled"); "invert" -> put("accessibility_display_inversion_enabled")
        "calm" -> for (k in listOf(Settings.Global.ANIMATOR_DURATION_SCALE, Settings.Global.WINDOW_ANIMATION_SCALE, Settings.Global.TRANSITION_ANIMATION_SCALE)) Settings.Global.putFloat(r, k, if (on) 0f else 1f)
        "mono" -> Settings.System.putInt(r, "master_mono", if (on) 1 else 0); "balance" -> Settings.System.putFloat(r, "master_balance", (x.toFloat() * 2 - 1).let { if (Math.abs(it) < 0.08f) 0f else it }); "hold" -> Settings.Secure.putInt(r, "long_press_timeout", x.substringBefore(' ').toInt())
        "help" -> { val c = x.substringBefore(' '); val y = x.endsWith(" 1"); val short = android.content.ComponentName.unflattenFromString(c)!!.flattenToShortString(); val v = helping().filter { it != c && it != short } + if (y) listOf(c) else listOf(); Settings.Secure.putString(r, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES, v.joinToString(":")); Settings.Secure.putInt(r, Settings.Secure.ACCESSIBILITY_ENABLED, if (v.isEmpty()) 0 else 1) } } }
    private fun colours(): Leaf { val l = Leaf("Colour filters"); val n = filter(); l.group(foot = "For whoever tells some colours apart with difficulty.") { for ((k, t) in filters) pick("$k", t, k == n) }; return l }
    private fun colourDid(id: String) { val n = id.toInt(); if (n >= 0) Settings.Secure.putInt(r, "accessibility_display_daltonizer", n); Settings.Secure.putInt(r, "accessibility_display_daltonizer_enabled", if (n >= 0) 1 else 0) }

    // ---- everything else
    private val langs = listOf("en" to "English", "it" to "Italiano", "es" to "Español", "es-419" to "Español (Latinoamérica)", "fr" to "Français", "de" to "Deutsch", "pt" to "Português", "ru" to "Русский", "uk" to "Українська", "ja" to "日本語", "ko" to "한국어", "zh" to "简体中文")
    private fun general(): Leaf { val l = Leaf("General"); val n = Locale.getDefault(); l.group { go("about", "About", "sym" to "info.fill", "col" to GREY); go("store", "Storage", "sym" to "hard-drives.fill", "col" to GREY) }
        l.group { go("lang", "Language", "sym" to "translate.bold", "col" to BLUE, "now" to langs.firstOrNull { it.first == sh.language() }?.second); go("region", "Country or region", "sym" to "globe.bold", "col" to 0x32c75a, "now" to n.displayCountry); go("clock", "Date & Time", "sym" to "clock.fill", "col" to 0xff9f0a) }
        l.group { go("keyboard", "Keyboard", "sym" to "keyboard.fill", "col" to GREY, "now" to written(Keys.conf(sh).getJSONArray("langs").optString(0))) }
        l.group { go("vpn", "VPN and DNS", "sym" to "key.fill", "col" to 0x2f6df0) }
        l.group { go("tools", "For developers", "sym" to "code.bold", "col" to 0x5a54d8) }; return l }
    // ---- the keyboard (Keys.kt)
    private fun written(l: String) = langs.firstOrNull { it.first.substringBefore('-') == l }?.second ?: l
    private val hands get() = get(InputMethodManager::class.java)!!
    private val mine get() = android.content.ComponentName(sh, Keys::class.java).flattenToShortString()
    private fun keyboard(): Leaf { val l = Leaf("Keyboard"); val o = Keys.conf(sh); val ls = o.getJSONArray("langs"); fun on(k: String, d: Boolean = true) = o.optBoolean(k, d)
        l.group { go("writes", "Languages", "now" to (0 until ls.length()).joinToString { written(ls.getString(it)) }) }
        l.group("While you write", "What you write stays on this phone.") { switch("fix", "Correct mistakes", on("fix")); switch("tips", "Suggest words", on("tips")); switch("draw", "Write by sliding", on("draw")); switch("caps", "Capitals at the beginning", on("caps")); switch("dot", "Full stop with two spaces", on("dot")) }
        l.group { switch("digits", "Row of numbers", on("digits", false)); switch("sound", "Sound of the keys", on("sound", false)); switch("buzz", "Vibrate with every key", on("buzz")) }
        l.group { line("ask", "forget", "Forget learned words", "now" to "Forget", "red" to true, "note" to "The words that you have taught it are gone then.") }
        val all = hands.inputMethodList; val now = Settings.Secure.getString(r, Settings.Secure.DEFAULT_INPUT_METHOD); if (all.size > 1) l.group("Keyboards from apps", "A keyboard from an app can read everything you write with it.") { for (m in all) pick("use ${m.id}", if (m.id == mine) "astraOS" else m.loadLabel(sh.packageManager).toString(), m.id == now, "raw" to true) }
        return l }
    private fun keyDid(id: String, x: String, on: Boolean) { when (id) { "forget" -> if (on) sh.keys("forget", "null"); "use" -> hand(x.substringBeforeLast(' ')); else -> Keys.set(sh, id, on) } }
    /** The keyboard that is written with. */
    private fun hand(id: String) { val had = Settings.Secure.getString(r, Settings.Secure.ENABLED_INPUT_METHODS).orEmpty().split(':').filter { it.isNotEmpty() }; if (had.none { it.substringBefore(';') == id }) Settings.Secure.putString(r, Settings.Secure.ENABLED_INPUT_METHODS, (had + id).joinToString(":")); Settings.Secure.putString(r, Settings.Secure.DEFAULT_INPUT_METHOD, id) }
    /** Ours is there from the start; and again, when the app of another one is gone. */
    fun hold() { or(Unit) { val now = Settings.Secure.getString(r, Settings.Secure.DEFAULT_INPUT_METHOD); if (hands.inputMethodList.none { it.id == now }) hand(mine) } }
    private fun writes(): Leaf { val l = Leaf("Languages"); val v = Keys.conf(sh).getJSONArray("langs").let { a -> (0 until a.length()).map { a.getString(it) } }; val all = langs.map { it.first.substringBefore('-') }.distinct()
        l.group("In use", "The globe on the keyboard goes from one to the next. The first one is what it begins with.") { for (k in v) switch("l-$k", written(k), true, "raw" to true) }; l.group("More languages") { for (k in all - v.toSet()) switch("l-$k", written(k), false, "raw" to true) }; return l }
    private fun writeDid(id: String, on: Boolean) { val k = id.removePrefix("l-"); val a = Keys.conf(sh).getJSONArray("langs"); val v = (0 until a.length()).map { a.getString(it) }.filter { it != k } + if (on) listOf(k) else listOf(); if (v.isNotEmpty()) Keys.set(sh, "langs", JSONArray(v)) }
    private fun named(n: String) { Settings.Global.putString(r, Settings.Global.DEVICE_NAME, n); bt?.setName(n); sh.first.place() }
    private fun about(): Leaf { val l = Leaf("About"); l.group { line("hero", "", sh.first.name(), "raw" to true, "icon" to "astra", "note" to w("astraOS {}", BuildConfig.VERSION_NAME.removeSuffix(".0"))) }
        l.group("Name") { line("text", "name", "Name", "v" to 1f, "now" to (Settings.Global.getString(r, Settings.Global.DEVICE_NAME) ?: sh.first.name())) }
        l.group { info("Model", "${Build.MANUFACTURER.replaceFirstChar { it.titlecase(Locale.ROOT) }} ${Build.MODEL}"); info("Chip", listOf(Build.SOC_MANUFACTURER, Build.SOC_MODEL).filter { it != Build.UNKNOWN && it.isNotEmpty() }.joinToString(" ")); info("Memory", or(null) { val m = android.app.ActivityManager.MemoryInfo(); get(android.app.ActivityManager::class.java)!!.getMemoryInfo(m); "${Math.ceil(m.totalMem / 1e9).toInt()} GB" }); info("Serial number", or(null) { Build.getSerial().takeIf { it != Build.UNKNOWN } }); info("IMEI", or(null) { if (there()) tel!!.imei else null }) }
        l.group { info("Security of", or(null) { val d = java.text.SimpleDateFormat("yyyy-MM-dd", Locale.ROOT).parse(Build.VERSION.SECURITY_PATCH)!!; DateFormat.getLongDateFormat(sh).format(d) }); info("Kernel", "Linux " + System.getProperty("os.version").orEmpty().substringBefore('-')); info("On since", or(null) { val m = SystemClock.elapsedRealtime() / 60000; if (m >= 2880) w("{} days", m / 1440) else if (m >= 120) w("{} hours", m / 60) else w("{} minutes", m) }) }
        l.group { go("rights", "Licences") }
        return l }
    /** What the phone is made of, and under which terms (mobile/licences.py). */
    private var made: java.lang.ref.SoftReference<JSONObject>? = null
    private fun made() = made?.get() ?: JSONObject(sh.assets.open("astra/phone-licences.json").use { it.readBytes().decodeToString() }).also { made = java.lang.ref.SoftReference(it) }
    private fun rights(): Leaf { val l = Leaf("Licences"); val j = made(); for ((k, h) in listOf("phone" to "", "art" to "Letters and pictures", "ours" to "Parts of the programs")) l.group(h, if (k == "phone") "The source code of astraOS is at github.com/tnuproject/astraos. The notices of every part of Android are in the file /system/etc/NOTICE.xml.gz of this phone." else "") {
        val a = j.getJSONArray(k); for (i in 0 until a.length()) { val x = a.getJSONArray(i); go("right $k $i", x.getString(0), "raw" to true, "now" to x.getString(2)) } }; return l }
    private fun right(q: String): Leaf { val j = made(); val x = j.getJSONArray(q.substringBefore(' ')).getJSONArray(q.substringAfter(' ').toIntOrNull() ?: 0); val l = Leaf(x.getString(0)); l.group("", x.getString(3)) { info("Version", x.getString(1)); info("Licence", x.getString(2)) }
        val t = x.getJSONArray(4); for (i in 0 until t.length()) l.group { line("prose", "", j.getJSONArray("texts").getString(t.getInt(i)), "raw" to true) }; return l }
    private fun global(k: String) = Settings.Global.getInt(r, k, 1) == 1
    private fun clock(): Leaf { val l = Leaf("Date & Time"); val a = global(Settings.Global.AUTO_TIME); val z = global(Settings.Global.AUTO_TIME_ZONE); l.group { switch("auto", "Set the time automatically", a); switch("where", "Set the time zone automatically", z); if (!z) go("zone", "Time Zone", "now" to TimeZone.getDefault().id.substringAfterLast('/').replace('_', ' ')) }
        l.group { switch("24", "24 hours", DateFormat.is24HourFormat(sh)) }; val now = System.currentTimeMillis(); l.group { info("Now", "${DateFormat.getLongDateFormat(sh).format(now)}, ${DateFormat.getTimeFormat(sh).format(now)}") }; return l }
    private fun clockDid(id: String, on: Boolean) { when (id) { "auto" -> Settings.Global.putInt(r, Settings.Global.AUTO_TIME, if (on) 1 else 0); "where" -> Settings.Global.putInt(r, Settings.Global.AUTO_TIME_ZONE, if (on) 1 else 0); "24" -> { Settings.System.putString(r, Settings.System.TIME_12_24, if (on) "24" else "12"); sh.sendBroadcast(Intent(Intent.ACTION_TIME_CHANGED).putExtra("android.intent.extra.TIME_PREF_24_HOUR_FORMAT", if (on) 1 else 0)); sh.sys.time() } } }
    private var seekZone = ""; private var seekLand = ""
    private fun zone(): Leaf { val l = Leaf("Time Zone"); val names = android.icu.text.TimeZoneNames.getInstance(android.icu.util.ULocale.getDefault()); val here = TimeZone.getDefault().id; val t = java.util.Date(); val f = DateFormat.getTimeFormat(sh); fun name(z: String) = names.getExemplarLocationName(z) ?: z.substringAfterLast('/').replace('_', ' ')
        val any = seekZone.trim().lowercase(); val v = android.icu.util.TimeZone.getAvailableIDs(android.icu.util.TimeZone.SystemTimeZoneType.CANONICAL_LOCATION, if (any.isEmpty()) Locale.getDefault().country.ifEmpty { null } else null, null).filter { any.isEmpty() || any in name(it).lowercase() || any in it.lowercase() }.sortedBy { name(it) }.take(60)
        l.group { line("text", "seek", "Search for a city", "v" to 1f, "now" to seekZone) }; l.group { for (z in v) pick(z, name(z), z == here, "raw" to true, "now" to f.apply { timeZone = TimeZone.getTimeZone(z) }.format(t)) }; return l }
    private fun lang(): Leaf { val l = Leaf("Language"); val n = sh.language(); l.group { for ((k, t) in langs) pick(k, t, k == n, "raw" to true) }; return l }
    private fun region(): Leaf { val l = Leaf("Country or region"); val n = Locale.getDefault(); val any = seekLand.trim().lowercase(); val order = java.text.Collator.getInstance(n); val v = Locale.getISOCountries().map { it to Locale("", it).getDisplayCountry(n) }.filter { any.isEmpty() || any in it.second.lowercase() }.sortedWith { a, b -> if ((a.first == n.country) != (b.first == n.country)) (if (a.first == n.country) -1 else 1) else order.compare(a.second, b.second) }
        l.group { line("text", "seek", "Search for a country", "v" to 1f, "now" to seekLand) }; l.group { for ((k, t) in v) pick(k, t, k == n.country, "raw" to true) }; return l }
    private fun tools(): Leaf { val l = Leaf("For developers"); l.group(foot = "A computer on the cable can try apps, copy files and read what the system writes. Only for computers you trust.") { switch("usb", "Computers on the cable", Settings.Global.getInt(r, Settings.Global.ADB_ENABLED, 0) == 1) }
        l.group { switch("awake", "Stay on while charging", Settings.Global.getInt(r, Settings.Global.STAY_ON_WHILE_PLUGGED_IN, 0) != 0); switch("touch", "Show touches", Settings.System.getInt(r, "show_touches", 0) == 1) }; return l }
    private fun toolDid(id: String, on: Boolean) { when (id) { "usb" -> { Settings.Global.putInt(r, Settings.Global.DEVELOPMENT_SETTINGS_ENABLED, if (on) 1 else 0); Settings.Global.putInt(r, Settings.Global.ADB_ENABLED, if (on) 1 else 0) }; "awake" -> Settings.Global.putInt(r, Settings.Global.STAY_ON_WHILE_PLUGGED_IN, if (on) 15 else 0); "touch" -> Settings.System.putInt(r, "show_touches", if (on) 1 else 0) } }

    companion object { const val BLUE = 0x2f8bf0; const val GREY = 0x8a8a94 }
}

/** Apps ask for a page of the settings by its name in Android: they get ours. */
class Door : Activity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); val i = intent; val p = i.data?.schemeSpecificPart?.takeIf { i.data?.scheme == "package" } ?: i.getStringExtra("android.provider.extra.APP_PACKAGE") ?: i.getStringExtra("package_name"); val a = i.action.orEmpty().removePrefix("android.settings.").removePrefix("panel.action.")
        // ("show my downloads" is not a page: our Files, there)
        if (a == "android.intent.action.VIEW_DOWNLOADS") { val d = android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS); runCatching { d.mkdirs(); startActivity(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setClassName("it.astraos.files", "it.astraos.player.Main").putExtra("files", org.json.JSONArray().put(d.path).toString()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.onFailure { Log.w(Shell.TAG, "downloads: $it") }; finish(); return }
        val app = p?.takeIf { n -> runCatching { packageManager.getPackageInfo(n, 0) }.isSuccess }
        val to = when { app != null -> "x>apps>app $app"; a == "SETTINGS" -> "settings"; "UPDATE" in a -> "update"; "VPN" in a || "vpn" in a || "PRIVATE_DNS" in a -> "x>general>vpn"; "APP_USAGE" in a -> "x>time"; "BLUETOOTH" in a -> "x>bt"; a == "TETHER_SETTINGS" || "HOTSPOT" in a -> "x>cell>spot"; "WIFI" in a || a == "INTERNET_CONNECTIVITY" -> "x>wifi"; "ROAMING" in a || "NETWORK" in a || "APN" in a || "WIRELESS" in a || "AIRPLANE" in a || "DATA_USAGE" in a -> "x>cell"; "SECURITY" in a || "BIOMETRIC" in a || "FINGERPRINT" in a || a.startsWith("FACE_") || a == "android.app.action.SET_NEW_PASSWORD" -> "x>lock"
            "ZEN" in a -> "x>focus"; "NOTIFICATION" in a -> "x>notes"; "SOUND" in a || a == "VOLUME" -> "x>sound"; "DISPLAY" in a || "NIGHT" in a || "DARK" in a || "AUTO_ROTATE" in a -> "x>display"; "SET_WALLPAPER" in a -> "x>wall"; "LOCK_SCREEN" in a -> "x>wall>clockface"; "CALL_SETTINGS" in a -> "x>calls"; "BATTERY" in a || "POWER_USAGE" in a -> "x>battery"; "DEFAULT_APPS" in a || "HOME_SETTINGS" in a -> "x>apps>defaults"; "APPLICATION" in a -> "x>apps"; "ACCESSIBILITY" in a || "TEXT_READING" in a -> "x>access"
            "ACCOUNT" in a || "SYNC" in a -> "x>google"; "LOCATION" in a || "PRIVACY" in a -> "x>privacy"; "CREDENTIAL" in a || "AUTOFILL" in a -> "x>keys"; "INPUT_METHOD" in a -> "x>general>keyboard"; "LOCALE" in a || "LANGUAGE" in a -> "x>general>lang"; "DATE" in a -> "x>general>clock"; "STORAGE" in a -> "x>general>store"; "DEVICE_INFO" in a || "ABOUT" in a -> "x>general>about"; "DEVELOPMENT" in a -> "x>general>tools"; "ACCESS" in a || "OVERLAY" in a || "MANAGE" in a -> "x>apps"; else -> "settings" }
        Log.i(Shell.TAG, "settings: $a leads to $to"); Shell.now?.tell("page", JSONObject.quote(to)); setResult(RESULT_OK); finish() }
}
