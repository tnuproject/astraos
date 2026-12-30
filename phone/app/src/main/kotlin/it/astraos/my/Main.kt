package it.astraos.my

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import java.io.File

class Main : ComponentActivity() {
    private var page by mutableStateOf("home"); private var shared by mutableStateOf<List<Thing>>(emptyList()); private var words by mutableStateOf("")
    override fun onCreate(b: Bundle?) { super.onCreate(b); enableEdgeToEdge(); if (b == null) take(intent)
        setContent { CompositionLocalProvider(LocalTones provides Tones(isSystemInDarkTheme())) { Box(Modifier.fillMaxSize().background(tones.back)) { if (Hub.me == null) Welcome() else if (page == "hand") HandPage { page = "home" } else Home(page, { page = it }, shared, words) { shared = emptyList(); words = "" }; Asked() } } } }
    override fun onNewIntent(i: Intent) { super.onNewIntent(i); setIntent(i); take(i) }
    /** Something was shared with us, or a notification was tapped. */
    @Suppress("DEPRECATION") private fun take(i: Intent) { i.getStringExtra("page")?.let { page = it }
        val l = when (i.action) { Intent.ACTION_SEND -> listOfNotNull(i.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)); Intent.ACTION_SEND_MULTIPLE -> i.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty(); else -> return }
        // (nobody may make us send what is our own)
        shared = l.filter { it.scheme == "content" && it.authority?.startsWith(packageName) != true }.mapNotNull { thing(this, it) }; words = if (shared.isEmpty()) i.getStringExtra(Intent.EXTRA_TEXT) ?: "" else ""; page = "drop" }
    override fun onStart() { super.onStart(); Hub.look(true); if (Hub.me != null) Hub.update() }
    override fun onResume() { super.onResume(); Phone.ring(false); Ears.wake(); Phone.hi(); Calls.start(); Photos.start(); Contacts.sync() }
    override fun onStop() { super.onStop(); Hand.end(); Hub.look(false) }
}
private fun web(c: Context, u: String) = runCatching { c.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(u))) }

