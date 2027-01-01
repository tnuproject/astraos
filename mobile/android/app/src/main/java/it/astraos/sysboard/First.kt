package it.astraos.sysboard

import android.app.AlarmManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.fingerprint.FingerprintManager
import android.icu.text.TimeZoneNames
import android.location.LocationManager
import android.net.wifi.WifiConfiguration
import android.net.wifi.WifiManager
import android.os.Build
import android.os.CancellationSignal
import android.os.LocaleList
import android.os.Process
import android.telephony.TelephonyManager
import android.util.Log
import it.astraos.finger.Finger
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Locale
import java.util.TimeZone

/** What the first meeting asks of the phone (setup.rs): the language, the clock, a network, the SIM card, the code and the finger. */
class First(private val sh: Shell) {
    private fun <T> get(c: Class<T>): T? = sh.getSystemService(c)
    private val wifi = get(WifiManager::class.java); private val tel = get(TelephonyManager::class.java)
    private fun safe(what: String, f: () -> Unit) { try { f() } catch (e: Throwable) { Log.w(Shell.TAG, "first, $what: $e") } }
    /** It is over, and does not come again. */
    val done get() = sh.store().getBoolean("met", false)

    fun begin() { place(); sh.registerReceiver(object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { when (i.action) { WifiManager.SCAN_RESULTS_AVAILABLE_ACTION -> nets(); "android.net.wifi.supplicant.STATE_CHANGE" -> if (i.getIntExtra("supplicantError", 0) == 1) refused(); "android.intent.action.SIM_STATE_CHANGED" -> sim() } } }, IntentFilter().apply { addAction(WifiManager.SCAN_RESULTS_AVAILABLE_ACTION); addAction("android.net.wifi.supplicant.STATE_CHANGE"); addAction("android.intent.action.SIM_STATE_CHANGED") }, Context.RECEIVER_EXPORTED); sim(); if (!done) sh.tell("first", "null") }

    /** Where the account and the key of this phone are kept, and what its maker numbered (only sums of that leave the phone). */
    private var whole = false
    fun place() = safe("place") {
        val parts = JSONObject(); val no = runCatching { Build.getSerial() }.getOrNull(); if (!no.isNullOrEmpty() && no != Build.UNKNOWN) parts.put("product", no)
        (Hidden.call(wifi, "getFactoryMacAddresses") as? Array<*>)?.firstOrNull()?.let { parts.put("mac", it.toString()); whole = true }
        val dir = File(sh.createDeviceProtectedStorageContext().filesDir, "me").apply { mkdirs(); setReadable(false, false); setReadable(true); setExecutable(false, false); setExecutable(true) }
        // (another server only where the system itself is a test)
        val base = if (sh.testing) android.provider.Settings.Global.getString(sh.contentResolver, "astra_server").orEmpty() else ""
        sh.tell("place", JSONObject().put("dir", dir.path).put("base", base).put("version", BuildConfig.VERSION_NAME.removeSuffix(".0")).put("model", model()).put("name", name()).put("parts", parts).toString())
    }
    private fun prop(n: String) = (Hidden.static("android.os.SystemProperties", "get", n) as? String).orEmpty()
    private fun model() = "${Build.MANUFACTURER} ${Build.MODEL}".trim()
    fun name() = prop("ro.astraos.name").ifEmpty { Build.MODEL }

    /** The PIN of the SIM card: it is told, asked for from now on or not, or changed. What the card says comes back with how often it may still be wrong. */
    private fun card(v: List<String>) { val r = when (v[0]) { "pin" -> Hidden.call(tel, "supplyIccLockPin", v[1]); "puk" -> Hidden.call(tel, "supplyIccLockPuk", v[1], v[2]); "on" -> Hidden.call(tel, "setIccLockEnabled", true, v[1]); "off" -> Hidden.call(tel, "setIccLockEnabled", false, v[1]); "new" -> Hidden.call(tel, "changeIccLockPin", v[1], v[2]); else -> null }
        val ok = Hidden.call(r, "getResult") == 0; sh.sys.say("sim_said" to if (ok) "ok" else "no", "sim_left" to if (ok) 0 else ((Hidden.call(r, "getAttemptsRemaining") as? Int) ?: 0).coerceAtLeast(0)); if (ok && v[0].startsWith("p")) sh.sys.say("sim" to "ready") else sim(); sh.deep.fresh() }
    /** Whether the card asks for it after a restart. */
    fun carded() = Hidden.call(tel, "isIccLockEnabled") == true
    fun act(with: String) { val what = with.substringBefore(' '); val x = with.substringAfter(' ', ""); safe(what) { when (what) {
        "lang" -> { val c = Locale.getDefault().country; speak(if (x == "es-419") Locale("es", "MX") else Locale(x, c)) }
        "region" -> { speak(Locale(Locale.getDefault().language, x)); zones(x) }
        "zone" -> clock(x)
        "nets" -> { seeks = true; @Suppress("DEPRECATION") if (wifi?.isWifiEnabled == false) wifi.isWifiEnabled = true; nets(); seek() }
        "join" -> { val j = JSONObject(x); join(j.getString("name"), j.getString("word")) }
        "sim" -> Thread { safe("sim") { card(x.split(' ')) } }.start()
        "page" -> Log.d(Shell.TAG, "page $x")
        "code" -> code(x); "finger" -> learn(); "face" -> look(); "old" -> word = x; "nocode" -> code(null); "over" -> { word = null; sh.deep.fresh() } "still" -> { seeks = false; stop?.cancel(); stop = null }
        "place" -> Hidden.call(get(LocationManager::class.java), "setLocationEnabledForUser", x == "1", Process.myUserHandle())
        "done" -> { sh.store().edit().putBoolean("met", true).apply(); seeks = false; word = null; sh.sys.act("unlocked", "") }
        else -> Log.i(Shell.TAG, "first: $what") } } }

    /** The language of all of Android. */
    private fun speak(l: Locale) { if (l == Locale.getDefault()) return; Locale.setDefault(l); Hidden.static("com.android.internal.app.LocalePicker", "updateLocales", LocaleList(l)) }
    /** Of countries with several clocks: the one that most people there go by. */
    private val most = mapOf("US" to "America/New_York", "CA" to "America/Toronto", "BR" to "America/Sao_Paulo", "MX" to "America/Mexico_City", "AR" to "America/Argentina/Buenos_Aires", "CL" to "America/Santiago", "ES" to "Europe/Madrid", "PT" to "Europe/Lisbon", "RU" to "Europe/Moscow", "UA" to "Europe/Kiev", "AU" to "Australia/Sydney", "NZ" to "Pacific/Auckland", "CN" to "Asia/Shanghai", "ID" to "Asia/Jakarta", "KZ" to "Asia/Almaty", "MN" to "Asia/Ulaanbaatar", "DE" to "Europe/Berlin")
    private fun zones(region: String) {
        val v = android.icu.util.TimeZone.getAvailableIDs(android.icu.util.TimeZone.SystemTimeZoneType.CANONICAL_LOCATION, region, null).toList(); if (v.isEmpty()) return; val now = TimeZone.getDefault().id
        val on = v.firstOrNull { it == now } ?: most[region.uppercase()]?.let { m -> v.firstOrNull { it == m || android.icu.util.TimeZone.getCanonicalID(it) == android.icu.util.TimeZone.getCanonicalID(m) } } ?: v[0]; if (on != now) clock(on)
        val names = TimeZoneNames.getInstance(android.icu.util.ULocale.getDefault()); val t = java.util.Date(); val f = android.text.format.DateFormat.getTimeFormat(sh)
        sh.sys.say("zones" to JSONArray(v.map { z -> JSONObject().put("id", z).put("name", names.getExemplarLocationName(z) ?: z.substringAfterLast('/').replace('_', ' ')).put("now", f.apply { timeZone = TimeZone.getTimeZone(z) }.format(t)).put("on", z == on) }.sortedWith(compareBy({ !it.getBoolean("on") }, { it.getString("name") }))))
    }
    private fun clock(id: String) { get(AlarmManager::class.java)!!.setTimeZone(id) }

    // the networks nearby
    /** Which one the phone is trying to join, which one it was asked to, and what went wrong. */
    @Volatile var joins = ""; @Volatile var wanted = ""; @Volatile var wrong = ""
    private fun joined(name: String, bad: String) { joins = name; if (name.isNotEmpty()) wanted = name; wrong = bad; sh.sys.say("joining" to name, "join_wrong" to bad); sh.deep.fresh() }
    @Volatile private var seeks = false; private var wants = ""; private var before = 0
    private fun seek() { if (!seeks) return; @Suppress("DEPRECATION") safe("scan") { wifi?.startScan() }; sh.main.postDelayed({ if (seeks) { nets(); seek() } }, 8000) }
    @Suppress("DEPRECATION") fun around(): List<JSONObject> {
        val w = wifi ?: return listOf(); val here = w.connectionInfo?.takeIf { it.networkId >= 0 && it.supplicantState == android.net.wifi.SupplicantState.COMPLETED }?.ssid?.trim('"'); val known = w.configuredNetworks.orEmpty().map { it.SSID.trim('"') }.toSet()
        val v = w.scanResults.filter { !it.wifiSsid?.toString().isNullOrEmpty() }.map { it.wifiSsid.toString().trim('"') to it }.filter { it.first.isNotEmpty() }.groupBy { it.first }.map { (n, r) -> val b = r.maxBy { it.second.level }.second; Triple(n, b, n == here) }.sortedWith(compareBy({ !it.third }, { it.first !in known }, { -it.second.level })).take(24)
        return v.map { (n, r, on) -> JSONObject().put("name", n).put("bars", when { r.level > -60 -> 3; r.level > -72 -> 2; else -> 1 }).put("locked", listOf("WPA", "WEP", "SAE", "PSK").any { it in r.capabilities }).put("safe", when { "SAE" in r.capabilities && "PSK" in r.capabilities -> "WPA2/WPA3"; "SAE" in r.capabilities -> "WPA3"; "EAP" in r.capabilities -> "WPA Enterprise"; "WPA2" in r.capabilities || "RSN" in r.capabilities -> "WPA2"; "WPA" in r.capabilities -> "WPA"; "WEP" in r.capabilities -> "WEP"; "OWE" in r.capabilities -> "OWE"; else -> "None" }).put("known", n in known).put("on", on) }
    }
    private fun nets() = safe("networks") {
        // (the number of the radio is known only while it is on)
        if (!whole) place()
        val v = around(); sh.sys.say("nets" to JSONArray(v)); val here = v.firstOrNull { it.getBoolean("on") }?.getString("name")
        if (here != null && here == wants) { wants = ""; joined("", "") }
    }
    /** Android keeps the word itself; the sign of the network says how it is asked for. */
    @Suppress("DEPRECATION") private fun join(name: String, word: String) {
        val w = wifi!!; wants = name; joined(name, ""); val r = w.scanResults.firstOrNull { it.wifiSsid?.toString()?.trim('"') == name }; val had = w.configuredNetworks.orEmpty().firstOrNull { it.SSID == "\"$name\"" }
        val c = if (word.isEmpty() && had != null) had else WifiConfiguration().apply { SSID = "\"$name\""; val s = r?.capabilities.orEmpty(); if (word.isEmpty()) setSecurityParams(if ("OWE" in s) WifiConfiguration.SECURITY_TYPE_OWE else WifiConfiguration.SECURITY_TYPE_OPEN) else { setSecurityParams(if ("SAE" in s && "PSK" !in s) WifiConfiguration.SECURITY_TYPE_SAE else WifiConfiguration.SECURITY_TYPE_PSK); preSharedKey = "\"$word\"" } }
        val id = if (c.networkId >= 0) c.networkId else w.addNetwork(c); before = id; val goes = id >= 0 && w.enableNetwork(id, true); Log.i(Shell.TAG, "wifi: joins, ${r?.capabilities ?: "not seen"}, ${if (had != null) "kept" else "new"}, number $id, ${if (goes) "goes" else "refused"}"); if (!goes) { wants = ""; joined("", "Could not connect. Check the password."); return }
        w.reconnect(); sh.main.postDelayed({ if (wants == name) { nets(); if (wants == name) { wants = ""; forget(); joined("", "Could not connect. Check the password.") } } }, 25_000); for (t in 1..12) sh.main.postDelayed({ if (wants == name) nets() }, t * 2000L)
    }
    /** (a network that never let the phone in is not kept, or it would be tried again and again with the wrong word) */
    @Suppress("DEPRECATION") private fun forget() = safe("forget") { if (before >= 0) wifi?.removeNetwork(before); before = -1 }
    private fun refused() { if (wants.isEmpty()) return; wants = ""; forget(); joined("", "Incorrect password.") }

    fun sim() = safe("sim") { val there = sh.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_TELEPHONY); sh.sys.say("sim" to if (!there || tel == null) "" else when (tel.simState) { TelephonyManager.SIM_STATE_PIN_REQUIRED -> "pin"; TelephonyManager.SIM_STATE_PUK_REQUIRED -> "puk"; TelephonyManager.SIM_STATE_PERM_DISABLED, TelephonyManager.SIM_STATE_NETWORK_LOCKED -> "shut"; TelephonyManager.SIM_STATE_READY -> "ready"; else -> "empty" }) }

    // the code of the phone, and the finger that stands for it
    private val locks by lazy { Hidden.cls("com.android.internal.widget.LockPatternUtils")?.getConstructor(Context::class.java)?.newInstance(sh) }
    private fun pin(c: String) = Hidden.static("com.android.internal.widget.LockscreenCredential", "createPin", c)
    /** Kept until the finger is learnt (Android wants to see it once more for that), and no longer than this page. */
    private var word: String? = null
    /** (null: none any more. Android wants to see the one that there was.) */
    @Volatile private var sets: Thread? = null
    /** The page for the finger comes at once after the one for the code: whoever learns waits until Android has written that down, else it knows of no code yet. */
    private fun written() { runCatching { sets?.join(20_000) } }
    private fun code(c: String?) { val old = word; word = c; sets = Thread { safe("code") { val none = Hidden.static("com.android.internal.widget.LockscreenCredential", "createNone"); val ok = Hidden.call(locks, "setLockCredential", if (c == null) none else pin(c), if (old == null) none else pin(old), 0) == true; Log.i(Shell.TAG, "a code is set: $ok"); sh.sys.look(); sh.sys.lock(); sh.deep.fresh() } }.also { it.start() } }
    private var stop: CancellationSignal? = null
    private fun say(s: String, far: Float) = sh.sys.say("enroll" to JSONArray(listOf(s, far.toDouble())))
    private fun learn() { val m = get(FingerprintManager::class.java) ?: return; val c = word ?: return say("wrong", 0f); say("goes", 0f); Thread { safe("finger") { written()
        // first a number of the sensor, then the lock signs it, and with that the sensor knows that the owner is here
        val r = Hidden.call(locks, "verifyCredential", pin(c), 0, 1); val handle = Hidden.call(r, "getGatekeeperPasswordHandle") as? Long ?: return@safe say("wrong", 0f)
        val kind = Hidden.cls("android.hardware.fingerprint.FingerprintManager\$GenerateChallengeCallback")!!
        val back = java.lang.reflect.Proxy.newProxyInstance(kind.classLoader, arrayOf(kind)) { p, f, a -> when (f.name) { "onChallengeGenerated" -> { val n = a.last() as Long; Thread { safe("finger") { enroll(m, handle, n) } }.start(); null }; "hashCode" -> System.identityHashCode(p); "equals" -> p === a?.get(0); "toString" -> "challenge"; else -> null } }
        Hidden.call(m, "generateChallenge", 0, back)
    } }.start() }
    private fun enroll(m: FingerprintManager, handle: Long, number: Long) {
        val r = Hidden.call(locks, "verifyGatekeeperPasswordHandle", handle, number, 0); val hat = Hidden.call(r, "getGatekeeperHAT") as? ByteArray ?: return say("wrong", 0f); var all = 0
        val l = Finger.learns(object : Finger.Say { override fun left(n: Int) { all = maxOf(all, n + 1); if (n == 0) { say("done", 1f); sh.sys.look(); sh.sys.lock() } else say("goes", (all - n).toFloat() / all) }; override fun help(code: Int) {}; override fun wrong(code: Int) { Log.i(Shell.TAG, "the finger was not learnt: $code"); if (stop != null) say("wrong", 0f) } })
        val s = CancellationSignal(); stop = s; val e = m.javaClass.declaredMethods.firstOrNull { it.name == "enroll" && it.parameterTypes.firstOrNull() == ByteArray::class.java } ?: return say("wrong", 0f)
        // (its arguments grew over the versions: what is new at the end may be absent)
        val a = arrayOfNulls<Any?>(e.parameterCount); a[0] = hat; a[1] = s; for (i in 2 until a.size) a[i] = when { e.parameterTypes[i] == Int::class.javaPrimitiveType -> if (i == 2) 0 else 2; e.parameterTypes[i].isInstance(l) -> l; else -> runCatching { val b = Hidden.cls(e.parameterTypes[i].name + "\$Builder")!!.getConstructor().newInstance(); Hidden.call(b, "build") }.getOrNull() }
        e.isAccessible = true; e.invoke(m, *a)
    }
    /** The face goes the same way; what its owner has to do comes back as one word. */
    private fun look() { val m = sh.getSystemService("face") ?: return say("wrong", 0f); val c = word ?: return say("wrong", 0f); hint(""); say("goes", 0f); Thread { safe("face") { written()
        val r = Hidden.call(locks, "verifyCredential", pin(c), 0, 1); val handle = Hidden.call(r, "getGatekeeperPasswordHandle") as? Long ?: return@safe say("wrong", 0f)
        val kind = Hidden.cls("android.hardware.face.FaceManager\$GenerateChallengeCallback") ?: return@safe say("wrong", 0f)
        val back = java.lang.reflect.Proxy.newProxyInstance(kind.classLoader, arrayOf(kind)) { p, f, a -> when (f.name) { "onGenerateChallengeResult" -> { val n = a.last() as Long; val sensor = a[0] as Int; Thread { safe("face") { show(m, handle, sensor, n) } }.start(); null }; "hashCode" -> System.identityHashCode(p); "equals" -> p === a?.get(0); "toString" -> "challenge"; else -> null } }
        Hidden.call(m, "generateChallenge", 0, back)
    } }.start() }
    private var hinted = ""
    private fun hint(s: String) { if (s != hinted) { hinted = s; sh.sys.say("enroll_say" to s) } }
    private fun show(m: Any, handle: Long, sensor: Int, number: Long) {
        val r = Hidden.call(locks, "verifyGatekeeperPasswordHandle", handle, number, 0); val hat = Hidden.call(r, "getGatekeeperHAT") as? ByteArray ?: return say("wrong", 0f); var all = 0; var last = -1; val s = CancellationSignal(); stop = s
        // (Samsung's counts from 100 down and waits at about a third and at two thirds until the head turns; it does not say so to everybody)
        val turn = Runnable { if (stop === s) hint("turn") }
        val l = Finger.looks(object : Finger.Say {
            override fun left(n: Int) { all = maxOf(all, n + 1); Log.i(Shell.TAG, "the face: $n left"); sh.main.removeCallbacks(turn)
                if (n == 0) { stop = null; hint(""); say("done", 1f); for (k in listOf("face_unlock_keyguard_enabled", "face_unlock_dismisses_keyguard", "face_unlock_app_enabled")) safe(k) { android.provider.Settings.Secure.putInt(sh.contentResolver, k, 1) }; Hidden.call(m, "revokeChallenge", sensor, 0, number); sh.sys.look(); sh.sys.lock() }
                else { if (n != last) hint(""); last = n; say("goes", (all - n).toFloat() / all); sh.main.postDelayed(turn, 1500) } }
            override fun help(code: Int) { val x = when (code) { 2 -> "bright"; 3 -> "dark"; 4 -> "near"; 5 -> "far"; 6, 7, 8, 9, 11, 19 -> "nobody"; 14, 15, 16, 17, 18, 2050, 2051 -> "turn"; else -> return }; if (stop === s) hint(x) }
            override fun wrong(code: Int) { Log.i(Shell.TAG, "the face was not learnt: $code"); sh.main.removeCallbacks(turn); if (stop === s) { stop = null; say("wrong", 0f) } } })
        sh.main.postDelayed(turn, 4000); if (Hidden.cls(m.javaClass.name)?.declaredMethods?.none { it.name == "enroll" && it.parameterCount == 5 } == true) return say("wrong", 0f)
        Hidden.call(m, "enroll", 0, hat, s, l, IntArray(0))
    }
}
