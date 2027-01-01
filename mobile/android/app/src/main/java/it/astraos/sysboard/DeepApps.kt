package it.astraos.sysboard

import android.Manifest
import android.app.AppOpsManager
import android.app.usage.StorageStatsManager
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageManager
import android.net.Uri
import android.os.BatteryManager
import android.os.Process
import android.os.storage.StorageManager
import android.provider.Settings
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.util.function.Consumer

/** The pages of the settings that are about apps: what is there, what each of them may do, what it needs, and which one opens what. */
internal class DeepApps(private val sh: Shell, private val fresh: () -> Unit) {
    private val pm = sh.packageManager; private val me = Process.myUserHandle(); private val r get() = sh.contentResolver
    private fun <T> or(d: T, f: () -> T): T = runCatching(f).getOrDefault(d)

    fun leaf(p: String): Leaf? { val x = p.substringAfter(' ', ""); return when (p.substringBefore(' ')) { "apps" -> apps(); "app" -> app(x); "notes" -> notes(); "battery" -> battery(); "store" -> store(); "privacy" -> privacy(); "may" -> may(x); "defaults" -> defaults(); "role" -> role(x); "enter" -> enter(); "google" -> google(); "vpn" -> vpn(); "time" -> time(); else -> null } }
    fun did(p: String, id: String, x: String) { val a = p.substringAfter(' ', ""); val on = x == "1"; when (p.substringBefore(' ')) {
        "app" -> appDid(a, id, x, on); "notes" -> if (id == "shy") { Settings.Secure.putInt(r, Notices.SHY, if (on) 0 else 1); Notices.now?.all() } else { val q = x.substringBefore(' '); tellNotes(q, x.endsWith(" 1")) }; "battery" -> if (id == "percent") { Settings.Secure.putInt(r, "astra_percent", if (on) 1 else 0); sh.sys.say("percent" to on) } else if (id == "saver") sh.sys.set("saver", if (on) 1.0 else 0.0) else Settings.Global.putInt(r, "adaptive_battery_management_enabled", if (on) 1 else 0)
        "privacy" -> when (id) { "place" -> sh.first.act("place ${if (on) 1 else 0}"); "mic" -> hush(1, !on); "eye" -> hush(2, !on) }; "may" -> { val q = x.substringBefore(' '); allow(q, group(a), x.endsWith(" 1")) }; "role" -> give(a, id); "enter" -> if (id == "leave") sh.enter.leave(x) else sh.enter.drop(x); "vpn" -> vpnDid(id, x); "time" -> { day = x.toIntOrNull()?.coerceIn(0, 6) ?: 6 }; "google" -> { val then = { sh.tell("shop", "[\"anew\",0]"); fresh() }; if (id == "in") sh.main.post { sh.google.sign(then) } else if (id == "out") { sh.google.leave(); then() } }
    } }

