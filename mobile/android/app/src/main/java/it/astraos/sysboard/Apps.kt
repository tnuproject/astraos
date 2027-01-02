package it.astraos.sysboard

import android.app.ActivityManager
import android.app.ActivityOptions
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ApplicationInfo
import android.content.pm.LauncherApps
import android.content.pm.PackageManager
import android.content.pm.ShortcutInfo
import android.graphics.Bitmap
import android.graphics.Canvas
import android.hardware.HardwareBuffer
import android.net.Uri
import android.os.Handler
import android.os.HandlerThread
import android.provider.MediaStore
import android.provider.Settings
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject

/** The apps that can be opened, and the one that is in front. */
class Apps(private val sh: Shell) {
    /** The apps of ours, those that come with the phone and those of the Market: their package, their name, their picture and the part of the App Gallery they stand in. */
    private val ours = listOf(
        listOf("phone", "it.astraos.calls", "Phone", "phone", "talk"), listOf("mechat", "it.astraos.mechat", "MeChat", "mechat", "talk"), listOf("contacts", "it.astraos.contacts", "Contacts", "contacts", "talk"), listOf("email", "it.astraos.mail", "Mail", "email", "talk"),
        listOf("browser", "it.astraos.browser", "Planet", "browser", "tools"), listOf("camera", "it.astraos.camera", "Camera", "camera", "pictures"), listOf("photos", "it.astraos.photos", "Photos", "photos", "pictures"), listOf("music", "it.astraos.music", "Music", "music", "pictures"),
        listOf("videos", "it.astraos.videos", "Videos", "videos", "pictures"), listOf("calendar", "it.astraos.calendar", "Calendar", "calendar", "work"), listOf("notes", "it.astraos.notes", "Notes", "notes", "work"), listOf("reminders", "it.astraos.reminders", "Reminders", "reminders", "work"),
        listOf("files", "it.astraos.files", "Files", "filemanager", "work"), listOf("preview", "it.astraos.preview", "Preview", "preview", "work"), listOf("editor", "it.astraos.editor", "Text Editor", "editor", "work"), listOf("stickies", "it.astraos.stickies", "Stickies", "stickies", "work"),
        listOf("weather", "it.astraos.weather", "Weather", "weather", "tools"), listOf("clock", "it.astraos.clock", "Clock", "clock", "tools"), listOf("calculator", "it.astraos.calculator", "Calculator", "calculator", "tools"), listOf("maps", "it.astraos.maps", "Maps", "maps", "tools"), listOf("books", "it.astraos.books", "Books", "books", "work"), listOf("translate", "it.astraos.translate", "Translate", "translate", "tools"), listOf("compass", "it.astraos.compass", "Compass", "compass", "tools"), listOf("cards", "it.astraos.cards", "Cards", "cards", "tools"), listOf("steps", "it.astraos.steps", "Steps", "steps", "tools"), listOf("lens", "it.astraos.lens", "Magnifier", "lens", "tools"), listOf("podcasts", "it.astraos.podcasts", "Podcasts", "podcasts", "pictures"), listOf("tips", "it.astraos.tips", "Tips", "tips", "tools"), listOf("voice", "it.astraos.voice", "Voice Memos", "voice", "tools"), listOf("chess", "it.astraos.chess", "Chess", "chess", "play"))
    private val names = ours.associate { it[0] to Triple(it[2], it[3], it[4]) }
    /** The name and the picture of an app of the system, by its package. */
    fun known(p: String): Pair<String, String>? = ours.firstOrNull { it[1] == p }?.let { it[2] to it[3] }
    companion object {
        /** What an app is called here: that it is for astraOS goes without saying. */
        fun plain(n: String) = n.replace(Regex("\\s*\\(for astraOS\\)$", RegexOption.IGNORE_CASE), "")
        /** The part of the App Gallery that an app belongs to, as far as it says so. */
        fun part(a: ApplicationInfo) = when (a.category) { ApplicationInfo.CATEGORY_GAME -> "play"; ApplicationInfo.CATEGORY_SOCIAL -> "talk"; ApplicationInfo.CATEGORY_AUDIO, ApplicationInfo.CATEGORY_VIDEO, ApplicationInfo.CATEGORY_IMAGE -> "pictures"; ApplicationInfo.CATEGORY_PRODUCTIVITY -> "work"; ApplicationInfo.CATEGORY_MAPS, ApplicationInfo.CATEGORY_NEWS, ApplicationInfo.CATEGORY_ACCESSIBILITY -> "tools"; else -> "android" }
    }
    /** What only a SIM card has to say, and the page that shows files for other apps. */
    private val not = setOf("com.android.stk", "com.android.settings", Choose.PAGE)
    /** What the system has only to open files with: no icon. */
    private val mute = setOf("preview")
    private val at = HashMap<String, ComponentName>()
    private val back = HandlerThread("apps").apply { start() }.let { Handler(it.looper) }
    private var began = false
    @Volatile var home = true

