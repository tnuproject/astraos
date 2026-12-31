package it.astraos.sysboard

import android.app.Activity
import android.app.NotificationManager
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.ResolveInfo
import android.hardware.SensorPrivacyManager
import android.hardware.usb.UsbAccessory
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbManager
import android.net.Uri
import android.os.Bundle
import android.os.IBinder
import android.os.UserHandle
import android.os.UserManager
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject

/**
 * Questions of the system, on our own sheet: Android starts one of these in place of its own windows (mobile/android/look,
 * config.xml). What a yes does is the same as there; whoever puts the sheet away has said no.
 */
abstract class Ask : Activity() {
    protected lateinit var sh: Shell; private var said = false; private var ear: BroadcastReceiver? = null
    /** What is asked, or nothing: then there is nothing to ask. */
    protected abstract fun ask(): JSONObject?
    protected abstract fun yes(id: String)
    protected open fun no() {}
    override fun onCreate(b: Bundle?) {
        super.onCreate(b); val s = Shell.now; if (s == null) { finish(); return }; sh = s; setFinishOnTouchOutside(false)
        val o = runCatching { ask() }.onFailure { Log.w(Shell.TAG, "ask: $it") }.getOrNull(); if (isFinishing) { said = true; return }; if (o == null) { finish(); return }
        Offers.show(s, o) { x -> tap(x) }
    }
    private fun tap(x: String) { if (x.startsWith("=")) { yes(x); return }; if (said) return; said = true; runCatching { if (x == "" || x == "no") no() else yes(x) }.onFailure { Log.w(Shell.TAG, "ask: ${it.cause ?: it}") }; if (!stays) finish() }
    /** (something else is asked first; `finish` comes later) */
    protected var stays = false
    /** It has settled itself: the cable is out, the network is gone. */
    protected fun over() { if (!said) { said = true; runCatching { no() }; Offers.away(sh) }; finish() }
    protected fun gone(what: String, test: (Intent) -> Boolean) { ear = object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { if (test(i)) over() } }.also { registerReceiver(it, IntentFilter(what), RECEIVER_EXPORTED) } }
    override fun onDestroy() { ear?.let { runCatching { unregisterReceiver(it) } }; if (isFinishing && !said && ::sh.isInitialized) { said = true; runCatching { no() }; Offers.away(sh) }; super.onDestroy() }
    override fun finish() { super.finish(); @Suppress("DEPRECATION") overridePendingTransition(0, 0) }

    protected fun w(s: String, vararg with: String): String { var o = Rom.word(s); for (x in with) o = o.replaceFirst("{}", x); return o }
    protected fun sheet(title: String, text: String, face: String, vararg k: JSONArray) = JSONObject().put("title", title).put("text", text).put("face", face).put("knobs", JSONArray(k.toList()))
    protected fun knob(id: String, word: String, strong: Boolean = false) = JSONArray(listOf(id, word, strong))
    protected fun allow() = arrayOf(knob("no", "Don't allow"), knob("yes", "Allow", true))
    /** Its name and its picture, as they are on the home screen; nobody can put more than a line in there. */
    protected fun app(p: String): Pair<String, String> { sh.apps.known(p)?.let { return it.first to it.second }; val i = packageManager.getApplicationInfo(p, 0); runCatching { sh.picture("app.$p", sh.apps.face(i.loadIcon(packageManager))) }
        val n = i.loadLabel(packageManager).toString().filter { !it.isISOControl() && Character.getType(it).let { t -> t != Character.FORMAT.toInt() && t != Character.LINE_SEPARATOR.toInt() && t != Character.PARAGRAPH_SEPARATOR.toInt() } }.trim().take(40).ifEmpty { p }; return n to "plate:app.$p" }
}