// ---- coming in
@Composable private fun Rows() { val c = LocalContext.current; val all = remember { c.assets.list("apps").orEmpty().map { android.graphics.BitmapFactory.decodeStream(c.assets.open("apps/$it")).asImageBitmap() } }; val a by rememberInfiniteTransition("rows").animateFloat(0f, 1f, infiniteRepeatable(tween(40000, easing = LinearEasing)), "a")
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(0.dp)), Arrangement.spacedBy(14.dp)) { for (r in 0..2) { val l = all.filterIndexed { i, _ -> i % 3 == r }; Row(Modifier.wrapContentWidth(Alignment.Start, true).graphicsLayer { val w = l.size * 78.dp.toPx(); translationX = if (r % 2 == 0) -a * w else (a - 1) * w }, Arrangement.spacedBy(14.dp)) { repeat(3) { l.forEach { Image(it, null, Modifier.size(64.dp)) } } } } } }
@Composable private fun Welcome() { val c = LocalContext.current; var form by remember { mutableStateOf(false) }; var mail by remember { mutableStateOf("") }; var word by remember { mutableStateOf("") }; var code by remember { mutableStateOf("") }; var step by remember { mutableStateOf("") }; var busy by remember { mutableStateOf(false) }; var wrong by remember { mutableStateOf("") }
    BackHandler(form) { if (step != "") step = "" else form = false }
    fun go() { if (busy || mail.isBlank() || word.isEmpty()) return; busy = true; wrong = ""; Hub.work.execute { try { val m = Net.enter(mail.trim(), word, code.trim()); Hub.ui { word = ""; code = "" }; Hub.enter(m) } catch (e: Refused) { Hub.ui { if (e.code == 428) { step = e.message ?: "code"; code = "" } else wrong = t(e.message ?: "") } } catch (e: Exception) { Log.w("enter", e); Hub.ui { wrong = e.message ?: t("Something went wrong") } } finally { Hub.ui { busy = false } } } }
    Column(Modifier.fillMaxSize().systemBarsPadding().imePadding().verticalScroll(rememberScrollState()), horizontalAlignment = Alignment.CenterHorizontally) {
        AnimatedVisibility(!form) { Column(horizontalAlignment = Alignment.CenterHorizontally) { Spacer(Modifier.height(44.dp)); Rows(); Spacer(Modifier.height(48.dp)) } }
        if (form) Spacer(Modifier.height(64.dp)); Image(painterResource(R.drawable.logo), "astra", Modifier.height(if (form) 34.dp else 42.dp)); Spacer(Modifier.height(22.dp))
        AnimatedContent(if (!form) 0 else if (step == "") 1 else 2, Modifier.padding(horizontal = 26.dp), transitionSpec = { (fadeIn() + slideInHorizontally(spring(.8f, 300f)) { it / 3 }) togetherWith (fadeOut(tween(120))) }, label = "step") { n -> Column(Modifier.fillMaxWidth().widthIn(max = 420.dp), Arrangement.spacedBy(14.dp), Alignment.CenterHorizontally) { when (n) {
            0 -> { Txt(t("Your phone and your computer, together."), 27f, 700, align = TextAlign.Center); Txt(t("Calls and notifications on your computer, quick file transfers, and the same contacts and photos on both."), 15f, color = tones.dim, align = TextAlign.Center); Spacer(Modifier.height(8.dp)); Btn(t("Sign in with astraID"), m = Modifier.fillMaxWidth()) { form = true }; Btn(t("Create an astraID"), main = false, m = Modifier.fillMaxWidth()) { web(c, Net.site("id")) } }
            1 -> { Txt(t("Sign in with your astraID"), 24f, 700, align = TextAlign.Center); Spacer(Modifier.height(2.dp)); Field(mail, t("Email address"), kind = KeyboardType.Email) { mail = it }; Field(word, t("Password"), secret = true, last = true, done = ::go) { word = it } ; Problem(wrong); Btn(if (busy) t("One moment…") else t("Continue"), on = !busy && mail.isNotBlank() && word.isNotEmpty(), m = Modifier.fillMaxWidth(), act = ::go); Btn(t("Forgot your password?"), main = false) { web(c, Net.site("id")) } }
            else -> { Txt(t("Two-step verification"), 24f, 700); Txt(if (step == "mail") t("Enter the code we sent to {}.", mail.trim()) else t("Enter the code from your authenticator app."), 15f, color = tones.dim, align = TextAlign.Center); Field(code, t("Code"), kind = KeyboardType.Number, last = true, done = ::go) { code = it.take(20) }; Problem(wrong); Btn(if (busy) t("One moment…") else t("Continue"), on = !busy && code.isNotBlank(), m = Modifier.fillMaxWidth(), act = ::go) }
        } } }
        Spacer(Modifier.height(30.dp)) } }
@Composable private fun Problem(s: String) { AnimatedVisibility(s.isNotEmpty()) { Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(RED.copy(alpha = .14f)).padding(13.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { Sym("warning-circle.fill", 20.dp, RED); Txt(s, 14f, m = Modifier.weight(1f)) } } }

// ---- inside
@Composable private fun Home(page: String, go: (String) -> Unit, shared: List<Thing>, words: String, sent: () -> Unit) { BackHandler(page != "home") { go("home") }
    Box(Modifier.fillMaxSize()) {
        AnimatedContent(page, transitionSpec = { val o = listOf("home", "drop", "me"); val d = if (o.indexOf(targetState) > o.indexOf(initialState)) 1 else -1; (fadeIn(tween(180)) + slideInHorizontally(spring(.82f, 340f)) { it / 4 * d }) togetherWith (fadeOut(tween(110)) + slideOutHorizontally(tween(160)) { -it / 6 * d }) }, label = "page") { p ->
            Column(Modifier.fillMaxSize().statusBarsPadding().verticalScroll(rememberScrollState()).imePadding().padding(horizontal = 16.dp).widthIn(max = 640.dp), Arrangement.spacedBy(12.dp)) { Spacer(Modifier.height(6.dp)); when (p) { "drop" -> DropPage(shared, words, sent); "me" -> MePage(); else -> HomePage(go) }; Spacer(Modifier.navigationBarsPadding().height(84.dp)) } }
        Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(tones.bar).navigationBarsPadding(), horizontalAlignment = Alignment.CenterHorizontally) { Box(Modifier.fillMaxWidth().height(1.dp).background(tones.edge)); Row(Modifier.widthIn(max = 480.dp).fillMaxWidth()) { for ((p, s, n) in TABS) { val on = p == page; val z by animateFloatAsState(if (on) 1f else .94f, spring(.45f, 420f), label = "z"); val c by animateColorAsState(if (on) PINK else tones.dim, label = "c"); val name = if (p == "home") t("Home") else n
            Column(Modifier.weight(1f).press(what = name, deep = .9f) { go(p) }.padding(top = 9.dp, bottom = 8.dp), Arrangement.spacedBy(3.dp), Alignment.CenterHorizontally) { Sym(if (on) "$s.fill" else s, 25.dp, c, Modifier.graphicsLayer { scaleX = z; scaleY = z }); Txt(name, 11f, 500, c, lines = 1) } } } }
    } }
