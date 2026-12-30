package it.astraos.mechat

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
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import org.json.JSONObject
import java.io.File

class Main : ComponentActivity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); enableEdgeToEdge(); if (b == null) take(intent)
        setContent { CompositionLocalProvider(LocalTones provides Tones(isSystemInDarkTheme())) { Box(Modifier.fillMaxSize().background(tones.back)) { if (!Hub.ready) Unit else if (Hub.on || Sms.on) Inside() else if (!Hub.signed) Welcome() else Begin(); Remark() } } } }
    override fun onNewIntent(i: Intent) { super.onNewIntent(i); setIntent(i); take(i) }
    /** A notification was tapped, or another app shares something with us. */
    @Suppress("DEPRECATION") private fun take(i: Intent) { i.getStringExtra("chat")?.let { if (i.action == "it.astraos.mechat.GO") { Hub.ui { Hub.page = "" }; Hub.go(it) }; return }
        // "write to this number": what is to be said is only laid into the field
        if (i.action == Intent.ACTION_SENDTO || i.action == Intent.ACTION_VIEW) { val d = i.data?.schemeSpecificPart.orEmpty().trimStart('/'); val to = d.substringBefore('?').split(',', ';').map { it.trim() }.filter { n -> n.any { it.isDigit() } }.take(20); val body = (i.getStringExtra("sms_body") ?: i.getStringExtra(Intent.EXTRA_TEXT) ?: d.substringAfter("body=", "").substringBefore('&')).take(10_000)
            Hub.work.execute { Hub.settle(); Sms.look(); if (to.isEmpty()) { Hub.ui { Hub.page = "new" }; return@execute }; runCatching { Sms.begin(to) }.onSuccess { c -> Hub.ui { Hub.page = ""; Hub.go(c) { k -> if (body.isNotEmpty() && k.writer.text.isEmpty()) k.writer.edit { append(body) } } } }.onFailure { Hub.oops(Oops("MeChat may not write to the messages of this phone")) } }; return }
        val l = when (i.action) { Intent.ACTION_SEND -> listOfNotNull(i.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)); Intent.ACTION_SEND_MULTIPLE -> i.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty(); else -> return }.filter { it.scheme == "content" && it.authority?.startsWith(packageName) != true }.take(10)
        // (nobody may make us send what is our own)
        val text = if (l.isEmpty()) i.getStringExtra(Intent.EXTRA_TEXT).orEmpty().take(10_000) else ""; val to = i.getStringExtra(Intent.EXTRA_SHORTCUT_ID); if (l.isEmpty() && text.isEmpty()) return
        Hub.work.execute { val c = l.mapNotNull { bring(it) }; if (c.isEmpty() && text.isEmpty()) return@execute; Hub.ui { if (to != null) { Hub.go(to) { k -> k.clips.addAll(c); if (text.isNotEmpty()) k.writer.edit { append(text) } } } else Hub.given = Hub.Given(c, text) } } }
    override fun onStart() { super.onStart(); Hub.look(true); if (Hub.signed || Sms.on) { Hub.update(); Hub.work.execute { Book.look(); sweep() } } }
    override fun onStop() { super.onStop(); if (!isChangingConfigurations) { Hub.look(false); Player.hold() } }
}

// ---- coming in
@Composable private fun Sign(size: Int) = Box(Modifier.size(size.dp).clip(RoundedCornerShape((size * .3f).dp)).background(Color(0xff07ce22)), Alignment.Center) { Image(painterResource(R.drawable.front), "MeChat", Modifier.size((size * 1.5f).dp).graphicsLayer { scaleX = 1.02f; scaleY = 1.02f }) }
private val SCENE = listOf(false to "Are we still on for tonight? 🍕", true to "Of course! 8 o'clock?", false to "Perfect", true to "🥳")
/** A small conversation that shows what it is about. */
@Composable private fun Scene() { var n by remember { mutableIntStateOf(0) }; LaunchedEffect(Unit) { delay(350); while (n <= SCENE.size) { n++; delay(1150) } }; val said = listOf(t("Are we still on for tonight? 🍕"), t("Of course! 8 o'clock?"), t("Perfect"), "🥳")
    Column(Modifier.fillMaxWidth().height(230.dp).padding(horizontal = 8.dp), Arrangement.spacedBy(5.dp, Alignment.Bottom)) { for ((i, x) in SCENE.withIndex()) AnimatedVisibility(n > i, enter = scaleIn(spring(.55f, 380f), .4f, androidx.compose.ui.graphics.TransformOrigin(if (x.first) 1f else 0f, 1f)) + fadeIn() + expandVertically(spring(.8f, 400f))) { Row(Modifier.fillMaxWidth(), if (x.first) Arrangement.End else Arrangement.Start) { if (signs(said[i]) > 0) Txt(said[i], 50f) else Said(x.first, true) { Txt(said[i], 16f, color = if (x.first) Color.White else tones.text) } } }
        AnimatedVisibility(n in 1 until SCENE.size && !SCENE[n.coerceIn(0, SCENE.size - 1)].first, exit = fadeOut(tween(60)) + shrinkVertically(tween(60))) { Said(false, true) { Box(Modifier.padding(vertical = 6.dp)) { Dots() } } } } }
