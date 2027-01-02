package it.astraos.sysboard

import it.astraos.feel.Feel
import android.app.KeyguardManager
import android.app.NotificationManager
import android.app.UiModeManager
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothManager
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.MediaSessionManager
import android.media.session.PlaybackState
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import android.nfc.NfcAdapter
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import android.os.SystemClock
import android.os.UserManager
import android.provider.Settings
import android.telephony.ServiceState
import android.telephony.SignalStrength
import android.telephony.TelephonyCallback
import android.telephony.TelephonyDisplayInfo
import android.telephony.TelephonyManager
import android.text.format.DateFormat
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.util.Calendar
import java.util.Locale

private const val OTHER = "com.fahadali.oneos.guest"
/** What stands in the status bar and in the control centre: it is told to the engine when it changes, and changed when the engine asks. */
class Sys(private val sh: Shell) {
    private fun <T> get(c: Class<T>): T? = sh.getSystemService(c)
    private val audio = get(AudioManager::class.java); private val wifi = get(WifiManager::class.java); private val tel = get(TelephonyManager::class.java); private val cams = get(CameraManager::class.java)
    private val bt: BluetoothAdapter? = get(BluetoothManager::class.java)?.adapter; private val nfc: NfcAdapter? = runCatching { NfcAdapter.getDefaultAdapter(sh) }.getOrNull(); private val power = get(PowerManager::class.java)!!
    private var torch: String? = null; private var media: MediaController? = null
    private val said = HashMap<String, Any?>()
    /** Only what is different goes over. */
    fun say(vararg v: Pair<String, Any?>) { val o = JSONObject(); synchronized(said) { for ((k, x) in v) { val s = x?.toString(); if (k !in said || said[k] != s) { said[k] = s; o.put(k, x ?: JSONObject.NULL) } } }; if (o.length() > 0) sh.tell("sys", o.toString()) }
    fun told(k: String): String = synchronized(said) { said[k]?.toString().orEmpty() }
    /** Back to the maker's system: what started this one on the phone (mobile/oneos) hears it from its own part in here. */
    fun leave() = safe("back") { sh.startActivity(Intent().setClassName(OTHER, "$OTHER.ReturnSplashActivity").putExtra("asked_at", System.currentTimeMillis()).putExtra("$OTHER.REASON", "app").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    private fun safe(what: String, f: () -> Unit) { try { f() } catch (e: Throwable) { Log.w(Shell.TAG, "$what: $e") } }

    /** Dark now, whoever has decided it: the person, or the hour. */
    fun dark() = when (get(UiModeManager::class.java)?.nightMode) { UiModeManager.MODE_NIGHT_NO -> false; UiModeManager.MODE_NIGHT_CUSTOM, UiModeManager.MODE_NIGHT_AUTO -> sh.resources.configuration.uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK == android.content.res.Configuration.UI_MODE_NIGHT_YES; else -> true }
    fun begin() = sh.main.post {
        safe("night") { sh.night.begin() }
        sh.tell("ambient", "${Doze.wanted(sh)}"); dress()
        val f = IntentFilter(); listOf(Intent.ACTION_TIME_TICK, Intent.ACTION_TIME_CHANGED, Intent.ACTION_TIMEZONE_CHANGED, Intent.ACTION_BATTERY_CHANGED, Intent.ACTION_SCREEN_OFF, Intent.ACTION_SCREEN_ON, Intent.ACTION_USER_PRESENT, Intent.ACTION_USER_UNLOCKED, Intent.ACTION_LOCALE_CHANGED, Intent.ACTION_CONFIGURATION_CHANGED, BluetoothAdapter.ACTION_STATE_CHANGED, "android.bluetooth.adapter.action.CONNECTION_STATE_CHANGED", WifiManager.WIFI_STATE_CHANGED_ACTION, WifiManager.RSSI_CHANGED_ACTION, "android.media.VOLUME_CHANGED_ACTION", PowerManager.ACTION_POWER_SAVE_MODE_CHANGED, NfcAdapter.ACTION_ADAPTER_STATE_CHANGED, Intent.ACTION_AIRPLANE_MODE_CHANGED, NotificationManager.ACTION_INTERRUPTION_FILTER_CHANGED).forEach(f::addAction)
        sh.registerReceiver(object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) = heard(i) }, f, Context.RECEIVER_EXPORTED)?.let(::heard)
        // (Android's own first start is not there: without this it thinks that the phone was never set up, and closes its settings)
        safe("set up") { if (Settings.Global.getInt(sh.contentResolver, Settings.Global.DEVICE_PROVISIONED, 0) == 0) { Settings.Global.putInt(sh.contentResolver, Settings.Global.DEVICE_PROVISIONED, 1); Settings.Secure.putInt(sh.contentResolver, "user_setup_complete", 1) } }
        // Android's own bar has nothing in it and cannot be pulled down: SysBoard's is there. (no expand, icons, alerts, ticker, system info, clock)
        safe("bars") { Hidden.call(sh.getSystemService("statusbar"), "disable", 0x10000 or 0x20000 or 0x40000 or 0x80000 or 0x100000 or 0x800000) }
        safe("internet") { get(ConnectivityManager::class.java)!!.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() { override fun onCapabilitiesChanged(n: Network, c: NetworkCapabilities) { val on = c.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET); say("online" to on); if (on) sh.own.look() }; override fun onLost(n: Network) = say("online" to false) }) }
        safe("beside") { sh.packageManager.getPackageInfo(OTHER, 0); say("other" to if (Build.MANUFACTURER.equals("samsung", true)) "One UI" else Build.MANUFACTURER) }
        // (ours comes with the button at once: Android's has to be there as soon)
        safe("at once") { Settings.Secure.putInt(sh.contentResolver, "lock_screen_lock_after_timeout", 0) }
        time(); look(); lock(); sh.apps.over(); say("finger_there" to sh.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_FINGERPRINT))
        safe("network") { get(ConnectivityManager::class.java)!!.registerNetworkCallback(NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build(), object : ConnectivityManager.NetworkCallback(FLAG_INCLUDE_LOCATION_INFO) {
            override fun onCapabilitiesChanged(n: Network, c: NetworkCapabilities) { val i = c.transportInfo as? WifiInfo ?: return; if (c.hasCapability(NetworkCapabilities.NET_CAPABILITY_CAPTIVE_PORTAL) && paged != n) { paged = n; if (get(KeyguardManager::class.java)?.isKeyguardLocked == false) Hidden.call(get(ConnectivityManager::class.java), "startCaptivePortalApp", n) }; say("net" to i.ssid.trim('"').takeIf { it != WifiManager.UNKNOWN_SSID }.orEmpty().ifEmpty { "Wi-Fi" }, "bars" to bars(if (c.signalStrength in -120..-1) c.signalStrength else i.rssi)) }
            override fun onLost(n: Network) = say("net" to "", "bars" to 0) }) }
        safe("torch") { torch = cams!!.cameraIdList.firstOrNull { cams.getCameraCharacteristics(it).get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true }; say("torch_there" to (torch != null)); cams.registerTorchCallback(object : CameraManager.TorchCallback() { override fun onTorchModeChanged(id: String, on: Boolean) { if (id == torch) say("torch" to on) } }, sh.main) }
        safe("telephone") { class T : TelephonyCallback(), TelephonyCallback.SignalStrengthsListener, TelephonyCallback.ServiceStateListener, TelephonyCallback.DisplayInfoListener { override fun onSignalStrengthsChanged(s: SignalStrength) = say("cell_bars" to s.level); override fun onServiceStateChanged(s: ServiceState) = cell(); override fun onDisplayInfoChanged(i: TelephonyDisplayInfo) = say("cell_kind" to kind(i)) }; tel?.registerTelephonyCallback(sh.mainExecutor, T()); cell() }
        safe("settings") { val o = object : android.database.ContentObserver(sh.main) { override fun onChange(self: Boolean) = look() }; for (u in listOf(Settings.System.getUriFor(Settings.System.SCREEN_BRIGHTNESS), Settings.System.getUriFor(Settings.System.ACCELEROMETER_ROTATION), Settings.Secure.getUriFor("night_display_activated"), Settings.Secure.getUriFor("astra_petal"))) sh.contentResolver.registerContentObserver(u, false, o) }
    }
    /** The network whose page was shown already (Portal.kt). */
    private var paged: Network? = null
    /** (-127: Android does not know yet. It is connected, so no weak sign is shown.) */
    private fun bars(rssi: Int) = when { rssi > -60 || rssi <= -126 -> 3; rssi > -72 -> 2; else -> 1 }
    private fun kind(i: TelephonyDisplayInfo) = when { i.overrideNetworkType in listOf(TelephonyDisplayInfo.OVERRIDE_NETWORK_TYPE_NR_NSA, TelephonyDisplayInfo.OVERRIDE_NETWORK_TYPE_NR_ADVANCED) || i.networkType == TelephonyManager.NETWORK_TYPE_NR -> "5G"; i.networkType == TelephonyManager.NETWORK_TYPE_LTE -> "4G"; i.networkType in listOf(TelephonyManager.NETWORK_TYPE_HSPA, TelephonyManager.NETWORK_TYPE_HSPAP, TelephonyManager.NETWORK_TYPE_UMTS) -> "3G"; i.networkType == TelephonyManager.NETWORK_TYPE_UNKNOWN -> ""; else -> "E" }
    /** Minutes until it is full, or until it is empty; 0 if nobody knows yet. */
    private fun left(plugged: Boolean): Int = if (plugged) ((get(BatteryManager::class.java)?.computeChargeTimeRemaining() ?: -1L) / 60000).toInt().coerceAtLeast(0) else (power.batteryDischargePrediction?.toMinutes()?.toInt() ?: 0)
    private val slow = android.os.HandlerThread("slow", android.os.Process.THREAD_PRIORITY_BACKGROUND).apply { start() }.let { android.os.Handler(it.looper) }; private var sized = 0L
    /** For the widgets: how full the memory and the storage are, what comes next in the calendar. */
    private fun rest() = slow.post { safe("rest") {
        val m = android.app.ActivityManager.MemoryInfo(); get(android.app.ActivityManager::class.java)!!.getMemoryInfo(m); say("memory" to 1f - m.availMem.toFloat() / m.totalMem)
        if (get(UserManager::class.java)?.isUserUnlocked == true) { next(); if (sh.steps.there) sh.steps.show(); if (SystemClock.elapsedRealtime() - sized > 600_000 || sized == 0L) { sized = SystemClock.elapsedRealtime(); size() } }
    } }
    private fun size() = safe("storage") { val st = get(android.app.usage.StorageStatsManager::class.java)!!; val u = android.os.storage.StorageManager.UUID_DEFAULT; val all = st.getTotalBytes(u); val free = st.getFreeBytes(u); val x = st.queryExternalStatsForUser(u, android.os.Process.myUserHandle()); val a = st.queryStatsForUser(u, android.os.Process.myUserHandle()); val media = x.imageBytes + x.videoBytes + x.audioBytes; val apps = a.appBytes + a.dataBytes; val g = { b: Long -> b / 1e9 }; say("store" to JSONArray(listOf(g(all), g(apps), g(media), g((all - free - apps - media).coerceAtLeast(0))))) }
    private fun next() = safe("calendar") { val now = System.currentTimeMillis(); val day = Calendar.getInstance().apply { set(Calendar.HOUR_OF_DAY, 23); set(Calendar.MINUTE, 59) }.timeInMillis; val u = android.provider.CalendarContract.Instances.CONTENT_URI.buildUpon().let { android.content.ContentUris.appendId(it, now); android.content.ContentUris.appendId(it, day); it.build() }
        val e = sh.contentResolver.query(u, arrayOf("title", "begin", "allDay"), null, null, "begin")?.use { if (it.moveToFirst()) Triple(it.getString(0).orEmpty(), it.getLong(1), it.getInt(2) == 1) else null }; say("next" to e?.let { JSONArray(listOf(it.first, if (it.third) "" else DateFormat.getTimeFormat(sh).format(it.second))) }) }
    private var weathered = 0L
    private fun city() = runCatching { JSONObject(sh.store().getString("sky", "").orEmpty()) }.getOrNull()?.takeIf { it.has("lat") && it.has("lon") }
    /** The weather app tells which city is its first ({name, lat, lon}, nothing for the place where the phone is). */
    fun sky(c: JSONObject?) { val s = c?.toString().orEmpty(); if (s == sh.store().getString("sky", "") && weathered != 0L) return; sh.store().edit().putString("sky", s).apply(); slow.post { weathered = 0L }; sky() }
    /** The weather where the phone is, rounded to about five kilometres; from the same source as on the computer. */
    private fun sky() = slow.post { if (SystemClock.elapsedRealtime() - weathered < 1_800_000 && weathered != 0L) return@post; safe("weather") {
        // (the city that is first in the app, when somebody chose it there; otherwise where the phone is. Neither: the widget says that one is missing)
        val own = city(); val l = if (own != null) android.location.Location("city").apply { latitude = own.getDouble("lat"); longitude = own.getDouble("lon") } else get(android.location.LocationManager::class.java)!!.let { m -> m.getProviders(true).mapNotNull { m.getLastKnownLocation(it) }.maxByOrNull { it.time } }
        if (l == null) { say("sky" to JSONObject().put("none", true)); return@safe }; val r = { v: Double -> Math.round(v * 20) / 20.0 }
        val c = java.net.URL("https://api.open-meteo.com/v1/forecast?latitude=${r(l.latitude)}&longitude=${r(l.longitude)}&current=temperature_2m,weather_code,is_day&hourly=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=2").openConnection() as java.net.HttpURLConnection; c.connectTimeout = 10000; c.readTimeout = 10000; val v = JSONObject(c.inputStream.bufferedReader().readText()); val n = v.getJSONObject("current"); val h = v.getJSONObject("hourly"); val d = v.getJSONObject("daily"); val at = n.getString("time").substring(11, 13).toInt(); val hours = JSONArray(); for (i in 1..6) { val k = at + i; hours.put(JSONArray(listOf(k % 24, Math.round(h.getJSONArray("temperature_2m").getDouble(k)), h.getJSONArray("weather_code").getInt(k), h.getJSONArray("is_day").getInt(k) == 1))) }
        val city = own?.optString("name")?.ifEmpty { null } ?: runCatching { @Suppress("DEPRECATION") android.location.Geocoder(sh).getFromLocation(l.latitude, l.longitude, 1)?.firstOrNull()?.locality }.getOrNull().orEmpty(); weathered = SystemClock.elapsedRealtime()
        say("sky" to JSONObject().put("known", true).put("city", city).put("temp", Math.round(n.getDouble("temperature_2m"))).put("code", n.getInt("weather_code")).put("day", n.getInt("is_day") == 1).put("hi", Math.round(d.getJSONArray("temperature_2m_max").getDouble(0))).put("lo", Math.round(d.getJSONArray("temperature_2m_min").getDouble(0))).put("hours", hours)) } }
    private fun cell() = safe("sim") { val there = tel != null && tel.simState == TelephonyManager.SIM_STATE_READY; say("cell_there" to there, "carrier" to if (there) tel!!.networkOperatorName.orEmpty() else "", "cell" to (there && tel!!.isDataEnabled)) }
    fun time() { val c = Calendar.getInstance(); val l = Locale.getDefault(); val h = if (DateFormat.is24HourFormat(sh)) c[Calendar.HOUR_OF_DAY] else c[Calendar.HOUR].let { if (it == 0) 12 else it }; val f = c.clone() as Calendar; f[Calendar.DAY_OF_MONTH] = 1; say("time" to JSONArray(listOf(h, c[Calendar.MINUTE])), "date" to DateFormat.format(DateFormat.getBestDateTimePattern(l, "EEEEdMMMM"), c).toString(), "day" to c[Calendar.DAY_OF_MONTH], "weekday" to c.getDisplayName(Calendar.DAY_OF_WEEK, Calendar.LONG, l).orEmpty(), "month" to JSONArray(listOf(f[Calendar.DAY_OF_WEEK] - 1, c.getActualMaximum(Calendar.DAY_OF_MONTH))), "title" to "${c.getDisplayName(Calendar.MONTH, Calendar.LONG_STANDALONE, l).orEmpty().replaceFirstChar { it.titlecase(l) }} ${c[Calendar.YEAR]}"); rest(); sky() }
    private val feel by lazy { Feel(sh) }
    /** How the lock looks: SysBoard keeps it as one text (face.rs). What was chosen while there were only letters and colours is taken over. */
    fun dress() { val p = sh.store(); val f = p.getString("clock", "Poppins"); say("look" to (p.getString("look", null)?.let { JSONObject(it) } ?: JSONObject().put("font", f).put("heavy", p.getInt("clock $f", 600)).put("ink", p.getInt("clock ink", 0)))) }
    private var fed = false
    private fun heard(i: Intent) { when (i.action) {
        Intent.ACTION_BATTERY_CHANGED -> { low(i.getIntExtra(BatteryManager.EXTRA_LEVEL, 50) * 100 / i.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1), i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0); say("battery" to i.getIntExtra(BatteryManager.EXTRA_LEVEL, 50) / i.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1).toFloat(), "charging" to (i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0), "heat" to i.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 250) / 10f,
            // (the strength of the charger comes in millionths of ampere and volt)
            "watts" to i.getIntExtra("max_charging_current", 0) / 1e6f * i.getIntExtra("max_charging_voltage", 0) / 1e6f, "left" to left(i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0)); val p = i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0; if (p && !fed) sh.main.postDelayed({ sh.stand.look() }, 2500); fed = p }
        Intent.ACTION_SCREEN_OFF -> shuts(); Intent.ACTION_SCREEN_ON -> { sh.tell("sleep", "false"); time(); lock(); sh.apps.over(); sh.main.post { sh.stand.look() } }
        // (the finger, or the face: Android opened its lock by itself)
        Intent.ACTION_USER_PRESENT -> { Log.i(Shell.TAG, "Android says: open"); sh.tell("unlock", "null") }
        Intent.ACTION_TIME_TICK, Intent.ACTION_TIME_CHANGED, Intent.ACTION_TIMEZONE_CHANGED -> time()
        Intent.ACTION_USER_UNLOCKED -> { sh.board.post { sh.apps.begin() }; sh.learned() }
        Intent.ACTION_LOCALE_CHANGED -> { time(); sh.say("lang", sh.language()) }
        else -> look() } }
    /** Said once at a fifth and once at a tenth; gone when the cable comes. */
    private var warned = 100
    private fun low(l: Int, plugged: Boolean) = safe("low") { val m = get(NotificationManager::class.java)!!; if (plugged || l > 22) { if (warned < 100) m.cancel(3); warned = 100; return@safe }; val at = if (l <= 10) 10 else if (l <= 20) 20 else return@safe; if (at >= warned) return@safe; warned = at
        m.createNotificationChannel(android.app.NotificationChannel("battery", Rom.word("Battery"), NotificationManager.IMPORTANCE_DEFAULT)); m.notify(3, android.app.Notification.Builder(sh, "battery").setSmallIcon(android.R.drawable.ic_lock_idle_low_battery).setContentTitle(Rom.word("Low battery")).setContentText(Rom.word("{} % left").replace("{}", "$l")).setContentIntent(android.app.PendingIntent.getActivity(sh, 3, Intent(sh, Door::class.java).setAction(Intent.ACTION_POWER_USAGE_SUMMARY).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), android.app.PendingIntent.FLAG_IMMUTABLE)).setAutoCancel(true).build()) }
    fun look() = safe("look") {
        val s = sh.contentResolver; val max = audio!!.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
        say("wifi" to (wifi?.isWifiEnabled == true), "bt" to (bt?.isEnabled == true), "volume" to audio.getStreamVolume(AudioManager.STREAM_MUSIC) / max.toFloat(), "saver" to power.isPowerSaveMode, "percent" to (Settings.Secure.getInt(s, "astra_percent", 1) == 1), "nfc_there" to (nfc != null), "nfc" to (nfc?.isEnabled == true),
            "plane" to (Settings.Global.getInt(s, Settings.Global.AIRPLANE_MODE_ON, 0) == 1), "turn" to (Settings.System.getInt(s, Settings.System.ACCELEROMETER_ROTATION, 0) == 1), "light" to light(), "night" to (Settings.Secure.getInt(s, "night_display_activated", 0) == 1), "petal" to (Settings.Secure.getInt(s, "astra_petal", 1) == 1),
            "dark" to dark(), "focus" to ((get(NotificationManager::class.java)?.currentInterruptionFilter ?: 1) > NotificationManager.INTERRUPTION_FILTER_ALL)); cell(); sh.walls.turn()
    }
    private val display = get(android.hardware.display.DisplayManager::class.java)
    fun light(): Float = (Hidden.call(display, "getBrightness", 0) as? Float)?.takeIf { it in 0f..1f }?.let { Math.pow(it.toDouble(), 1 / 2.2).toFloat() } ?: (Settings.System.getInt(sh.contentResolver, Settings.System.SCREEN_BRIGHTNESS, 128) / 255f)

    fun set(k: String, v: Double) { val on = v > 0.5; val r = sh.contentResolver; synchronized(said) { said.remove(k) }; safe(k) { when (k) {
        "volume" -> audio!!.setStreamVolume(AudioManager.STREAM_MUSIC, Math.round(v * audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)).toInt(), 0)
        "light" -> Hidden.call(display, "setBrightness", 0, Math.pow(v.coerceIn(0.02, 1.0), 2.2).toFloat())
        "wifi" -> @Suppress("DEPRECATION") wifi!!.isWifiEnabled = on
        "bt" -> if (on) Hidden.call(bt, "enable") else Hidden.call(bt, "disable")
        "cell" -> tel!!.setDataEnabledForReason(TelephonyManager.DATA_ENABLED_REASON_USER, on)
        "plane" -> Hidden.call(get(ConnectivityManager::class.java), "setAirplaneMode", on)
        "torch" -> torch?.let { cams!!.setTorchMode(it, on) }
        "saver" -> Hidden.call(power, "setPowerSaveModeEnabled", on)
        "nfc" -> Hidden.call(nfc, if (on) "enable" else "disable")
        "turn" -> Settings.System.putInt(r, Settings.System.ACCELEROMETER_ROTATION, if (on) 1 else 0)
        "night" -> Hidden.call(sh.getSystemService("color_display"), "setNightDisplayActivated", on)
        "dark" -> Hidden.call(get(UiModeManager::class.java), "setNightModeActivated", on).also { sh.walls.turn() }
        "focus" -> get(NotificationManager::class.java)!!.setInterruptionFilter(if (on) NotificationManager.INTERRUPTION_FILTER_PRIORITY else NotificationManager.INTERRUPTION_FILTER_ALL)
        "petal" -> Settings.Secure.putInt(r, "astra_petal", if (on) 1 else 0)
    } } }

    fun act(what: String, with: String) { when (what) {
        "media" -> media?.transportControls?.let { when (with) { "next" -> it.skipToNext(); "prev" -> it.skipToPrevious(); else -> if (media?.playbackState?.state == PlaybackState.STATE_PLAYING) it.pause() else it.play() } }
        "off" -> Hidden.call(power, "shutdown", false, "userrequested", false); "restart" -> { sh.watch.again = true; power.reboot(null) }
        "sleep" -> if (power.isInteractive) Hidden.call(power, "goToSleep", SystemClock.uptimeMillis())
        "tick" -> feel.now(with)
        "stream" -> { val (n, v) = with.split(" "); audio!!.setStreamVolume(n.toInt(), Math.round(v.toFloat() * audio.getStreamMaxVolume(n.toInt())), 0) }
        "sound" -> Sounds.play(sh, with)
        "back" -> back(); "code" -> code(with); "sos" -> help(with); "unlocked" -> { free = true; watch(); open() } "find" -> find(with); "drop" -> Notices.now?.drop(with.toInt()); "clear" -> Notices.now?.cancelAllNotifications()
        "rom" -> sh.update.go(with); "wake" -> {} "mind" -> sh.mind.act(with); "timer" -> sh.mind.timer(with); "alarm" -> sh.mind.alarm(with); "call" -> sh.mind.call(with); "way" -> sh.mind.way(with); else -> Log.i(Shell.TAG, "not done yet: $what")
    } }
    private fun back() { val t = SystemClock.uptimeMillis(); val m = Hidden.static("android.hardware.input.InputManagerGlobal", "getInstance"); for (a in 0..1) Hidden.call(m, "injectInputEvent", android.view.KeyEvent(t, t, a, android.view.KeyEvent.KEYCODE_BACK, 0, 0, android.view.KeyCharacterMap.VIRTUAL_KEYBOARD, 0, android.view.KeyEvent.FLAG_FROM_SYSTEM or android.view.KeyEvent.FLAG_VIRTUAL_HARD_KEY, android.view.InputDevice.SOURCE_KEYBOARD), 0) }

    /** Help is called without the code: only a number that is one for it here, whatever was typed. */
    private fun helps() = safe("help") { Aid(sh).tell(); val l = if (tel?.phoneType == TelephonyManager.PHONE_TYPE_NONE) emptyList() else runCatching { tel!!.emergencyNumberList.values.flatten().map { it.number }.distinct().sortedWith(compareBy({ it.length }, { it != "112" })).take(3) }.getOrDefault(emptyList()).ifEmpty { listOf("112") }; say("phone_there" to l.isNotEmpty(), "sos" to JSONArray(l)) }
    private fun help(n: String) { val t = tel; if (t != null && runCatching { t.isEmergencyNumber(n) }.getOrDefault(false)) { get(android.telecom.TelecomManager::class.java)!!.placeCall(android.net.Uri.fromParts("tel", n, null), null); sh.apps.over() } else sh.tell("unhelped", "null") }

    // the lock: the code is Android's own, and Android looks at it
    private val locks by lazy { Hidden.cls("com.android.internal.widget.LockPatternUtils")?.getConstructor(Context::class.java)?.newInstance(sh) }
    /** A sensor for faces is there, and Android has taken it up. */
    fun faced() = sh.packageManager.hasSystemFeature("android.hardware.biometrics.face") && (Hidden.call(sh.getSystemService("face"), "getSensorPropertiesInternal") as? List<*>)?.isNotEmpty() == true
    /** Where the sensor for fingers lies beneath the screen, in parts of it: middle and how far around (none: it is elsewhere). */
    private fun spot(): List<Double> { val none = listOf(0.0, 0.0, 0.0); val p = (Hidden.call(get(android.hardware.fingerprint.FingerprintManager::class.java), "getSensorPropertiesInternal") as? List<*>)?.firstOrNull() ?: return none; if (Hidden.call(p, "isAnyUdfpsType") != true) return none
        val l = Hidden.call(p, "getLocation") ?: return none; val f = { n: String -> (l.javaClass.getField(n).get(l) as Int).toDouble() }; val m = get(android.hardware.display.DisplayManager::class.java)!!.getDisplay(0).mode; val w = minOf(m.physicalWidth, m.physicalHeight); val h = maxOf(m.physicalWidth, m.physicalHeight); val r = f("sensorRadius"); if (r <= 0 || f("sensorLocationY") > h) return none
        return listOf(f("sensorLocationX") / w, f("sensorLocationY") / h, r / w) }
    private var known = ""
    /** Which fingers and faces there are: asked for whenever the lock is, for they may have come or gone. */
    private fun bodies() = safe("fingers and faces") { val touch = sh.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_FINGERPRINT); val face = faced(); val f = if (touch) runCatching { spot() }.getOrDefault(listOf(0.0, 0.0, 0.0)) else listOf(0.0, 0.0, 0.0)
        val on = touch && Hidden.call(get(android.hardware.fingerprint.FingerprintManager::class.java), "hasEnrolledFingerprints") == true; val seen = face && Hidden.call(sh.getSystemService("face"), "hasEnrolledTemplates", 0) == true
        // (after a start Android wants the code first: until then the lock asks for neither)
        val may = Hidden.call(locks, "isBiometricAllowedForUser", 0) != false
        val now = "sensors: finger $touch at $f learnt $on, face $face learnt $seen, they count $may"; if (now != known) { known = now; Log.i(Shell.TAG, now) }; say("finger" to (on && may), "face" to (seen && may), "face_there" to face, "finger_spot" to org.json.JSONArray(f)) }
    fun lock() { helps(); bodies(); val k = get(KeyguardManager::class.java)!!; say("code" to k.isDeviceSecure, "digits" to ((Hidden.call(locks, "getPinLength", 0) as? Int)?.takeIf { it in 4..16 } ?: 6)) }
    /** Is this the code of the phone? Not on the main thread. A wrong one counts, as everywhere. */
    fun right(c: String): Boolean { val pin = Hidden.static("com.android.internal.widget.LockscreenCredential", "createPin", c); val r = Hidden.call(locks, "checkCredential", pin, 0, null); val ok = r as? Boolean ?: (r != null && Hidden.call(r, "isMatched") == true); if (!ok) Hidden.call(locks, "reportFailedPasswordAttempt", 0); return ok }
    private fun code(c: String) { Thread {
        // (yes or no in older ones; since Android 17 QPR2 an answer that also knows how long the next one has to wait)
        val pin = Hidden.static("com.android.internal.widget.LockscreenCredential", "createPin", c); val r = Hidden.call(locks, "checkCredential", pin, 0, null); val ok = r as? Boolean ?: (r != null && Hidden.call(r, "isMatched") == true); val wait = if (ok || r == null || r is Boolean || Hidden.call(r, "hasTimeout") != true) 0L else (Hidden.call(r, "getTimeout") as? java.time.Duration)?.seconds ?: 0L
        // (after a start, or days without the code, Android trusts nothing but the code, and waits for the lock to say that it was there)
        if (ok) { Hidden.call(locks, "userPresent", 0); trusted(); bodies() } else Hidden.call(locks, "reportFailedPasswordAttempt", 0); sh.tell("answer", ok.toString())
        for (s in wait downTo 1L) { say("hold" to s); Thread.sleep(1000) }; if (wait > 0) say("hold" to 0)
    }.start() }
    /** The code was right: Android has to know that the phone is open, else it stops every app at once. The trust comes first, since it
     *  counts only if it is there when the right code is told; then it is waited for, for the keyguard goes away only after it. After a start
     *  the part that says it (Trust) comes only now: it is asked for some more times. */
    private fun trusted() { val k = get(KeyguardManager::class.java)!!; for (n in 0..4) { Trust.now?.let { t -> sh.main.post { t.yes() } }; Thread.sleep(40L + 80 * n); Hidden.call(locks, "reportSuccessfulPasswordAttempt", 0); for (i in 0..15) { if (!k.isDeviceLocked) return; Thread.sleep(20) } }; Log.w(Shell.TAG, "the code is right, and Android keeps the phone locked (trust ${Trust.now != null}, wants ${Hidden.call(locks, "getStrongAuthForUser", 0)})") }
    private fun guard(what: String, vararg with: Any?) = Hidden.call(Hidden.static("android.view.WindowManagerGlobal", "getWindowManagerService"), what, *with)
    private fun open() { guard("dismissKeyguard", null, null) }
    /** The screen is dark: our lock lies over everything, and that of Android has to be there as well, without the trust that the code gave it.
     *  Else the phone is open below ours, and Android looks for no finger and no face when somebody comes back. */
    private fun shuts() { free = false; sh.vault.shut(); val k = get(KeyguardManager::class.java)!!; val code = k.isDeviceSecure
        // (somebody's finger was faster than this news: the phone is lit and open again)
        if (code && power.isInteractive && !k.isKeyguardLocked) return
        Trust.now?.no(); sh.tell("sleep", "true"); if (code && !k.isKeyguardLocked) safe("lock") { guard("lockNow", null) } }

    /** Android's own lock can come back while the phone is open: when the part of Android that draws it has begun anew. It goes at
     *  once; if it does not, ours comes in front of it. */
    @Volatile private var free = false; private var watched = false
    private fun watch() { if (watched) return; watched = true; val k = get(KeyguardManager::class.java)!!; runCatching { k.addKeyguardLockedStateListener(java.util.concurrent.Executors.newSingleThreadExecutor()) { on ->
        // (it comes when the phone goes to sleep, too, and before one hears of that: then it has to stay)
        val sleeps = { if (!power.isInteractive) { free = false; Trust.now?.no() }; !free }
        if (on && !sleeps()) { for (n in 0..4) { Thread.sleep(250); if (sleeps() || !k.isKeyguardLocked) return@addKeyguardLockedStateListener; safe("keyguard") { if (k.isDeviceLocked) trusted(); open() } }; Thread.sleep(400); if (!sleeps() && k.isKeyguardLocked) { Log.w(Shell.TAG, "Android's lock stays: ours"); free = false; sh.tell("sleep", "true"); sh.tell("sleep", "false") } } } }.onFailure { Log.w(Shell.TAG, "keyguard: $it") } }

    private fun find(words: String) { if (get(UserManager::class.java)?.isUserUnlocked != true) return; Thread { safe("find") {
        val a = JSONArray(); val u = android.provider.MediaStore.Files.getContentUri("external"); val q = "%" + words.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%"
        sh.contentResolver.query(u, arrayOf("_id", "_display_name", "mime_type", "relative_path"), "_display_name LIKE ? ESCAPE '\\'", arrayOf(q), "date_modified DESC")?.use { while (it.moveToNext() && a.length() < 6) { val m = it.getString(2).orEmpty(); a.put(JSONArray(listOf(it.getString(1), it.getString(3).orEmpty().trim('/'), when { m.startsWith("image/") -> "image"; m.startsWith("video/") -> "film-strip"; m.startsWith("audio/") -> "music-note"; m == "application/pdf" -> "file-pdf"; else -> "file" }, android.content.ContentUris.withAppendedId(u, it.getLong(0)).toString()))) } }
        sh.tell("found", JSONObject().put("words", words).put("files", a).toString())
    } }.start() }

    /** What plays, as soon as notices can be read. */
    fun listen(c: ComponentName) = safe("media") { val m = get(MediaSessionManager::class.java)!!; val f = MediaSessionManager.OnActiveSessionsChangedListener { play(it.orEmpty()) }; m.addOnActiveSessionsChangedListener(f, c, sh.main); play(m.getActiveSessions(c)) }
    private val heard = object : MediaController.Callback() { override fun onPlaybackStateChanged(s: PlaybackState?) = music(); override fun onMetadataChanged(m: MediaMetadata?) = music() }
    private fun play(v: List<MediaController>) { media?.unregisterCallback(heard); media = v.firstOrNull { it.playbackState?.state == PlaybackState.STATE_PLAYING } ?: v.firstOrNull(); media?.registerCallback(heard, sh.main); music() }
    private fun music() { val m = media?.metadata; val s = media?.playbackState; if (m == null || s == null) { say("music" to null); return }; say("music" to JSONArray(listOf(m.getString(MediaMetadata.METADATA_KEY_TITLE).orEmpty(), m.getString(MediaMetadata.METADATA_KEY_ARTIST).orEmpty(), s.state == PlaybackState.STATE_PLAYING, s.position / 1000.0, m.getLong(MediaMetadata.METADATA_KEY_DURATION) / 1000.0))) }
}

/** Says to the lock of Android that the right person is here, after the code was looked at (or the finger, or the face). */
class Trust : android.service.trust.TrustAgentService() {
    companion object { var now: Trust? = null }
    override fun onCreate() { super.onCreate(); now = this; setManagingTrust(true) }
    override fun onDestroy() { now = null; super.onDestroy() }
    /** (the real one wants a callback of its own kind as the last argument: it is found by name) */
    fun yes() { Hidden.call(this, "grantTrust", "SysBoard", 10_000L, 0, null) ?: Unit }
    fun no() { runCatching { revokeTrust() } }
    override fun onDeviceLocked() { no() }
}