private val TABS = listOf(Triple("home", "house", "Home"), Triple("drop", "flower-lotus", "PetalDrop"), Triple("me", "user-circle", "astraID"))
/** (written out, so that pick.py takes them along) */
@Suppress("unused") private val SIGNS = listOf("house.fill", "flower-lotus.fill", "user-circle.fill")
/** The name of a page, as large as there is room. */
@Composable private fun Title(s: String, sub: String = "") = Column(Modifier.padding(start = 4.dp, top = 14.dp, bottom = 2.dp), Arrangement.spacedBy(4.dp)) { Txt(s, 31f, 700); if (sub.isNotEmpty()) Txt(sub, 14.5f, color = tones.dim) }
@Composable private fun Head(s: String) = Txt(s, 13f, 600, tones.dim, m = Modifier.padding(start = 16.dp, top = 8.dp, bottom = 0.dp))
/** What is said with a button under it. */
@Composable private fun Ask(title: String, text: String, yes: String, main: Boolean = true, act: () -> Unit) = Card { Txt(title, 16f, 600); Spacer(Modifier.height(3.dp)); Txt(text, 13.5f, color = tones.dim); Spacer(Modifier.height(13.dp)); Btn(yes, main = main, act = act) }

@SuppressLint("BatteryLife") @Composable private fun HomePage(go: (String) -> Unit) { val c = LocalContext.current; var look by remember { mutableIntStateOf(0) }; var sms by remember { mutableStateOf(false) }; LaunchedEffect(look) { sms = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) { Texts.can() } }; val pcs = Hub.own.filter { it.kind == "computer" }
    // (what was allowed is only known when one is back)
    val owner = androidx.lifecycle.compose.LocalLifecycleOwner.current; DisposableEffect(owner) { val o = androidx.lifecycle.LifecycleEventObserver { _, e -> if (e == androidx.lifecycle.Lifecycle.Event.ON_RESUME) look++ }; owner.lifecycle.addObserver(o); onDispose { owner.lifecycle.removeObserver(o) } }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { r -> look++; Calls.start(); Photos.start(); Contacts.sync(); Phone.hi(true); if (r.isNotEmpty() && r.values.none { it }) runCatching { c.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", c.packageName, null))) } }
    Title("MyAstra")
    Hub.news?.let { Update(it) }
    Hub.word?.let { w -> Card { Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) { Tile("megaphone.fill", PINK); Column(Modifier.weight(1f)) { Txt(w.optString("title"), 15.5f, 600); Spacer(Modifier.height(3.dp)); Txt(w.optString("text"), 13.5f, color = tones.dim); if (w.optString("link").startsWith("https://")) { Spacer(Modifier.height(12.dp)); Btn(t("Learn more"), main = false) { web(c, w.optString("link")) } } }; Round("x", t("Close"), 32.dp) { Hub.read() } } } }
    Card { Row(horizontalArrangement = Arrangement.spacedBy(13.dp), verticalAlignment = Alignment.CenterVertically) { Box(Modifier.size(46.dp).clip(RoundedCornerShape(12.dp)).background(tones.field), Alignment.Center) { Sym("laptop.fill", 26.dp, if (pcs.isEmpty()) tones.dim else tones.text) }
        Column(Modifier.weight(1f)) { Txt(if (pcs.isEmpty()) t("No computer connected") else pcs.joinToString(", ") { it.name }, 16.5f, 600, lines = 2); Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) { if (Hub.on && pcs.isNotEmpty()) Box(Modifier.size(7.dp).clip(CircleShape).background(GREEN)); Txt(if (!Hub.on) t("Connecting…") else if (pcs.isEmpty()) t("Turn on your astraOS computer and sign in with the same astraID.") else t("Connected"), 13.5f, color = tones.dim) } } }
        if (pcs.isNotEmpty()) { Spacer(Modifier.height(14.dp)); Btn(t("Send files"), "paper-plane-tilt.fill", m = Modifier.fillMaxWidth()) { go("drop") }; Spacer(Modifier.height(9.dp)); Btn(t("Control the computer"), "cursor-click.fill", main = false, m = Modifier.fillMaxWidth()) { go("hand") } } }
    key(look) {
        if (Build.VERSION.SDK_INT >= 33 && !may(Manifest.permission.POST_NOTIFICATIONS)) Ask(t("Allow notifications"), t("See who is sending you a file, even when the app is closed."), t("Allow")) { ask.launch(arrayOf(Manifest.permission.POST_NOTIFICATIONS)) }
        Head(t("On your computer"))
        var help by remember { mutableStateOf(false) }
        Card(pad = 0.dp) {
            if (BuildConfig.FULL) { Thing_("bell.fill", RED, t("Notifications"), t("Read, dismiss and answer them on the computer."), Ears.may(), "notes") { help = true; runCatching { c.startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)) } }; Rule() }
            Thing_("phone.fill", GREEN, t("Calls"), t("See who is calling, answer or decline from the computer."), Calls.may(), "calls") { ask.launch(Calls.NEEDS + Contacts.NEEDS) }; Rule()
            Thing_("address-book.fill", Color(0xffef9330), t("Contacts"), t("The same contacts on phone and computer."), Contacts.may(), "contacts") { ask.launch(Contacts.NEEDS) }; Rule()
            if (sms) { Thing_("chat-circle.fill", Color(0xff2f97ff), t("Text messages"), t("Read and write the SMS of this phone in MeChat on the computer."), true, "sms") {}; Rule() }
            Thing_("images-square.fill", Color(0xff7f63e8), t("Photos"), t("Your photos and videos appear in Photos on the computer. They are not stored on our servers."), Photos.may(), "photos") { ask.launch(Photos.NEEDS) }; Rule()
            Thing_("screencast.fill", Color(0xff3b82ec), t("Phone screen"), t("View this screen in a window. Android asks every time."), true, "screen") {}
            if (Tape.can) { Rule(); Thing_("speaker-high.fill", Color(0xffe0457b), t("Sound of the phone"), t("Hear on the computer what this phone plays. Android asks every time; the microphone is not used."), may(Manifest.permission.RECORD_AUDIO), "sound") { ask.launch(arrayOf(Manifest.permission.RECORD_AUDIO)) } }
            if (BuildConfig.FULL) { Rule(); Thing_("cursor-click.fill", Color(0xff22a9a6), t("Remote control"), t("Use the computer’s mouse and keyboard on this screen. MyAstra does not read its contents."), Touch.here != null, null) { help = true; runCatching { c.startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) } } }
        }
        if (!BuildConfig.FULL) Ask(t("Notifications and remote control"), t("Android does not allow these for apps installed from a browser. The full version of MyAstra includes them and is installed from a computer with a cable."), t("Learn more"), false) { web(c, BuildConfig.BASE + "/phone#cable") }
        AnimatedVisibility(help && (Touch.here == null || !Ears.may())) { Ask(t("“Restricted setting” message?"), t("Android shows it for apps from outside its store. Open App info, tap the three dots at the top and choose “Allow restricted settings”, then try again."), t("App info"), false) { runCatching { c.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", c.packageName, null))) } } }
        if (!c.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(c.packageName)) Ask(t("Stay connected"), t("Android pauses apps in the background. Without this permission, calls and notifications may arrive late."), t("Allow")) { runCatching { c.startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.fromParts("package", c.packageName, null))) } }
    } }