    // ---- how long the phone is looked at, and what for
    private var day = 6; private val past = HashMap<Long, Pair<Map<String, Long>, Int>>()
    /** So long was each app in front between the two, and so often was the phone opened. */
    private fun spent(from: Long, to: Long): Pair<Map<String, Long>, Int> { val m = HashMap<String, Long>(); var on = ""; var since = 0L; var opened = 0; val e = sh.getSystemService(android.app.usage.UsageStatsManager::class.java).queryEvents(from, to) ?: return m to 0; val v = android.app.usage.UsageEvents.Event()
        fun close(t: Long) { if (on.isNotEmpty()) m[on] = (m[on] ?: 0) + (t - since).coerceAtLeast(0); on = "" }
        while (e.hasNextEvent()) { e.getNextEvent(v); when (v.eventType) { 1 -> if (v.packageName != on) { close(v.timeStamp); on = v.packageName; since = v.timeStamp }; 2 -> if (v.packageName == on) close(v.timeStamp); 16, 26 -> close(v.timeStamp); 18 -> opened++ } }
        close(minOf(to, System.currentTimeMillis())); return m to opened }
    private fun span(ms: Long): String { val n = (ms / 60000).toInt(); return if (n >= 60) "${n / 60} h ${n % 60} min" else if (n > 0 || ms == 0L) "$n min" else "< 1 min" }
    private fun time(): Leaf { val l = Leaf("Screen Time"); val o = all().associateBy { it.pack }; val at = { back: Int -> java.util.Calendar.getInstance().apply { set(java.util.Calendar.HOUR_OF_DAY, 0); set(java.util.Calendar.MINUTE, 0); set(java.util.Calendar.SECOND, 0); set(java.util.Calendar.MILLISECOND, 0); add(java.util.Calendar.DAY_OF_YEAR, -back) }.timeInMillis }
        val v = (0..6).map { i -> val a = at(6 - i); val b = at(5 - i); if (i == 6) spent(a, b) else past.getOrPut(a) { spent(a, b) } }; val sum = v.map { x -> x.first.filterKeys(o::containsKey).values.sum() }; val most = sum.max().coerceAtLeast(3_600_000); val lang = java.util.Locale.getDefault(); val d = java.util.Date(at(6 - day))
        val name = { f: String, x: java.util.Date -> java.text.SimpleDateFormat(f, lang).format(x) }
        l.group { line("days", "day", if (day == 6) "Today" else name(android.text.format.DateFormat.getBestDateTimePattern(lang, "EEEEdMMMM"), d).replaceFirstChar(Char::uppercase), "raw" to (day != 6), "now" to span(sum[day]), "parts" to JSONArray((0..6).map { JSONArray(listOf(sum[it].toDouble() / most, if (it == day) 1 else 0, name("EEE", java.util.Date(at(6 - it))).trimEnd('.'), "")) })) }
        l.group("Apps") { for ((p, ms) in v[day].first.filterKeys(o::containsKey).toList().sortedByDescending { it.second }.take(20)) app("go", "app $p", o.getValue(p), "now" to span(ms)) }
        l.group("", "Only this phone knows it: it is not sent to anyone.") { info("Opened", w("{} times", v[day].second)) }; return l }