@Composable fun Said(mine: Boolean, tail: Boolean, look: List<Color> = LOOKS.getValue("green"), m: Modifier = Modifier, inside: @Composable () -> Unit) = Box(m.clip(Bubble(mine, tail)).background(if (mine) Brush.verticalGradient(look) else Brush.verticalGradient(listOf(tones.bubble, tones.bubble))).padding(start = if (mine) 13.dp else (13 + TAIL).dp, end = if (mine) (13 + TAIL).dp else 13.dp, top = 7.dp, bottom = 8.dp)) { inside() }

@Composable private fun Welcome() { val c = LocalContext.current; var form by remember { mutableStateOf(false) }; var mail by remember { mutableStateOf("") }; var word by remember { mutableStateOf("") }; var code by remember { mutableStateOf("") }; var step by remember { mutableStateOf("") }; var busy by remember { mutableStateOf(false) }; var wrong by remember { mutableStateOf("") }
    BackHandler(form) { if (step != "") step = "" else form = false }
    fun go() { if (busy || mail.isBlank() || word.isEmpty()) return; busy = true; wrong = ""; Hub.work.execute { try { Hub.enter(mail.trim(), word, code.trim()); Hub.ui { word = ""; code = "" } } catch (e: Exception) { Hub.warn("enter", e); val s = e.message.orEmpty(); Hub.ui { if (s == "code" || s == "mail") { step = s; code = "" } else wrong = t(s) } } finally { Hub.ui { busy = false } } } }
    Column(Modifier.fillMaxSize().systemBarsPadding().imePadding().verticalScroll(rememberScrollState()).padding(horizontal = 26.dp), Arrangement.Center, Alignment.CenterHorizontally) { Column(Modifier.widthIn(max = 420.dp), Arrangement.spacedBy(13.dp), Alignment.CenterHorizontally) {
        if (!form) { Scene(); Spacer(Modifier.height(26.dp)); Sign(76); Spacer(Modifier.height(2.dp)); Txt(t("Write to your people"), 28f, 700, align = TextAlign.Center); Txt(t("Write to everybody who has an astraID: with photos, voice messages, games and effects."), 15.5f, color = tones.dim, align = TextAlign.Center); Spacer(Modifier.height(10.dp)); Btn(t("Sign in with astraID"), m = Modifier.fillMaxWidth()) { if (Lent.here) Lent.settings() else form = true }; if (!Lent.here) Btn(t("Create an astraID"), main = false, m = Modifier.fillMaxWidth()) { web(c, BuildConfig.BASE.replace("://", "://id.")) } }
        else if (step == "") { Sign(60); Txt(t("Sign in with your astraID"), 24f, 700, align = TextAlign.Center); Spacer(Modifier.height(4.dp)); Field(mail, t("Email address"), kind = KeyboardType.Email) { mail = it }; Field(word, t("Password"), secret = true, last = true, done = ::go) { word = it }; Problem(wrong); Btn(if (busy) t("One moment…") else t("Continue"), on = !busy && mail.isNotBlank() && word.isNotEmpty(), m = Modifier.fillMaxWidth(), act = ::go) }
        else { Sign(60); Txt(t("Two-step verification"), 24f, 700); Txt(if (step == "mail") t("Enter the code we sent to {}.", mail.trim()) else t("Enter the code from your authenticator app."), 15f, color = tones.dim, align = TextAlign.Center); Field(code, t("Code"), kind = KeyboardType.Number, last = true, done = ::go) { code = it.take(20) }; Problem(wrong); Btn(if (busy) t("One moment…") else t("Continue"), on = !busy && code.length >= 6, m = Modifier.fillMaxWidth(), act = ::go) }
        Spacer(Modifier.height(20.dp)) } } }