/** One thing the phone does for the computer: allowed or not, wanted or not. */
@Composable private fun Thing_(sym: String, color: Color, name: String, what: String, may: Boolean, flag: String?, allow: () -> Unit) { var on by remember { mutableStateOf(flag == null || Hub.flag(flag)) }
    Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 11.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) { Tile(sym, color)
        Column(Modifier.weight(1f), Arrangement.spacedBy(1.dp)) { Txt(name, 15f, 500); Txt(what, 12.5f, color = tones.dim) }
        if (!may) Box(Modifier.press(what = t("Allow {}", name), act = allow).clip(CircleShape).background(tones.field).padding(horizontal = 14.dp, vertical = 7.dp)) { Txt(t("Allow"), 13f, 600, PINK) } else if (flag == null) Sym("check-circle.fill", 25.dp, GREEN) else Toggle(on, name) { on = it; Hub.flag(flag, it) { Contacts.sync() } } } }
@Composable private fun Update(u: Hub.Update) { val c = LocalContext.current; var part by remember { mutableFloatStateOf(-1f) }; var wrong by remember { mutableStateOf("") }
    Card { Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) { Tile("arrow-circle-down.fill", GREEN); Column(Modifier.weight(1f)) { Txt(t("MyAstra {} is available", u.version), 15.5f, 600); Txt(if (part < 0) bytes(u.size) else "${(part * 100).toInt()} %", 13f, color = tones.dim) }
        Btn(t("Update"), on = part < 0) { part = 0f; wrong = ""; Hub.work.execute { try { val d = File(c.cacheDir, "update").apply { deleteRecursively(); mkdirs() }; val f = File(d, "MyAstra.apk"); Net.save("/api/tools/" + u.file, f) { n, all -> if (all > 0) Hub.ui { part = n.toFloat() / all } }
            c.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(androidx.core.content.FileProvider.getUriForFile(c, c.packageName + ".files", f), "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (e: Exception) { Log.w("update", e); Hub.ui { wrong = e.message ?: "" } }; Hub.ui { part = -1f } } } }; Problem(wrong) } }

// ---- PetalDrop
@Composable private fun DropPage(shared: List<Thing>, words: String, sent: () -> Unit) { val c = LocalContext.current; var what by remember(shared) { mutableStateOf(shared) }; var text by remember(words) { mutableStateOf(words) }; var write by remember(words) { mutableStateOf(words.isNotEmpty()) }; var to by remember { mutableStateOf<Peer?>(null) }
    fun send(p: Peer, l: List<Thing>, s: String) { Hub.send(p, l, s); what = emptyList(); text = ""; write = false; to = null; sent() }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { l -> val got = l.mapNotNull { thing(c, it) }; if (got.isNotEmpty()) { val p = to; if (p != null) send(p, got, "") else what = got }; to = null }
    fun touch(p: Peer) { if (what.isNotEmpty() || write && text.isNotBlank()) send(p, what, if (what.isEmpty()) text else "") else { to = p; pick.launch(arrayOf("*/*")) } }
    Title("PetalDrop", if (what.isEmpty()) t("Tap a device to send files or text.") else t("Choose a device."))
    AnimatedVisibility(what.isNotEmpty()) { Card { Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) { Sym("files.fill", 30.dp, PINK); Column(Modifier.weight(1f)) { Txt(if (what.size == 1) what[0].name else t("{} files", what.size), 15f, 600, lines = 1); Txt(bytes(what.sumOf { it.size }), 13f, color = tones.dim) }; Round("x", t("Remove"), 38.dp) { what = emptyList(); sent() } } } }
    AnimatedVisibility(write) { Card { Field(text, t("A text or a link"), lines = 3) { text = it } } }
    Card { val all = Hub.own + Hub.near.filter { n -> Hub.own.none { it.name == n.name && it.kind == n.kind } }
        if (all.isEmpty()) Column(Modifier.fillMaxWidth().padding(vertical = 26.dp), Arrangement.spacedBy(10.dp), Alignment.CenterHorizontally) { val z by rememberInfiniteTransition("look").animateFloat(.92f, 1.08f, infiniteRepeatable(tween(1500), RepeatMode.Reverse), "z"); Sym("flower-lotus.fill", 52.dp, PINK, Modifier.graphicsLayer { scaleX = z; scaleY = z }); Txt(t("Looking for devices…"), 16f, 600); Txt(t("Open PetalDrop on another device on the same network, or visit {} in its browser.", "petal." + BuildConfig.BASE.substringAfter("://")), 13.5f, color = tones.dim, align = TextAlign.Center) }
        else for (row in all.chunked(3)) Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), Arrangement.SpaceEvenly) { for (p in row) Column(Modifier.press(what = t("Send to {}", p.name)) { touch(p) }.width(98.dp), Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally) { Box(Modifier.size(64.dp).clip(CircleShape).background(if (p.own) PINK else Color(0xff7f63e8)), Alignment.Center) { Sym(when (p.kind) { "phone" -> "device-mobile.fill"; "tablet" -> "device-tablet.fill"; else -> "laptop.fill" }, 30.dp, Color.White) }; Txt(p.name, 13f, 500, align = TextAlign.Center, lines = 2); if (p.own) Txt(t("Your device"), 11.5f, color = tones.dim) } } }
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { Btn(t("Files"), "folder-open", main = false) { to = null; pick.launch(arrayOf("*/*")) }; Btn(if (write) t("Remove text") else t("Text"), "text-t", main = false) { write = !write } }
    val l = Hub.drops.values.filter { it.go != Go.RING || it.mine }.reversed(); if (l.isNotEmpty()) { Head(t("Transfers")); for (s in l) key(s.x) { Moving(s) } } }
@Composable private fun Moving(s: Seen) { val c = LocalContext.current; val p by animateFloatAsState(s.part, spring(1f, 200f), label = "p")
    Card { Row(horizontalArrangement = Arrangement.spacedBy(13.dp), verticalAlignment = Alignment.CenterVertically) { Sym(when { s.go == Go.DONE -> "check-circle.fill"; s.go.over -> "x-circle.fill"; s.mine -> "arrow-circle-up.fill"; else -> "arrow-circle-down.fill" }, 32.dp, if (s.go == Go.DONE) GREEN else if (s.go.over) tones.dim else PINK)
        Column(Modifier.weight(1f)) { Txt(Shade.say(s), 15f, 600, lines = 1); Txt(when (s.go) { Go.RING -> t("Waiting for {}…", s.who.name); Go.ASKED -> if (s.mine) t("Waiting for {} to accept. Code: {}", s.who.name, s.digits) else t("From {}", s.who.name); Go.MOVING -> bytes(s.rate) + "/s"; Go.DONE -> if (s.mine) t("Sent to {}", s.who.name) else t("From {}", s.who.name); Go.NO -> t("Declined"); Go.STOP -> t("Stopped"); Go.AWAY -> t("The other device disconnected"); Go.BAD -> t("The file could not be verified and was deleted") }, 13f, color = tones.dim) }
        if (!s.go.over) Round("x", t("Stop"), 38.dp) { Hub.stop(s) } else if (s.go == Go.DONE && s.got.isNotEmpty()) Round("arrow-square-out", t("Open"), 38.dp) { runCatching { c.startActivity(if (s.got.size == 1) Intent(Intent.ACTION_VIEW).setDataAndType(s.got[0], s.things[0].type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION) else Intent(android.app.DownloadManager.ACTION_VIEW_DOWNLOADS)) } } else if (s.go == Go.DONE && !s.mine && s.things.isEmpty()) Round("copy", t("Copy"), 38.dp) { copy(c, s.text) } }
        if (s.go == Go.MOVING) { Spacer(Modifier.height(12.dp)); Box(Modifier.fillMaxWidth().height(5.dp).clip(CircleShape).background(tones.field)) { Box(Modifier.fillMaxWidth(p.coerceIn(0f, 1f)).fillMaxHeight().clip(CircleShape).background(PINK)) } }; if (s.go == Go.DONE && !s.mine && s.text.isNotEmpty()) { Spacer(Modifier.height(10.dp)); Txt(s.text, 14f, lines = 8) } } }
private fun copy(c: Context, s: String) = c.getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(android.content.ClipData.newPlainText("PetalDrop", s))
/** Somebody wants to send us something. */
@Composable private fun Asked() { val s = Hub.drops.values.firstOrNull { !it.mine && it.go == Go.ASKED }; var last by remember { mutableStateOf<Seen?>(null) }; if (s != null) last = s
    AnimatedVisibility(s != null, enter = fadeIn(), exit = fadeOut()) { Box(Modifier.fillMaxSize().background(Color(0x99000000)).pointerIn()) }
    Box(Modifier.fillMaxSize(), Alignment.BottomCenter) { AnimatedVisibility(s != null, enter = slideInVertically(spring(.68f, 260f)) { it }, exit = slideOutVertically(tween(220)) { it }) { last?.let { l -> Column(Modifier.padding(14.dp).navigationBarsPadding().widthIn(max = 480.dp).fillMaxWidth().clip(RoundedCornerShape(26.dp)).background(if (tones.dark) Color(0xff29292d) else Color.White).padding(22.dp), Arrangement.spacedBy(10.dp), Alignment.CenterHorizontally) {
        Box(Modifier.size(64.dp).clip(CircleShape).background(PINK), Alignment.Center) { Sym(if (l.who.kind == "phone") "device-mobile.fill" else "laptop.fill", 31.dp, Color.White) }; Txt(t("{} wants to share with you", l.who.name), 20f, 700, align = TextAlign.Center); Txt(Shade.say(l), 14.5f, color = tones.dim, align = TextAlign.Center, lines = 2)
        Txt(l.digits, 32f, 600, m = Modifier.padding(top = 4.dp)); Txt(t("Check that the other device shows the same code."), 13f, color = tones.dim, align = TextAlign.Center); Row(Modifier.padding(top = 8.dp), Arrangement.spacedBy(12.dp)) { Btn(t("Decline"), main = false, m = Modifier.weight(1f)) { Hub.no(l) }; Btn(t("Accept"), m = Modifier.weight(1f)) { Hub.yes(l) } } } } } } }
private fun Modifier.pointerIn() = clickable(null, null) {}

// ---- astraID
@Composable private fun MePage() { val c = LocalContext.current; val me = Hub.me ?: return; var name by remember { mutableStateOf(Hub.name()) }; var seen by remember { mutableStateOf(Hub.always) }; var sure by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().padding(top = 18.dp), Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally) { Box(Modifier.size(84.dp).clip(CircleShape).background(PINK), Alignment.Center) { Txt(me.name.take(1).uppercase(), 36f, 600, Color.White) }; Spacer(Modifier.height(4.dp)); Txt(me.name, 24f, 700); Txt(me.mail, 14f, color = tones.dim) }
    Head(t("Name of this phone")); Field(name, Net.model(), last = true) { name = it.take(60); Hub.prefs.edit().apply { if (name.isBlank()) remove("name") else putString("name", name.trim()) }.apply(); Phone.hi() }
    Card { Row(verticalAlignment = Alignment.CenterVertically) { Column(Modifier.weight(1f)) { Txt(t("Visible to nearby devices"), 15f, 500); Txt(t("Devices on the same network can see this phone even when the app is closed. Your own devices always can."), 13f, color = tones.dim) }; Spacer(Modifier.width(12.dp)); Toggle(seen, t("Visible to nearby devices")) { seen = it; Hub.flag("seen", it) { Hub.look(true) } } } }
    Card(pad = 0.dp) { Link_("user-gear", t("Manage your astraID")) { web(c, Net.site("id")) }; Rule(48.dp); Link_("music-notes", "Astra Music") { web(c, Net.site("music")) }; Rule(48.dp); Link_("storefront", "Market") { web(c, Net.site("market")) }; Rule(48.dp); Link_("shield-check", t("Terms and licences")) { web(c, BuildConfig.BASE + "/terms") } }
    Btn(if (sure) t("Confirm sign out") else t("Sign out"), "sign-out", main = false, m = Modifier.fillMaxWidth()) { if (sure) Hub.leave() else sure = true }; if (sure) Txt(t("Contacts synced from your account are removed from this phone. They stay in your account."), 13f, color = tones.dim)
    Txt("MyAstra " + BuildConfig.VERSION_NAME, 12.5f, color = tones.dim, align = TextAlign.Center, m = Modifier.fillMaxWidth().padding(top = 6.dp)) }
@Composable private fun Link_(sym: String, s: String, act: () -> Unit) = Row(Modifier.press(act = act).fillMaxWidth().padding(horizontal = 14.dp, vertical = 13.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) { Sym(sym, 22.dp, tones.dim); Txt(s, 15f, 400, m = Modifier.weight(1f)); Sym("caret-right", 16.dp, tones.dim) }