/** The files of the phone, all of them: Android leads to a switch in its settings for it. Who it is about is said by its own name. */
class AskFiles : Ask() {
    private var pack = ""; private val op = "android:manage_external_storage"; private val ops by lazy { getSystemService(android.app.AppOpsManager::class.java) }
    private fun uid() = packageManager.getPackageUid(pack, 0)
    override fun ask(): JSONObject? {
        pack = intent.data?.schemeSpecificPart ?: return null; val i = packageManager.getPackageInfo(pack, android.content.pm.PackageManager.GET_PERMISSIONS); if (i.requestedPermissions?.contains(android.Manifest.permission.MANAGE_EXTERNAL_STORAGE) != true) return null
        if (ops.unsafeCheckOpNoThrow(op, uid(), pack) == android.app.AppOpsManager.MODE_ALLOWED) { setResult(RESULT_OK); return null }
        val (n, f) = app(pack); return sheet(w("“{}” would like to see the files on this phone", n), w("Photos, documents and downloads. Settings, Apps can change this at any time."), f, *allow())
    }
    override fun yes(id: String) { Hidden.call(ops, "setMode", op, uid(), pack, android.app.AppOpsManager.MODE_ALLOWED); setResult(RESULT_OK) }
    override fun no() { setResult(RESULT_CANCELED) }
}

/** A network that an app knows the word for: one that the camera has read from a code, or an app of a hotel. */
class AskNets : Ask() {
    private var l = listOf<android.net.wifi.WifiNetworkSuggestion>()
    override fun ask(): JSONObject? {
        l = intent.getParcelableArrayListExtra(android.provider.Settings.EXTRA_WIFI_NETWORK_LIST, android.net.wifi.WifiNetworkSuggestion::class.java).orEmpty().filter { !it.ssid.isNullOrEmpty() }.take(5); if (l.isEmpty()) return null
        val n = l.joinToString(", ") { it.ssid!!.filter { c -> !c.isISOControl() }.take(32) }; return sheet(w("Connect to “{}”?", n), w("The phone remembers this network and connects to it whenever it is near."), "settings", knob("no", "Cancel"), knob("yes", "Connect", true))
    }
    override fun yes(id: String) { for (x in l) sh.first.act("join " + JSONObject().put("name", x.ssid).put("word", x.passphrase.orEmpty())); setResult(RESULT_OK, Intent().putIntegerArrayListExtra(android.provider.Settings.EXTRA_WIFI_NETWORK_RESULT_LIST, ArrayList(l.map { android.provider.Settings.ADD_WIFI_RESULT_SUCCESS }))) }
    override fun no() { setResult(RESULT_CANCELED) }
}

/** A computer at the cable wants to work on the phone (Astra Code, `astra`, adb). */
class AskComputer : Ask() {
    private val adb by lazy { Hidden.service("adb", "android.debug.IAdbManager") }; private var key = ""
    override fun ask(): JSONObject? { key = intent.getStringExtra("key") ?: return null; val f = intent.getStringExtra("fingerprints") ?: return null; gone("android.hardware.usb.action.USB_STATE") { !it.getBooleanExtra("connected", true) }
        return sheet("Trust this computer?", w("It can install apps and read what is on this phone while it is plugged in.") + "\n\n" + f, "terminal", knob("yes", "Trust", true), knob("always", "Always trust this computer"), knob("no", "Don't trust")) }
    override fun yes(id: String) { Hidden.call(adb, "allowDebugging", id == "always", key) }
    override fun no() { Hidden.call(adb, "denyDebugging") }
}
/** The same over Wi-Fi: this network is asked about once. */
class AskNetwork : Ask() {
    private val adb by lazy { Hidden.service("adb", "android.debug.IAdbManager") }; private var at = ""; private var net = ""
    override fun ask(): JSONObject? { at = intent.getStringExtra("bssid")?.takeIf { it.isNotEmpty() } ?: return null; val n = intent.getStringExtra("ssid").orEmpty(); net = n
        return sheet("Let computers in over this network?", w("Computers that you pair with this phone can work on it over “{}”.", n), "terminal", knob("yes", "Allow", true), knob("always", "Always allow on this network"), knob("no", "Don't allow")) }
    override fun yes(id: String) { Hidden.call(adb, "allowWirelessDebugging", id == "always", at, net) }
    override fun no() { Hidden.call(adb, "denyWirelessDebugging") }
}