@Composable private fun Problem(s: String) { AnimatedVisibility(s.isNotEmpty()) { Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(13.dp)).background(RED.copy(alpha = .14f)).padding(13.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { Sym("warning-circle.fill", 20.dp, RED); Txt(s, 14f, m = Modifier.weight(1f)) } } }
/** The first time with this account: the keys are made, and how one can be found. */
@Composable private fun Begin() { var found by remember { mutableStateOf(true) }; var busy by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize().systemBarsPadding().verticalScroll(rememberScrollState()).padding(horizontal = 26.dp), Arrangement.Center, Alignment.CenterHorizontally) { Column(Modifier.widthIn(max = 420.dp), Arrangement.spacedBy(16.dp), Alignment.CenterHorizontally) { Sign(76); Txt("MeChat", 28f, 700)
        for ((s, a, b) in listOf(Triple("lock-simple.fill", t("Encrypted from end to end"), t("Nobody in between can read it, not even us.")), Triple("devices", t("On all your devices"), t("Your conversations are wherever your astraID is.")), Triple("sparkle", t("More than words"), t("Photos, voice messages, drawings, polls, games and effects.")))) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) { Box(Modifier.size(42.dp).clip(RoundedCornerShape(12.dp)).background(GREEN.copy(alpha = .14f)), Alignment.Center) { Sym(s, 23.dp, GREEN) }; Column(Modifier.weight(1f)) { Txt(a, 16f, 600); Txt(b, 14f, color = tones.dim) } }
        Row(Modifier.fillMaxWidth().padding(top = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) { Column(Modifier.weight(1f)) { Txt(t("People who know my email address can find me"), 15f, 500); Txt(t("Otherwise only those to whom you give your code."), 13f, color = tones.dim) }; Toggle(found, t("People who know my email address can find me")) { found = it } }
        Btn(if (busy) t("One moment…") else t("Start"), on = !busy, m = Modifier.fillMaxWidth()) { busy = true; Hub.work.execute { runCatching { Hub.begin(found) }.onFailure { Hub.oops(it) }; Hub.ui { busy = false } } } } } }

// ---- inside
@Composable private fun Inside() { val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { Notes.channels() }
    LaunchedEffect(Unit) { if (Build.VERSION.SDK_INT >= 33 && !may(Manifest.permission.POST_NOTIFICATIONS) && !Hub.prefs.getBoolean("asked", false)) { Hub.prefs.edit().putBoolean("asked", true).apply(); ask.launch(Manifest.permission.POST_NOTIFICATIONS) } }
    BoxWithConstraints(Modifier.fillMaxSize()) { val wide = maxWidth >= 720.dp; val k = Hub.talk
        BackHandler(k != null || Hub.page != "") { when { Hub.page != "" -> { Hub.page = ""; Hub.seen() }; k == null -> {}; k.held != null -> k.held = null; k.about -> k.about = false; k.tray != "" -> k.tray = ""; else -> Hub.shut() } }
        if (wide) Row { Box(Modifier.width(350.dp).fillMaxHeight()) { if (Hub.page == "") ChatsPage(true) else PageOf(Hub.page) }; Box(Modifier.width(.7.dp).fillMaxHeight().background(tones.edge)); Box(Modifier.weight(1f).fillMaxHeight()) { if (k != null) key(k) { TalkPage(k, true) } else Nothing("chats-circle", t("Your messages"), t("Choose a conversation, or write to somebody new.")) } }
        else AnimatedContent(if (Hub.page != "") Hub.page else k ?: "", transitionSpec = { val into = targetState != "" ; (if (into) slideInHorizontally(spring(.95f, 420f)) { it } else slideInHorizontally(spring(1f, 420f)) { -it / 4 } + fadeIn(initialAlpha = .6f)) togetherWith (if (into) slideOutHorizontally(spring(1f, 420f)) { -it / 4 } + fadeOut(targetAlpha = .5f) else slideOutHorizontally(spring(1f, 420f)) { it }) using null }, contentKey = { if (it is Talk) it.id else it }, label = "page") { p -> Box(Modifier.fillMaxSize().zIndexOf(p != "").background(tones.back)) { when (p) { "" -> ChatsPage(false); is Talk -> TalkPage(p, false); else -> PageOf(p as String) } } }
        Hub.given?.let { GiveSheet(it) }; Hub.large?.let { (m, i) -> Large(m, i) }
    } }