    // ---- the tunnels of other apps, and who is asked where a site is
    private val tunnels by lazy { sh.getSystemService("vpn_management") }
    private fun always(): String? = or(null) { Hidden.call(tunnels, "getAlwaysOnVpnPackageForUser", 0) as? String }
    private fun vpn(): Leaf { val l = Leaf("VPN and DNS"); val v = pm.queryIntentServices(android.content.Intent("android.net.VpnService"), 0).map { it.serviceInfo.packageName }.distinct().map { one(it) }; val on = always()
        if (v.isEmpty()) l.group { line("hero", "", "No VPN app", "sym" to "key.fill", "col" to 0x2f6df0, "note" to "Apps for a VPN are on the Market. A key at the top of the screen shows when one is connected.") }
        for (o in v) l.group { app("act", "open ${o.pack}", o); switch("always ${o.pack}", "Always on", o.pack == on, "note" to "It connects by itself, and nothing goes to the internet without it.") }
        val how = Settings.Global.getString(r, "private_dns_mode") ?: "opportunistic"; l.group("Private DNS", "Which site is where is asked encrypted, so that nobody on the way sees what you visit.") { pick("auto", "Automatic", how == "opportunistic"); pick("off", "Off", how == "off"); pick("own", "A provider you choose", how == "hostname") }
        if (how == "hostname") l.group { line("text", "name", "dns.example.com", "v" to 1f, "now" to (Settings.Global.getString(r, "private_dns_specifier") ?: "")) }; return l }
    private fun vpnDid(id: String, x: String) { val g = { k: String, v: String -> Settings.Global.putString(r, k, v) }; when (id) {
        "open" -> pm.getLaunchIntentForPackage(x.removeSuffix(" 1"))?.let { sh.startActivity(it.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)) }
        "always" -> { val p = x.substringBefore(' '); val yes = x.endsWith(" 1"); if (yes) Hidden.call(tunnels, "prepareVpn", null, p, 0); val ok = Hidden.call(tunnels, "setAlwaysOnVpnPackageForUser", 0, if (yes) p else null, yes, null); Log.i(Shell.TAG, "$p always on, $yes: $ok") }
        "auto" -> g("private_dns_mode", "opportunistic"); "off" -> g("private_dns_mode", "off"); "own" -> { if (Settings.Global.getString(r, "private_dns_specifier").isNullOrBlank()) g("private_dns_specifier", "dns.quad9.net"); g("private_dns_mode", "hostname") }
        "name" -> { val n = x.trim().removePrefix("https://").removePrefix("tls://").trimEnd('/', '.'); if (n.length in 3..253 && '.' in n && n.all { it.isLetterOrDigit() || it == '.' || it == '-' }) g("private_dns_specifier", n) } } }

    // ---- what is there
    private class One(val pack: String, val name: String, val icon: String, val ours: Boolean, val system: Boolean)
    /** (those that can be opened: what is only a part of the system is not an app for whoever uses the phone) */
    private fun all(): List<One> = sh.apps.shown().map { (id, name, icon, pack) -> val f = or(0) { pm.getApplicationInfo(pack, 0).flags }; One(pack, name, icon, '/' !in id, f and ApplicationInfo.FLAG_SYSTEM != 0) }.distinctBy { it.pack }.sortedWith(compareBy(java.text.Collator.getInstance()) { x: One -> x.name })
    private fun one(p: String): One = all().firstOrNull { it.pack == p } ?: run { val i = pm.getApplicationInfo(p, 0); sh.picture("app.$p", sh.apps.face(i.loadIcon(pm))); One(p, i.loadLabel(pm).toString(), "shape:app.$p", false, i.flags and ApplicationInfo.FLAG_SYSTEM != 0) }
    private fun Lines.app(kind: String, id: String, o: One, vararg more: Pair<String, Any?>) = line(kind, id, o.name, "icon" to o.icon, "raw" to !o.ours, *more)
    private val sizes = HashMap<String, Long>()
    private fun size(b: Long): String = android.text.format.Formatter.formatShortFileSize(sh, b)
    private fun stats(p: String): android.app.usage.StorageStats? = or(null) { sh.getSystemService(StorageStatsManager::class.java).queryStatsForPackage(StorageManager.UUID_DEFAULT, p, me) }
    private fun apps(): Leaf { val l = Leaf("Apps"); l.group { go("defaults", "Default apps") }; val v = all(); for (o in v) if (o.pack !in sizes) stats(o.pack)?.let { sizes[o.pack] = it.appBytes + it.dataBytes }
        l.group("Installed") { for (o in v.filter { !it.system }) app("go", "app ${o.pack}", o, "now" to sizes[o.pack]?.let(::size)) }; l.group("Part of astraOS") { for (o in v.filter { it.system }) app("go", "app ${o.pack}", o, "now" to sizes[o.pack]?.let(::size)) }; return l }

    // ---- what one of them may do
    private class May(val id: String, val name: String, val sym: String, val col: Int, vararg val all: String)
    private val groups = listOf(
        May("place", "Location", "map-pin.fill", 0x2f8bf0, Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION), May("always", "Location, also when closed", "map-pin.fill", 0x2f8bf0, Manifest.permission.ACCESS_BACKGROUND_LOCATION),
        May("eye", "Camera", "camera.fill", 0x8a8a94, Manifest.permission.CAMERA), May("mic", "Microphone", "microphone.fill", 0xff9f0a, Manifest.permission.RECORD_AUDIO),
        May("media", "Photos and media", "images-square.fill", 0x7f63e8, Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_AUDIO, "android.permission.READ_MEDIA_VISUAL_USER_SELECTED", Manifest.permission.ACCESS_MEDIA_LOCATION, Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE),
        May("people", "Contacts", "address-book.fill", 0xff9f0a, Manifest.permission.READ_CONTACTS, Manifest.permission.WRITE_CONTACTS, Manifest.permission.GET_ACCOUNTS), May("dates", "Calendar", "calendar-blank.fill", 0xff453a, Manifest.permission.READ_CALENDAR, Manifest.permission.WRITE_CALENDAR),
        May("phone", "Phone", "phone.fill", 0x32c75a, Manifest.permission.READ_PHONE_STATE, Manifest.permission.READ_PHONE_NUMBERS, Manifest.permission.CALL_PHONE, Manifest.permission.ANSWER_PHONE_CALLS, "com.android.voicemail.permission.ADD_VOICEMAIL", Manifest.permission.USE_SIP, Manifest.permission.ACCEPT_HANDOVER), May("calls", "List of calls", "phone.fill", 0x32c75a, Manifest.permission.READ_CALL_LOG, Manifest.permission.WRITE_CALL_LOG, "android.permission.PROCESS_OUTGOING_CALLS"),
        May("sms", "Messages", "chat-circle.fill", 0x32c75a, Manifest.permission.SEND_SMS, Manifest.permission.RECEIVE_SMS, Manifest.permission.READ_SMS, Manifest.permission.RECEIVE_WAP_PUSH, Manifest.permission.RECEIVE_MMS), May("near", "Devices nearby", "bluetooth.bold", 0x2f8bf0, Manifest.permission.BLUETOOTH_CONNECT, Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_ADVERTISE, Manifest.permission.NEARBY_WIFI_DEVICES, Manifest.permission.UWB_RANGING),
        May("moves", "Movement", "person-simple-run.fill", 0x32c75a, Manifest.permission.ACTIVITY_RECOGNITION), May("body", "Body sensors", "heartbeat.fill", 0xff375f, Manifest.permission.BODY_SENSORS, "android.permission.BODY_SENSORS_BACKGROUND"))
    private fun group(id: String) = groups.first { it.id == id }
    private fun info(p: String): PackageInfo = pm.getPackageInfo(p, PackageManager.GET_PERMISSIONS)
    /** What it asks for out of a group, and what of that it has. */
    private fun wants(i: PackageInfo, m: May): List<Pair<String, Boolean>> { val v = i.requestedPermissions ?: return listOf(); val f = i.requestedPermissionsFlags; return v.indices.filter { v[it] in m.all }.map { v[it] to (f != null && f[it] and PackageInfo.REQUESTED_PERMISSION_GRANTED != 0) } }
    private fun fixed(p: String, perm: String) = ((Hidden.call(pm, "getPermissionFlags", perm, p, me) as? Int) ?: 0) and 0x10 != 0
    private fun allow(p: String, m: May, on: Boolean) { for ((q, has) in wants(info(p), m)) if (has != on && !fixed(p, q)) { if (on) Hidden.call(pm, "grantRuntimePermission", p, q, me) else Hidden.call(pm, "revokeRuntimePermission", p, q, me); Hidden.call(pm, "updatePermissionFlags", q, p, 3, if (on) 1 else 3, me) }
        if (!on && m.id == "place") allow(p, group("always"), false); if (on && m.id == "always") allow(p, group("place"), true) }
    // (what stands behind a page of its own in Android: drawn over others, putting apps on the phone, all files...)
    private class Op(val id: String, val name: String, val asks: String)
    private val ops = listOf(Op("android:system_alert_window", "Draw over other apps", "android.permission.SYSTEM_ALERT_WINDOW"), Op("android:request_install_packages", "Install apps", "android.permission.REQUEST_INSTALL_PACKAGES"), Op("android:manage_external_storage", "All files", "android.permission.MANAGE_EXTERNAL_STORAGE"), Op("android:write_settings", "Change settings", "android.permission.WRITE_SETTINGS"), Op("android:schedule_exact_alarm", "Alarms on the minute", "android.permission.SCHEDULE_EXACT_ALARM"), Op("android:picture_in_picture", "Small window over others", ""), Op("android:get_usage_stats", "See which apps are used", "android.permission.PACKAGE_USAGE_STATS"), Op("android:use_full_screen_intent", "Fill the screen when something comes", "android.permission.USE_FULL_SCREEN_INTENT"))
    private val opm = sh.getSystemService(AppOpsManager::class.java)
    private fun op(o: Op, uid: Int, p: String): Boolean { val m = or(AppOpsManager.MODE_ERRORED) { opm.unsafeCheckOpNoThrow(o.id, uid, p) }; return m == AppOpsManager.MODE_ALLOWED || m == AppOpsManager.MODE_DEFAULT && (o.id == "android:picture_in_picture" || pm.checkPermission(o.asks, p) == PackageManager.PERMISSION_GRANTED) }
    private fun listens(p: String) = or(listOf<android.content.ComponentName>()) { pm.queryIntentServices(Intent("android.service.notification.NotificationListenerService").setPackage(p), 0).map { android.content.ComponentName(p, it.serviceInfo.name) } }
    private val man = sh.getSystemService(android.app.NotificationManager::class.java)

    private fun app(p: String): Leaf { val o = one(p); val i = info(p); val a = i.applicationInfo!!; val l = Leaf(o.name); val ours = p == sh.packageName || p.startsWith("it.astraos.")
        l.group { app("hero", "", o, "note" to i.versionName?.let { w("Version {}", it.removeSuffix(".0")) }) }
        l.group { if (sh.apps.idOf(p) != null) act("open", "Open"); switch("notes", "Notifications", may(p, a.uid)) }
        val mays = groups.mapNotNull { m -> val v = wants(i, m).filter { !fixed(p, it.first) }; if (v.isEmpty()) null else m to v.any { it.second } }; l.group("May use") { for ((m, y) in mays) switch("may-${m.id}", m.name, y, "sym" to m.sym, "col" to m.col) }
        if (!o.system) { val pip = or(false) { pm.getPackageInfo(p, PackageManager.GET_ACTIVITIES).activities.orEmpty().any { Hidden.call(it, "supportsPictureInPicture") == true } }; val asks = i.requestedPermissions.orEmpty().toSet(); val hear = listens(p)
            l.group("Also") { for (x in ops) if (if (x.asks.isEmpty()) pip else x.asks in asks) switch(x.id, x.name, op(x, a.uid, p)); for (c in hear) switch("hear ${c.flattenToString()}", "Read notifications", man.isNotificationListenerAccessGranted(c)); if (Manifest.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS in asks || !resting(p)) switch("awake", "Work in the background without limits", !resting(p), "note" to "It uses more of the battery.") } }
        val s = stats(p); l.group("Storage") { if (s != null) { info("App", size(s.appBytes)); info("Its data", size(s.dataBytes)); if (s.cacheBytes > 0) act("cache", "Empty the cache", "now" to size(s.cacheBytes)) }; if (!ours) line("ask", "wipe", "Delete its data", "red" to true, "now" to "Delete", "note" to "Everything that this app has saved on the phone is deleted.") }
        l.group { if (!ours && p != "com.android.systemui") act("stop", "Stop it now"); if (!o.system) line("ask", "away", "Uninstall", "red" to true, "now" to "Uninstall", "note" to "The app and its data are removed from the phone.") }
        return l }
    private fun appDid(p: String, id: String, x: String, on: Boolean) { val uid = pm.getApplicationInfo(p, 0).uid; when {
        id == "open" -> sh.apps.idOf(p)?.let { sh.tell("launch", JSONObject.quote(it)) }; id == "notes" -> tellNotes(p, on); id.startsWith("may-") -> allow(p, group(id.drop(4)), on); id.startsWith("android:") -> Hidden.call(opm, "setMode", id, uid, p, if (on) AppOpsManager.MODE_ALLOWED else AppOpsManager.MODE_ERRORED)
        id == "hear" -> android.content.ComponentName.unflattenFromString(x.substringBefore(' '))?.let { Hidden.call(man, "setNotificationListenerAccessGranted", it, x.endsWith(" 1")) }
        id == "awake" -> { val d = Hidden.service("deviceidle", "android.os.IDeviceIdleController"); if (on) Hidden.call(d, "addPowerSaveWhitelistApp", p) else Hidden.call(d, "removePowerSaveWhitelistApp", p) }
        id == "cache" -> { Hidden.call(pm, "deleteApplicationCacheFiles", p, null); sizes.remove(p) }; id == "wipe" -> if (on) { Hidden.call(sh.getSystemService(android.app.ActivityManager::class.java), "clearApplicationUserData", p, null); sizes.remove(p) }
        id == "stop" -> Hidden.call(sh.getSystemService(android.app.ActivityManager::class.java), "forceStopPackage", p); id == "away" -> if (on) { sh.shop.away(p); sizes.remove(p); sh.tell("page", "\"x>apps\"") }
    } }
    private fun resting(p: String) = !sh.getSystemService(android.os.PowerManager::class.java).isIgnoringBatteryOptimizations(p)

    // ---- notifications
    private val board by lazy { Hidden.service("notification", "android.app.INotificationManager") }
    private fun may(p: String, uid: Int) = Hidden.call(board, "areNotificationsEnabledForPackage", p, uid) != false
    private fun tellNotes(p: String, on: Boolean) { Hidden.call(board, "setNotificationsEnabledForPackage", p, pm.getApplicationInfo(p, 0).uid, on) }
    private fun notes(): Leaf { val l = Leaf("Notifications"); l.group(foot = "Until the phone is unlocked it only says which app has something new.") { switch("shy", "Hide contents on the lock screen", Settings.Secure.getInt(sh.contentResolver, Notices.SHY, 1) == 0) }; l.group("Apps", foot = "Whoever may not send any stays silent, too.") { for (o in all()) app("switch", "notes ${o.pack}", o, "on" to or(true) { may(o.pack, pm.getApplicationInfo(o.pack, 0).uid) }) }; return l }

    // ---- the battery
    private fun battery(): Leaf { val l = Leaf("Battery"); val b = sh.registerReceiver(null, android.content.IntentFilter(Intent.ACTION_BATTERY_CHANGED)); val v = b?.let { it.getIntExtra(BatteryManager.EXTRA_LEVEL, 0) * 100 / it.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1) } ?: 0; val plug = (b?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0) != 0
        val left = if (plug) ((sh.getSystemService(BatteryManager::class.java).computeChargeTimeRemaining()) / 60000).toInt() else (sh.getSystemService(android.os.PowerManager::class.java).batteryDischargePrediction?.toMinutes()?.toInt() ?: 0)
        val note = when { plug && v >= 100 -> "Full"; plug && left > 0 -> if (left >= 90) w("Charging · full in about {} hours", Math.round(left / 60f)) else w("Charging · full in {} minutes", left); plug -> "Charging"; left >= 90 -> w("About {} hours left", Math.round(left / 60f)); left > 0 -> w("About {} minutes left", left); else -> "" }
        l.group { line("hero", "", "$v %", "raw" to true, "sym" to if (plug) "battery-charging.fill" else if (v > 60) "battery-high.fill" else if (v > 25) "battery-medium.fill" else "battery-low.fill", "col" to if (v <= 20 && !plug) 0xff453a else 0x32c75a, "v" to v / 100f, "note" to note) }
        l.group(foot = "The number stands inside the battery at the top of the screen.") { switch("percent", "Battery percentage", Settings.Secure.getInt(r, "astra_percent", 1) == 1) }
        l.group(foot = "Apps rest in the background, and the screen gets a little darker.") { switch("saver", "Power saving", sh.getSystemService(android.os.PowerManager::class.java).isPowerSaveMode) }; l.group { switch("learns", "Let apps that are rarely used rest", Settings.Global.getInt(r, "adaptive_battery_management_enabled", 1) == 1) }
        val used = or(listOf()) { used() }; l.group("Since the last charge") { for ((o, k) in used) app("go", "app ${o.pack}", o, "now" to if (k < 1) "< 1 %" else "${Math.round(k)} %") }
        l.group { val t = b?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0; info("Temperature", if (t > 0) "${Math.round(t / 10f)} °C" else null); val c = b?.getIntExtra("android.os.extra.CYCLE_COUNT", 0) ?: 0; info("Charged so often", if (c > 0) "$c" else null) }; return l }
    private fun used(): List<Pair<One, Double>> { val u = Hidden.call(sh.getSystemService("batterystats"), "getBatteryUsageStats") ?: return listOf(); val full = (Hidden.call(u, "getConsumedPower") as? Double) ?: 0.0; val v = (Hidden.call(u, "getUidBatteryConsumers") as? List<*>).orEmpty().filterNotNull(); val o = all().associateBy { or(-1) { pm.getApplicationInfo(it.pack, 0).uid } }
        val s = v.mapNotNull { c -> val n = o[Hidden.call(c, "getUid") as? Int ?: -2] ?: return@mapNotNull null; n to ((Hidden.call(c, "getConsumedPower") as? Double) ?: 0.0) }; val sum = maxOf(full, s.sumOf { it.second }); if (sum <= 0.0) return listOf(); runCatching { Hidden.call(u, "close") }; return s.map { it.first to it.second * 100 / sum }.filter { it.second >= 0.5 }.sortedByDescending { it.second }.take(12) }

    // ---- storage
    private fun store(): Leaf { val l = Leaf("Storage"); val st = sh.getSystemService(StorageStatsManager::class.java); val u = StorageManager.UUID_DEFAULT; val all = st.getTotalBytes(u); val free = st.getFreeBytes(u); val x = st.queryExternalStatsForUser(u, me); val a = st.queryStatsForUser(u, me); val media = x.imageBytes + x.videoBytes + x.audioBytes; val apps = a.appBytes + a.dataBytes; val other = (all - free - apps - media).coerceAtLeast(0)
        fun part(b: Long, c: Int, n: String) = JSONArray(listOf(b.toDouble() / all, c, n, size(b)))
        l.group { line("bar", "", size(all), "raw" to true, "parts" to JSONArray(listOf(part(apps, 0x2f8bf0, "Apps"), part(media, 0x7f63e8, "Photos and media"), part(other, 0x8a8a94, "astraOS and the rest"), part(free, 0, "Free")))) }
        for (o in all()) stats(o.pack)?.let { sizes[o.pack] = it.appBytes + it.dataBytes }; l.group("The largest apps") { for (o in all().sortedByDescending { sizes[it.pack] ?: 0 }.take(12)) app("go", "app ${o.pack}", o, "now" to sizes[o.pack]?.let(::size)) }; return l }

    // ---- what apps may see
    private val shut by lazy { sh.getSystemService("sensor_privacy") }
    /** 1: the microphone, 2: the camera. */
    private fun can(s: Int) = Hidden.call(shut, "supportsSensorToggle", s) == true
    private fun hushed(s: Int) = Hidden.call(shut, "isSensorPrivacyEnabled", 1, s) == true
    private fun hush(s: Int, on: Boolean) { Hidden.call(shut, "setSensorPrivacy", s, on) }
    private fun privacy(): Leaf { val l = Leaf("Privacy"); val place = or(false) { sh.getSystemService(android.location.LocationManager::class.java).isLocationEnabled }; l.group(foot = "Switched off here, no app at all can use it.") { switch("place", "Location", place); if (can(2)) switch("eye", "Camera", !hushed(2)); if (can(1)) switch("mic", "Microphone", !hushed(1)) }
        val v = all().map { it to or(null) { info(it.pack) } }; l.group("Who may use what") { for (m in groups) { val n = v.count { (_, i) -> i != null && wants(i, m).any { it.second } }; if (v.any { (_, i) -> i != null && wants(i, m).isNotEmpty() }) go("may ${m.id}", m.name, "sym" to m.sym, "col" to m.col, "now" to "$n") } }; return l }
    private fun may(id: String): Leaf { val m = group(id); val l = Leaf(m.name); l.group { for (o in all()) { val v = wants(or(null) { info(o.pack) } ?: continue, m); if (v.isEmpty()) continue; if (v.all { fixed(o.pack, it.first) }) app("info", "", o, "now" to "Always") else app("switch", "may ${o.pack}", o, "on" to v.any { it.second }) } }; return l }

    // ---- who knows whose phone it is (Enter.kt)
    private fun enter(): Leaf { val l = Leaf("Apps with your astraID"); val v = sh.enter.all().mapNotNull { k -> or(null) { one(k.pack) }?.let { k to it } }
        l.group(foot = if (v.isEmpty()) "Apps that you sign in to with your astraID appear here." else "Apps that you remove here have to ask you again.") { if (v.isEmpty()) info("No apps yet", " "); for ((k, o) in v) app("ask", "drop ${o.pack}", o, "note" to if (k.mail) "Knows your name and address" else "Knows your name", "now" to "Remove", "red" to true) }
        val w = sh.enter.sites(); if (w.isNotEmpty()) l.group("Sites") { for (k in w) line("ask", "leave ${k.optString("client")}", k.optString("name"), "raw" to true, "sym" to "globe-simple.fill", "col" to 0x2f8bf0, "note" to k.optString("host"), "now" to "Remove", "red" to true) }; return l }

    /** The account of Google Play (Google.kt). */
    private var looked = false
    private fun google(): Leaf { val g = sh.google; val l = Leaf("Google account"); val m = g.mail; if (!looked) { looked = true; Thread { g.look(); if (g.there.isNotEmpty()) fresh() }.start() }
        l.group { line("hero", "", if (m.isEmpty()) "Your apps from Google Play" else m, "raw" to m.isNotEmpty(), "sym" to "google-logo.bold", "col" to 0x4285f4, "note" to if (m.isEmpty()) "Sign in, and the Market also gets the apps that you have bought there." else "The Market uses this account for the apps from Google Play.") }
        if (g.wrong.isNotEmpty()) l.group { info(g.wrong, " ") }
        if (m.isEmpty()) l.group(foot = "You sign in on Google's own page. astraOS never sees your password and keeps the access on this phone only, encrypted. Google does not plan for other stores than its own: whether you use yours here is up to you.") { if (g.there.isNotEmpty()) info("On your other devices", g.there); if (g.busy) line("busy", "", "Signing in…") else act("in", "Sign in with Google") }
        else l.group(foot = "Your astraID remembers the address, so that your other devices know it. The access itself never leaves this phone.") { line("ask", "out", "Sign out", "red" to true, "now" to "Sign out", "note" to "Apps that you have already installed stay.") }
        return l }

    // ---- which app opens what
    private val roles = listOf(Triple("BROWSER", "Browser", Intent(Intent.ACTION_VIEW, Uri.parse("https://astraos.it")).addCategory(Intent.CATEGORY_BROWSABLE)), Triple("DIALER", "Calls", Intent(Intent.ACTION_DIAL)), Triple("SMS", "Messages", Intent(Intent.ACTION_SENDTO, Uri.parse("smsto:"))))
    private val rm = sh.getSystemService(android.app.role.RoleManager::class.java)
    private fun holder(k: String): String? = (Hidden.call(rm, "getRoleHolders", "android.app.role.$k") as? List<*>)?.firstOrNull()?.toString()
    private fun defaults(): Leaf { val l = Leaf("Default apps"); l.group(foot = "These apps open when you tap a link, a number or a message.") { for ((k, n, _) in roles) go("role $k", n, "now" to holder(k)?.let { or(null) { one(it).name } }) }; return l }
    private fun role(k: String): Leaf { val (_, n, i) = roles.first { it.first == k }; val l = Leaf(n); val now = holder(k); val v = pm.queryIntentActivities(i, PackageManager.MATCH_ALL).filter { k != "BROWSER" || it.filter == null || it.filter.countDataAuthorities() == 0 }.map { it.activityInfo.packageName }.filter { it != sh.packageName }.distinct(); l.group { for (p in v) { val o = one(p); app("pick", p, o, "on" to (p == now)) } }; return l }
    private fun give(k: String, p: String) { Hidden.call(rm, "addRoleHolderAsUser", "android.app.role.$k", p, 0, me, sh.mainExecutor, Consumer<Boolean> { ok -> Log.i(Shell.TAG, "$p opens $k: $ok"); fresh() }) }
}