/** Something was plugged in, and an app wants to use it. */
open class AskPlug : Ask() {
    protected var device: UsbDevice? = null; protected var thing: UsbAccessory? = null; protected var pack = ""; protected var uid = -1; private var always = false; private var answer: android.app.PendingIntent? = null; private var o = JSONObject()
    protected val usb by lazy { Hidden.service("usb", "android.hardware.usb.IUsbManager") }
    protected fun plugged(i: Intent): String? { device = i.getParcelableExtra(UsbManager.EXTRA_DEVICE, UsbDevice::class.java); thing = i.getParcelableExtra(UsbManager.EXTRA_ACCESSORY, UsbAccessory::class.java); if (device == null && thing == null) return null
        gone(if (device != null) UsbManager.ACTION_USB_DEVICE_DETACHED else UsbManager.ACTION_USB_ACCESSORY_DETACHED) { if (device != null) it.getParcelableExtra(UsbManager.EXTRA_DEVICE, UsbDevice::class.java)?.deviceName == device?.deviceName else true }
        return (device?.let { it.productName ?: it.deviceName } ?: thing!!.let { it.description ?: "${it.manufacturer} ${it.model}" }).take(60) }
    protected fun grant() { if (device != null) Hidden.call(usb, "grantDevicePermission", device, pack, uid, false) else Hidden.call(usb, "grantAccessoryPermission", thing, pack, uid) }
    protected fun keep(y: Boolean) { val p = if (y) pack else null; val u = Hidden.static("android.os.UserHandle", "myUserId") as? Int ?: 0; if (device != null) Hidden.call(usb, "setDevicePackage", device, p, u) else Hidden.call(usb, "setAccessoryPackage", thing, p, u) }
    /** The app hears that it is there, as if it had been open when it was plugged in. */
    protected fun open(c: ComponentName) { startActivity((if (device != null) Intent(UsbManager.ACTION_USB_DEVICE_ATTACHED).putExtra(UsbManager.EXTRA_DEVICE, device) else Intent(UsbManager.ACTION_USB_ACCESSORY_ATTACHED).putExtra(UsbManager.EXTRA_ACCESSORY, thing)).setComponent(c).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    /** A device that hears: an app without the right to do so is not given it by this way. */
    protected fun hears() = device != null && Hidden.call(device, "getHasAudioCapture") == true && packageManager.checkPermission(android.Manifest.permission.RECORD_AUDIO, pack) != PackageManager.PERMISSION_GRANTED
    protected fun always(y: Boolean) = JSONArray().put(Offers.row("=always", "Always, when it is plugged in", if (y) "check-circle.fill" else "circle"))
    override fun ask(): JSONObject? {
        val n = plugged(intent) ?: return null; uid = intent.getIntExtra(Intent.EXTRA_UID, -1); pack = intent.getStringExtra("android.hardware.usb.extra.PACKAGE") ?: return null; answer = intent.getParcelableExtra(Intent.EXTRA_INTENT, android.app.PendingIntent::class.java); val (a, f) = app(pack)
        o = sheet(w("Allow {} to use “{}”?", a, n), if (hears()) w("This app may not record sound, but this device could do it for it.") else "", f, *allow()); if (intent.getBooleanExtra("android.hardware.usb.extra.CAN_BE_DEFAULT", false) && !hears()) o.put("more", always(false)); return o
    }
    override fun yes(id: String) { if (id == "=always") { always = !always; Offers.again(sh, o.put("more", always(always))); return }; grant(); if (o.has("more")) keep(always); reply(true) }
    override fun no() = reply(false)
    private fun reply(y: Boolean) { val i = Intent().putExtra(UsbManager.EXTRA_PERMISSION_GRANTED, y); if (device != null) i.putExtra(UsbManager.EXTRA_DEVICE, device) else i.putExtra(UsbManager.EXTRA_ACCESSORY, thing); runCatching { answer?.send(this, 0, i) } }
}
/** One app knows what was plugged in: shall it open? */
class AskPlugOpen : AskPlug() {
    private lateinit var who: ResolveInfo; private var on = false; private var o = JSONObject()
    override fun ask(): JSONObject? { val n = plugged(intent) ?: return null; who = intent.getParcelableExtra("rinfo", ResolveInfo::class.java) ?: return null; pack = who.activityInfo.packageName; uid = who.activityInfo.applicationInfo.uid; val (a, f) = app(pack)
        o = sheet(w("Open {} for “{}”?", a, n), if (hears()) w("This app may not record sound, but this device could do it for it.") else "", f, knob("no", "Not now"), knob("yes", "Open", true)).put("more", always(false)); return o }
    override fun yes(id: String) { if (id == "=always") { on = !on; Offers.again(sh, o.put("more", always(on))); return }; grant(); keep(on && !hears()); open(ComponentName(pack, who.activityInfo.name)) }
    override fun no() {}
}
/** More than one app knows it. */
class AskPlugWho : AskPlug() {
    private var l = listOf<ResolveInfo>(); private var on = false; private var o = JSONObject()
    override fun ask(): JSONObject? { val t = intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java) ?: return null; val n = plugged(t) ?: return null; l = intent.getParcelableArrayListExtra("rlist", ResolveInfo::class.java)?.filter { it.activityInfo != null && it.activityInfo.packageName != "android" }.orEmpty(); if (l.isEmpty()) return null
        val g = JSONArray(); l.forEachIndexed { i, r -> val (a, f) = app(r.activityInfo.packageName); g.put(Offers.row("$i", a, f)) }; o = JSONObject().put("title", n).put("text", "Open with").put("face", "").put("goods", g).put("more", always(false)); return o }
    override fun yes(id: String) { if (id == "=always") { on = !on; Offers.again(sh, o.put("more", always(on))); return }; val r = l[id.toInt()]; pack = r.activityInfo.packageName; uid = r.activityInfo.applicationInfo.uid; grant(); keep(on); open(ComponentName(pack, r.activityInfo.name)) }
    override fun no() {}
}
/** No app knows it, but it says where one can read about it. */
class AskPlugPage : Ask() {
    private lateinit var to: Uri
    override fun ask(): JSONObject? { to = intent.getStringExtra("uri")?.let(Uri::parse)?.takeIf { it.scheme == "http" || it.scheme == "https" } ?: return null; val a = intent.getParcelableExtra(UsbManager.EXTRA_ACCESSORY, UsbAccessory::class.java)
        return sheet(a?.description?.take(60).orEmpty().ifEmpty { "Accessory" }, w("No app on this phone opens this.") + "\n" + to.toString().take(120), "browser", knob("no", "Not now"), knob("yes", "Read more", true)) }
    override fun yes(id: String) { startActivity(Intent(Intent.ACTION_VIEW, to).addCategory(Intent.CATEGORY_BROWSABLE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
}
/** Water or dirt in the socket: Android has switched it off. */
class AskPlugWet : Ask() {
    override fun ask() = sheet("The USB port is off", "There is water or dirt in it. Let it dry and clean it before you plug something in; you will be told when it can be used again.", "settings", knob("ok", "OK", true))
    override fun yes(id: String) {}
}

/** An app wants to hear, see or know where it is, and that was switched off for the whole phone. */
class AskSense : Ask() {
    private val m by lazy { getSystemService(SensorPrivacyManager::class.java) }; private var which = listOf<Int>()
    private fun off(s: Int) = Hidden.call(m, "isSensorPrivacyEnabled", s) == true
    override fun ask(): JSONObject? { setShowWhenLocked(true); setResult(RESULT_CANCELED); val p = intent.getStringExtra(Intent.EXTRA_PACKAGE_NAME) ?: return null; val all = intent.getBooleanExtra("android.hardware.SensorPrivacyManager.extra.all_sensors", false); val one = intent.getIntExtra("android.hardware.SensorPrivacyManager.extra.sensor", -1).takeIf { it > 0 }
        which = (if (all || one == null) listOf(SensorPrivacyManager.Sensors.MICROPHONE, SensorPrivacyManager.Sensors.CAMERA) else listOf(one)).filter(::off); if (which.isEmpty()) return null; val (a, f) = app(p)
        val t = if (which.size > 1) "Turn camera and microphone on?" else if (which[0] == SensorPrivacyManager.Sensors.CAMERA) "Turn the camera on?" else "Turn the microphone on?"; return sheet(t, w("{} needs it. It is switched off for every app now.", a), f, knob("no", "Leave it off"), knob("yes", "Turn on", true)) }
    override fun yes(id: String) { for (s in which) Hidden.call(m, "setSensorPrivacy", s, false); setResult(RESULT_OK) }
}

/** A VPN: the app that asks has started this itself, so it says nothing about who it is that it could make up. */
open class AskTunnel(private val kind: Int = 1) : Ask() {
    private val m by lazy { getSystemService("vpn_management") }; private var p = ""; private val me get() = Hidden.static("android.os.UserHandle", "myUserId") as? Int ?: 0
    override fun ask(): JSONObject? { p = callingPackage ?: return null; if (Hidden.call(m, "prepareVpn", p, null, me) == true) { setResult(RESULT_OK); return null }
        if (getSystemService(UserManager::class.java).hasUserRestriction(UserManager.DISALLOW_CONFIG_VPN)) return null; val a = Hidden.call(m, "getAlwaysOnVpnPackageForUser", me) as? String; if (a != null && a != p) return null; val (n, f) = app(p)
        return sheet(w("Allow {} to carry all of this phone's traffic?", n), "What you do on the internet goes through this app, and it can see where it goes. A key in the status bar shows that it is on.", f, *allow()) }
    override fun yes(id: String) { if (Hidden.call(m, "prepareVpn", null, p, me) == true) { Hidden.call(m, "setVpnPackageAuthorization", p, me, kind); setResult(RESULT_OK) } }
}
class AskTunnelOwn : AskTunnel(2)
/** The VPN that is to be on always is not. */
class AskTunnelOff : Ask() {
    private var p: String? = null
    override fun ask(): JSONObject? { p = Hidden.call(getSystemService("vpn_management"), "getAlwaysOnVpnPackageForUser", Hidden.static("android.os.UserHandle", "myUserId") as? Int ?: 0) as? String; val (n, f) = app(p ?: return null)
        return sheet(w("{} is not connected", n), if (intent.getBooleanExtra("lockdown", false)) "Without it nothing goes to the internet, as you have set it." else "Until it is, this phone uses the internet without it.", f, knob("no", "Later"), knob("yes", "Open app", true)) }
    override fun yes(id: String) { packageManager.getLaunchIntentForPackage(p!!)?.let(::startActivity) }
}

/** An app wants to see, record or send what is on the screen. The whole of it: every time it is asked again. */
class AskScreen : Ask() {
    private val m by lazy { Hidden.service("media_projection", "android.media.projection.IMediaProjectionManager") }; private var p = ""; private var uid = -1; private var again = false
    private fun give() { val had = if (again) Hidden.call(m, "getProjection", uid, p) else null; val o = had ?: Hidden.call(m, "createProjection", uid, p, 0, false, 0) ?: return; runCatching { intent.getParcelableExtra<android.os.Parcelable>("android.media.projection.extra.EXTRA_LAUNCH_COOKIE")?.let { Hidden.call(o, "setLaunchCookie", it) } }
        val b = Bundle(); b.putBinder("android.media.projection.extra.EXTRA_MEDIA_PROJECTION", Hidden.call(o, "asBinder") as IBinder); setResult(RESULT_OK, Intent().putExtras(b)); if (again) Hidden.call(m, "setUserReviewGrantedConsentResult", 1, o) }
    override fun ask(): JSONObject? { again = intent.getBooleanExtra("extra_media_projection_user_consent_required", false); setResult(RESULT_CANCELED)
        p = (if (callingPackage == null) intent.getStringExtra("extra_media_projection_package_reusing_consent") else launchedFromPackage) ?: return null; uid = packageManager.getApplicationInfo(p, 0).uid; if (Hidden.call(m, "hasProjectionPermission", uid, p) == true) { give(); return null }
        if (getSystemService(android.app.admin.DevicePolicyManager::class.java).getScreenCaptureDisabled(null)) return null; val (n, f) = app(p)
        return sheet(w("Allow {} to see the screen?", n), "It sees all that is on it until you stop it: notifications, messages, passwords while they are typed. The time in the status bar is red as long as it does.", f, *allow()) }
    override fun yes(id: String) = give()
    override fun no() { setResult(RESULT_CANCELED); if (again) Hidden.call(m, "setUserReviewGrantedConsentResult", 0, null) }
}

/** An app for a watch or the like wants to read the notifications. */
class AskNotices : Ask() {
    private var c: ComponentName? = null
    override fun ask(): JSONObject? { c = intent.getParcelableExtra("component_name", ComponentName::class.java) ?: return null; if (c!!.flattenToString().length > 500) return null
        val there = packageManager.queryIntentServices(Intent("android.service.notification.NotificationListenerService").setPackage(c!!.packageName), 0).any { it.serviceInfo.name == c!!.className && it.serviceInfo.permission == android.Manifest.permission.BIND_NOTIFICATION_LISTENER_SERVICE }; if (!there) return null; val (n, f) = app(c!!.packageName)
        return sheet(w("Allow {} to read notifications?", n), "It sees all of them, with names and what is written in messages, and can answer them or take them away.", f, *allow()) }
    override fun yes(id: String) { Hidden.call(getSystemService(NotificationManager::class.java), "setNotificationListenerAccessGranted", c, true) }
}

/** Bluetooth on, off, or seen by others: an app asks for it. */
class AskBlue : Ask() {
    private val b by lazy { getSystemService(android.bluetooth.BluetoothManager::class.java)?.adapter }; private val seen get() = intent.action == "android.bluetooth.adapter.action.REQUEST_DISCOVERABLE"; private val off get() = intent.action == "android.bluetooth.adapter.action.REQUEST_DISABLE"; private var time = 120
    override fun ask(): JSONObject? { setResult(RESULT_CANCELED); val a = b ?: return null; val p = callingPackage ?: launchedFromPackage ?: return null; if (!seen && a.isEnabled != off) { setResult(RESULT_OK); return null }; time = intent.getIntExtra("android.bluetooth.adapter.extra.DISCOVERABLE_DURATION", 120).coerceIn(1, 3600); val (n, f) = app(p)
        return sheet(w(if (seen) "Allow {} to show this phone to devices nearby?" else if (off) "Allow {} to turn Bluetooth off?" else "Allow {} to turn Bluetooth on?", n), if (seen) w("Other Bluetooth devices see it for {} seconds.", "$time") else "", f, *allow()) }
    override fun yes(id: String) { val a = b ?: return; if (seen) { stays = true; Thread { if (!a.isEnabled) { Hidden.call(a, "enable"); for (i in 0..60) { if (a.isEnabled) break; Thread.sleep(100) } }; Hidden.call(a, "setDiscoverableTimeout", java.time.Duration.ofSeconds(time.toLong())); Hidden.call(a, "setScanMode", 23); runOnUiThread { setResult(time); finish() } }.start() } else { Hidden.call(a, if (off) "disable" else "enable"); setResult(RESULT_OK) } }
}

/** Another app is to be taken away. */
class AskRemove : Ask() {
    private var p = ""
    override fun ask(): JSONObject? { p = intent.data?.schemeSpecificPart ?: return null; val i = runCatching { packageManager.getApplicationInfo(p, 0) }.getOrNull() ?: return null; val (n, f) = app(p); val own = i.flags and android.content.pm.ApplicationInfo.FLAG_SYSTEM != 0
        return if (own) sheet(w("{} belongs to astraOS", n), "It cannot be removed.", f, knob("no", "OK", true)) else sheet(w("Remove {}?", n), "What it has kept on this phone goes with it.", f, knob("no", "Cancel"), knob("yes", "Remove", true)) }
    override fun yes(id: String) { Thread { sh.shop.away(p) }.start() }
}