private fun Modifier.zIndexOf(up: Boolean) = if (up) this.then(Modifier.shadow(12.dp)) else this
@Composable private fun PageOf(p: String) { when (p) { "new" -> NewPage(); "me" -> MePage(); "asked", "away" -> DrawerPage(p); "no" -> NoPage(); "in" -> { LaunchedEffect(Hub.on) { if (Hub.on) Hub.page = "" }; if (!Hub.signed) Welcome() else if (!Hub.on) Begin() } } }
@Composable fun Nothing(sym: String, title: String, text: String) = Column(Modifier.fillMaxSize().padding(40.dp), Arrangement.spacedBy(8.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) { Sym(sym, 58.dp, tones.faint); Spacer(Modifier.height(4.dp)); Txt(title, 19f, 600, align = TextAlign.Center); if (text.isNotEmpty()) Txt(text, 15f, color = tones.dim, align = TextAlign.Center) }

/** A line that goes away by itself. */
@Composable private fun BoxScope.Remark() { val r = Hub.remark; LaunchedEffect(r) { if (r != null) { delay(3600); Hub.remark = null } }; var last by remember { mutableStateOf(r) }; if (r != null) last = r
    AnimatedVisibility(r != null, Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = 8.dp, start = 20.dp, end = 20.dp), enter = slideInVertically(spring(.7f, 380f)) { -it * 2 } + fadeIn(), exit = slideOutVertically { -it * 2 } + fadeOut()) { last?.let { (s, bad) -> Row(Modifier.widthIn(max = 440.dp).shadow(14.dp, RoundedCornerShape(17.dp)).clip(RoundedCornerShape(17.dp)).background(if (tones.dark) Color(0xff2c2c30) else Color.White).padding(horizontal = 17.dp, vertical = 12.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { Sym(if (bad) "warning.fill" else "check-circle.fill", 19.dp, if (bad) ORANGE else GREEN); Txt(s, 14.5f, 500, lines = 3) } } } }

/** What has to be allowed so that messages arrive also when the phone rests. */
/** May MeChat go on while the phone rests? Without that messages come late. */
fun free(c: Context) = c.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(c.packageName)
@SuppressLint("BatteryLife") fun setFree(c: Context) = go(c, Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.fromParts("package", c.packageName, null)))
@Composable fun Hints() { val c = LocalContext.current; var look by remember { mutableIntStateOf(0) }; val owner = androidx.lifecycle.compose.LocalLifecycleOwner.current; DisposableEffect(owner) { val o = androidx.lifecycle.LifecycleEventObserver { _, e -> if (e == androidx.lifecycle.Lifecycle.Event.ON_RESUME) look++ }; owner.lifecycle.addObserver(o); onDispose { owner.lifecycle.removeObserver(o) } }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> look++; if (!ok) go(c, Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, c.packageName)) }
    key(look, Hub.on, Hub.signed) { val u = Hub.news; val quiet = Build.VERSION.SDK_INT >= 33 && !may(Manifest.permission.POST_NOTIFICATIONS); val tired = !free(c) && !Hub.prefs.getBoolean("hint battery", false)
        if (u != null) Updating(u) else if (quiet && !Hub.prefs.getBoolean("hint notes", false)) Hint("bell-ringing.fill", t("Allow notifications"), t("So that you hear when somebody writes to you."), t("Allow"), { ask.launch(Manifest.permission.POST_NOTIFICATIONS) }) { Hub.prefs.edit().putBoolean("hint notes", true).apply(); look++ }
        else if (!Hub.on && Hub.ready && !Hub.prefs.getBoolean("hint in", false)) Hint("chats-circle.fill", t("More than text messages"), t("With an astraID you also write to people who have MeChat: encrypted, with games and effects."), if (Hub.signed) t("Start") else t("Sign in with astraID"), { Hub.page = "in" }) { Hub.prefs.edit().putBoolean("hint in", true).apply(); look++ }
        else if (tired && Hub.on) Hint("lightning.fill", t("Messages at once"), t("Let MeChat stay connected when the phone rests. Your messages go through no other company, so nobody else can wake it."), t("Allow"), { setFree(c) }) { Hub.prefs.edit().putBoolean("hint battery", true).apply(); look++ } } }
@Composable private fun Hint(sym: String, title: String, text: String, yes: String, act: () -> Unit, away: () -> Unit) = Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 6.dp).clip(RoundedCornerShape(18.dp)).background(tones.field).padding(14.dp), Arrangement.spacedBy(12.dp)) { Tile(sym, GREEN, 36.dp); Column(Modifier.weight(1f)) { Txt(title, 15f, 600); Txt(text, 13f, color = tones.dim); Box(Modifier.press(act = act).padding(top = 8.dp, bottom = 2.dp)) { Txt(yes, 14.5f, 600, GREEN) } }; Box(Modifier.press(what = t("Close"), act = away).padding(4.dp)) { Sym("x", 16.dp, tones.dim) } }
@Composable private fun Updating(u: Hub.Update) { val c = LocalContext.current; var busy by remember { mutableStateOf(false) }
    Hint("arrow-circle-down.fill", t("MeChat {} is here", u.version), bytes(u.size), if (busy) t("One moment…") else t("Update"), { if (!busy) { busy = true; Hub.work.execute { runCatching { val f = File(c.cacheDir, "update/" + File(u.file).name).apply { parentFile!!.mkdirs() }; if (f.length() != u.size) Hub.ask("save", obj("path" to "/api/tools/${u.file}", "to" to f.path)); Hub.ui { go(c, Intent(Intent.ACTION_VIEW).setDataAndType(uri(f), "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)) } }.onFailure { Hub.oops(it) }; Hub.ui { busy = false } } } }) { Hub.news = null } }