    fun begin() { if (!began) { began = true; sh.registerReceiver(object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { if (!(i.action == Intent.ACTION_PACKAGE_REMOVED && i.getBooleanExtra(Intent.EXTRA_REPLACING, false))) back.post(::list) } }, IntentFilter().apply { listOf(Intent.ACTION_PACKAGE_ADDED, Intent.ACTION_PACKAGE_REMOVED, Intent.ACTION_PACKAGE_CHANGED).forEach(::addAction); addDataScheme("package") }) }; back.post(::list) }
    private val led = HashMap<String, Long>()
    /** An app that is there for a site ("links" in its app.json) gets the links to it. Android gives them to the browser until somebody says otherwise; whoever put the app there has said so. */
    private fun links(p: String) { val pm = sh.packageManager; runCatching {
        val i = pm.getPackageInfo(p, PackageManager.PackageInfoFlags.of(0)); if (led[p] == i.lastUpdateTime) return; led[p] = i.lastUpdateTime
        runCatching { pm.getActivityInfo(ComponentName(p, "it.astraos.player.Links"), PackageManager.ComponentInfoFlags.of(0)) }.getOrNull() ?: return; val m = sh.getSystemService(android.content.pm.verify.domain.DomainVerificationManager::class.java)
        val had = sh.store().getStringSet("links $p", null).orEmpty(); val s = m.getDomainVerificationUserState(p) ?: return; val l = s.hostToStateMap.keys.filter { !it.endsWith(".invalid") && it !in had }.toSet(); if (l.isEmpty()) return // (only what is new: what somebody has switched off stays off)
        Hidden.call(m, "setDomainVerificationUserSelection", Hidden.call(s, "getIdentifier"), l, true); sh.store().edit().putStringSet("links $p", had + l).apply(); Log.i(Shell.TAG, "links of $p: ${l.joinToString(" ")}") }.onFailure { Log.w(Shell.TAG, "links of $p: $it") } }
    private fun list() {
        // (all of them, before the code was typed after a start, too: what is missing here loses its place on the home screen)
        val pm = sh.packageManager; val v = pm.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), PackageManager.ResolveInfoFlags.of((PackageManager.MATCH_DIRECT_BOOT_AWARE or PackageManager.MATCH_DIRECT_BOOT_UNAWARE).toLong())).filter { it.activityInfo.packageName != sh.packageName && it.activityInfo.packageName !in not }; val a = JSONArray(); val had = HashSet<String>()
        synchronized(at) { at.clear() }
        for ((id, p) in ours) { val i = v.firstOrNull { it.activityInfo.packageName == p } ?: continue; val n = names[id] ?: continue; val own = i.activityInfo.applicationInfo.flags and ApplicationInfo.FLAG_SYSTEM != 0; if (own && id in mute) { had += p; continue }; synchronized(at) { at[id] = ComponentName(i.activityInfo.packageName, i.activityInfo.name) }; had += i.activityInfo.packageName; a.put(JSONObject().put("id", id).put("name", n.first).put("icon", n.second).put("kind", n.third).put("system", own).put("ours", true)) }
        for (i in v) { val p = i.activityInfo.packageName; if (p in had) continue; val id = "$p/${i.activityInfo.name}"; synchronized(at) { at[id] = ComponentName(p, i.activityInfo.name) }
            runCatching { sh.picture("app.$p", face(i.loadIcon(pm))) }
            a.put(JSONObject().put("id", id).put("name", plain(i.loadLabel(pm).toString())).put("icon", "shape:app.$p").put("kind", part(i.activityInfo.applicationInfo)).put("android", true).put("system", i.activityInfo.applicationInfo.flags and ApplicationInfo.FLAG_SYSTEM != 0)) }
        // (these are no apps of Android: they are parts of SysBoard)
        a.put(JSONObject().put("id", "settings").put("name", "Settings").put("icon", "settings").put("kind", "system").put("system", true).put("ours", true))
        a.put(JSONObject().put("id", "market").put("name", "Market").put("icon", "market").put("kind", "system").put("system", true).put("ours", true))
        sh.tell("apps", a.toString()); sh.shop.have(); v.map { it.activityInfo.packageName }.toSet().forEach(::links)
    }
    /** The picture of an app up to its edges: the shape is SysBoard's. */
    fun face(d: android.graphics.drawable.Drawable): Bitmap { val z = 192; val b = Bitmap.createBitmap(z, z, Bitmap.Config.ARGB_8888); val c = Canvas(b); if (d is android.graphics.drawable.AdaptiveIconDrawable) { val o = z / 4; for (l in listOf(d.background, d.foreground)) { l?.setBounds(-o, -o, z + o, z + o); l?.draw(c) } } else { d.setBounds(0, 0, z, z); d.draw(c) }; return b }
    /** What has no icon (a picker, a question of Android's own) is in front: it gets a window like everything else. */
    private fun guest(p: String) { val pm = sh.packageManager; val i = runCatching { pm.getApplicationInfo(p, 0) }.getOrNull() ?: return; runCatching { sh.picture("app.$p", face(i.loadIcon(pm))) }; sh.tell("guest", JSONArray(listOf("?$p", plain(i.loadLabel(pm).toString()))).toString()); sh.say("drawn", "?$p") }
    /** What stands on the home screen: its name in here, what it is called, its picture and its package. */
    fun shown(): List<List<String>> { val pm = sh.packageManager; return synchronized(at) { at.toList() }.mapNotNull { (id, c) -> val n = names[id]; if (n != null) listOf(id, n.first, n.second, c.packageName) else runCatching { listOf(id, plain(pm.getApplicationInfo(c.packageName, 0).loadLabel(pm).toString()), "shape:app.${c.packageName}", c.packageName) }.getOrNull() } }
    fun idOf(p: String): String? = synchronized(at) { at.entries.firstOrNull { it.value.packageName == p }?.key }
    private fun still() = ActivityOptions.makeCustomAnimation(sh, 0, 0).toBundle()

    /** Whether it was something for the apps. */
    fun act(what: String, with: String): Boolean { if (what in setOf("open", "home", "word", "short")) asked++; when (what) {
        "open" -> { val c = synchronized(at) { at[with] } ?: return true; sh.startActivity(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setComponent(c).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED), still()); wait(with, c.packageName) }
        "home" -> { look(); sh.startActivity(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME).setPackage(sh.packageName).putExtra(Home.OURS, true).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), still()) }
        "close" -> { val p = (if (with.startsWith("?")) with.drop(1) else synchronized(at) { at[with] }?.packageName) ?: return true; tasks().filter { it.baseActivity?.packageName == p }.forEach { Hidden.call(atm, "removeTask", it.taskId) } }
        "note" -> Notices.now?.open(with.toInt()); "act" -> Notices.now?.act(with); "faces" -> look()
        "web" -> start(Intent(Intent.ACTION_VIEW, Uri.parse("https://duckduckgo.com/?q=" + Uri.encode(with)))); "file" -> start(Intent(Intent.ACTION_VIEW, Uri.parse(with)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
        "camera" -> { start(Intent(MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA_SECURE)); over() }; "part" -> { parted = above; act("home", "") }
        // (an icon is held: what the app offers by itself; words that one of ours opens with; its page; it goes)
        "quick" -> back.post { offers(with) }
        "word" -> { val (id, w) = with.split(' ', limit = 2); val c = synchronized(at) { at[id] } ?: return true; sh.startActivity(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setComponent(c).putExtra("files", JSONArray(listOf(w)).toString()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), still()); wait(id, c.packageName) }
        "short" -> { val s = cuts.getOrNull(with.toIntOrNull() ?: return true) ?: return true; runCatching { sh.getSystemService(LauncherApps::class.java).startShortcut(s, null, still()) }.onFailure { Log.w(Shell.TAG, "short: $it") }; idOf(s.`package`)?.let { wait(it, s.`package`) } }
        "info" -> synchronized(at) { at[with] }?.let { sh.tell("page", JSONObject.quote("x>apps>app ${it.packageName}")) }
        "gone" -> synchronized(at) { at[with] }?.let { start(Intent(sh, AskRemove::class.java).setData(Uri.fromParts("package", it.packageName, null))) }
        "settings" -> page(with)
        else -> return false
    }; return true }
    /** What Android shows over its lock (who calls, what rings, the camera) is seen over ours as well: looked at for as long as the phone is
     *  shut and lit. `parted`: the one that was pushed away, until it is really gone. */
    @Volatile private var above = ""; @Volatile private var parted = ""
    private val shown by lazy { runCatching { android.app.TaskInfo::class.java.getField("isVisible") }.getOrNull() }
    private val watch = object : Runnable { override fun run() {
        back.removeCallbacks(this); val shut = sh.getSystemService(android.app.KeyguardManager::class.java).isKeyguardLocked; val lit = sh.getSystemService(android.os.PowerManager::class.java).isInteractive
        var p = if (shut && lit) tasks().firstOrNull { runCatching { shown?.getBoolean(it) }.getOrNull() == true }?.let(::whose).orEmpty() else ""; if (p == sh.packageName) p = ""; if (p != parted) parted = "" else p = ""
        if (p != above) { above = p; if (p.isEmpty()) sh.tell("over", "[\"\"]") else { val id = idOf(p); if (id != null) { sh.tell("over", JSONArray(listOf(id)).toString()); sh.say("drawn", id) } else { val pm = sh.packageManager; val i = runCatching { pm.getApplicationInfo(p, 0) }.getOrNull(); if (i != null) { runCatching { sh.picture("app.$p", face(i.loadIcon(pm))) }; sh.tell("over", JSONArray(listOf("?$p", plain(i.loadLabel(pm).toString()))).toString()); sh.say("drawn", "?$p") } } } }
        if (shut && lit) back.postDelayed(this, 250)
    } }
    fun over() { back.post(watch) }
    /** Something is already seen over the lock: who calls, what rings. */
    internal fun covered() = above.isNotEmpty()
    /** What an app offers when its icon is held: at most four, those it has pinned to itself first. */
    private var cuts: List<ShortcutInfo> = emptyList()
    private fun offers(id: String) { val p = synchronized(at) { at[id] }?.packageName ?: return; if (names.containsKey(id)) return; val la = sh.getSystemService(LauncherApps::class.java)
        cuts = runCatching { la.getShortcuts(LauncherApps.ShortcutQuery().setPackage(p).setQueryFlags(LauncherApps.ShortcutQuery.FLAG_MATCH_MANIFEST or LauncherApps.ShortcutQuery.FLAG_MATCH_DYNAMIC), android.os.Process.myUserHandle()) }.onFailure { Log.w(Shell.TAG, "shortcuts: $it") }.getOrNull().orEmpty().filter { it.isEnabled }.sortedWith(compareBy({ !it.isDeclaredInManifest }, { it.rank })).take(4)
        if (cuts.isEmpty()) return; val v = JSONArray(); for ((k, s) in cuts.withIndex()) { runCatching { la.getShortcutIconDrawable(s, 0)?.let { sh.picture("quick.$k", face(it)) } }; v.put(JSONArray(listOf((s.shortLabel ?: s.longLabel ?: continue).toString(), "quick.$k", "$k"))) }
        sh.tell("quick", JSONArray().put(id).put(v).toString()) }
    /** The pages of Android's settings that ours lead to. */
    private fun page(p: String) { val i = Intent(when (p) { "wifi" -> Settings.ACTION_WIFI_SETTINGS; "bt" -> Settings.ACTION_BLUETOOTH_SETTINGS; "cell" -> Settings.ACTION_NETWORK_OPERATOR_SETTINGS; "lock" -> Settings.ACTION_SECURITY_SETTINGS; "notes" -> Settings.ACTION_ALL_APPS_NOTIFICATION_SETTINGS; "sound" -> Settings.ACTION_SOUND_SETTINGS; "focus" -> "android.settings.ZEN_MODE_SETTINGS"; "display" -> Settings.ACTION_DISPLAY_SETTINGS; "wall" -> Intent.ACTION_SET_WALLPAPER; "battery" -> Intent.ACTION_POWER_USAGE_SUMMARY; "apps" -> Settings.ACTION_MANAGE_APPLICATIONS_SETTINGS; "access" -> Settings.ACTION_ACCESSIBILITY_SETTINGS; else -> Settings.ACTION_SETTINGS })
        runCatching { start(i) }.onFailure { start(Intent(Settings.ACTION_SETTINGS)) } }
    private fun start(i: Intent) = sh.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), still())
    @Suppress("DEPRECATION") private fun tasks(): List<ActivityManager.RunningTaskInfo> = sh.getSystemService(ActivityManager::class.java).getRunningTasks(30)
    private val atm by lazy { Hidden.static("android.app.ActivityTaskManager", "getService") }
    fun front(): ActivityManager.RunningTaskInfo? = tasks().firstOrNull()
    /** Whose window it is: a page of the system (a question, the choice of a file) that an app has opened belongs to that app. */
    private fun whose(f: ActivityManager.RunningTaskInfo): String? { val a = f.topActivity?.packageName; val b = f.baseActivity?.packageName; return if (b != null && b != sh.packageName && a != b && (a == Choose.PAGE || a == sh.packageName || idOf(b) != null && a != null && idOf(a) == null)) b else a }
    /** How often an app was asked for, or the home screen: who waits for one that nobody wants any more goes, and lets the next one through. */
    @Volatile private var asked = 0
    /** Waits until the app is in front and has drawn, then its picture makes room for it. */
    private fun wait(id: String, p: String) { val mine = asked; back.post { for (n in 0..80) { if (asked != mine) return@post; val f = front(); if (f?.topActivity?.packageName == p || f?.baseActivity?.packageName == p) { Thread.sleep(160); if (asked == mine) sh.say("drawn", id); return@post }; Thread.sleep(25) }; sh.tell("came", "\"\""); Log.w(Shell.TAG, "$p did not come") } }
    /** Whatever is in front, whoever opened it. */
    fun came(n: Int = 0) { back.post { if (home) return@post; val p = front()?.let(::whose)
        // (home knows that it is left before the app is there: with many things at once that takes a while)
        if (p == null || p == sh.packageName) { if (n < 16) back.postDelayed({ came(n + 1) }, 100L + 40 * n); return@post }; val id = idOf(p); if (id == null) { guest(p); return@post }; sh.say("came", id); sh.say("drawn", id) } }
    /** The app in front as it looks now, for the moment in which it is lifted. The card gets it as it is, nothing is copied. */
    /** What an app looks like now. Since Android 17 pictures of apps have a place of their own. */
    private val snaps by lazy { Hidden.cls("android.window.TaskSnapshotManager")?.let { Hidden.static(it.name, "getInstance") } }
    private fun snap(id: Int): Any? = if (snaps != null) Hidden.call(snaps, "takeTaskSnapshot", id, true) else Hidden.call(atm, "takeTaskSnapshot", id, true) ?: Hidden.call(atm, "getTaskSnapshot", id, false)
    fun look() { back.post { val f = front() ?: return@post; val id = whose(f)?.let { idOf(it) ?: "?$it" } ?: return@post; val s = snap(f.taskId) ?: return@post; val b = Hidden.call(s, "getHardwareBuffer") as? HardwareBuffer ?: return@post; sh.board.post { Engine.buffer("face:$id", b); b.close(); sh.kick() } } }
}
