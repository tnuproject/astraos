package it.astraos.mechat

import android.content.ClipData
import android.content.ClipboardManager
import android.os.Build
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.*
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.IntOffset
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.io.File
import kotlin.math.*

val TAPS = listOf("❤️", "👍", "👎", "😂", "‼️", "❓")
/** A conversation: what was said, and what one is about to say. */
@Composable fun TalkPage(k: Talk, wide: Boolean) { val r = k.room; val go = rememberCoroutineScope(); val keys = LocalSoftwareKeyboardController.current; val c = LocalContext.current; val pull = remember(k) { Animatable(0f) }; val t = tones; val soft by animateDpAsState(if (k.held != null) 18.dp else 0.dp, tween(220), label = "blur")
    DisposableEffect(k) { Hub.scroll = { i -> go.launch { if (i == 0) k.list.animateScrollToItem(0) else k.list.animateScrollToItem(i + 1, -(k.list.layoutInfo.viewportSize.height / 3)) } }; onDispose { Hub.scroll = null } }
    LaunchedEffect(k.lit) { if (k.lit != "") { delay(1700); k.lit = "" } }; LaunchedEffect(k) { snapshotFlow { k.below }.collect { if (it) k.fresh = 0 } }
    LaunchedEffect(k) { snapshotFlow { val i = k.list.layoutInfo; (i.visibleItemsInfo.lastOrNull()?.index ?: 0) > i.totalItemsCount - 14 }.collect { if (it) Hub.older() } }
    Box(Modifier.fillMaxSize().background(t.back)) {
        Box(Modifier.fillMaxSize().then(if (soft > 0.dp && Build.VERSION.SDK_INT >= 31) Modifier.blur(soft) else Modifier)) { val b = BACKS[r.own.s("back")]; if (b != null) Box(Modifier.fillMaxSize().background(Brush.verticalGradient(if (t.dark) b.drop(2) else b.take(2))))
            Column(Modifier.fillMaxSize().imePadding()) { Top(k, wide)
                BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) { val most = min(maxWidth.value * .76f, 430f).dp; val l = k.msgs; val n = l.size
                    LazyColumn(Modifier.fillMaxSize(), k.list, reverseLayout = true, contentPadding = PaddingValues(top = 12.dp, bottom = 6.dp)) {
                        item("end") { Column(Modifier.fillMaxWidth()) { End(k, most) } }
                        itemsIndexed(l.asReversed(), { _, m -> m.id }, { _, m -> m.t }) { i, m -> val at = n - 1 - i; Box(Modifier.animateItem(fadeInSpec = null, fadeOutSpec = tween(160), placementSpec = spring(.9f, 420f))) { Said_(k, m, l.getOrNull(at - 1), l.getOrNull(at + 1), most, pull) } }
                        item("top") { if (k.more) Box(Modifier.fillMaxWidth().padding(14.dp), Alignment.Center) { Ring() } else Column(Modifier.fillMaxWidth().padding(horizontal = 40.dp, vertical = 26.dp), Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally) { RoomFace(r, 84.dp); Txt(title(r), 20f, 700, align = TextAlign.Center); Spacer(Modifier.height(2.dp)); Sym(if (r.sms) "info.fill" else "lock-simple.fill", 14.dp, t.dim); Txt(if (r.sms) t("Text messages (SMS) go through the network of your phone. They are not encrypted from end to end.") else t("Only the people here can read what you write."), 13f, color = t.dim, align = TextAlign.Center) } }
                    }
                    if (n == 0 && Hub.writing(k.id).isEmpty()) Unit
                    androidx.compose.animation.AnimatedVisibility(k.fresh > 0 || k.cut || k.list.firstVisibleItemIndex > 6, Modifier.align(Alignment.BottomEnd).padding(14.dp), enter = scaleIn(spring(.6f, 500f)) + fadeIn(), exit = scaleOut() + fadeOut()) { Box(Modifier.press(what = t("To the end")) { Hub.bottom() }, Alignment.TopCenter) { Box(Modifier.padding(top = 7.dp).shadow(8.dp, CircleShape).size(42.dp).clip(CircleShape).background(if (t.dark) Color(0xff2c2c30) else Color.White), Alignment.Center) { Sym("caret-down.bold", 18.dp, GREEN) }; if (k.fresh > 0) Count(k.fresh) } } }
                Foot(k) }
            k.party?.let { p -> key(p) { Fete(p) { if (k.party === p) k.party = null } } } }
        k.held?.let { h -> key(h) { Hold(k, h) } }
        androidx.compose.animation.AnimatedVisibility(k.about, enter = slideInHorizontally(spring(.95f, 420f)) { it }, exit = slideOutHorizontally(spring(1f, 420f)) { it }) { Box(Modifier.fillMaxSize().background(t.under).clickable(remember { MutableInteractionSource() }, null) {}) { AboutPage(k) } }
        Trays(k) }
    LaunchedEffect(k.held) { if (k.held != null) keys?.hide() } }

@Composable private fun Top(k: Talk, wide: Boolean) { val r = k.room; val w = Hub.writing(k.id)
    Column(Modifier.fillMaxWidth().background(tones.bar).statusBarsPadding()) { Row(Modifier.fillMaxWidth().height(58.dp).padding(start = if (wide) 16.dp else 4.dp, end = 8.dp), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) { if (!wide) { val n = Hub.chats.count { it.unread > 0 && it.id != k.id && !it.mute && it.state != "asked" }; Row(Modifier.press(what = t("Back")) { Hub.shut() }.padding(8.dp), Arrangement.spacedBy(3.dp), Alignment.CenterVertically) { Sym("caret-left.bold", 22.dp, GREEN); if (n > 0) Count(n) } }
        Row(Modifier.weight(1f).press(deep = .98f) { if (r.state != "asked") k.about = true }.padding(vertical = 4.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { RoomFace(r, 40.dp); Column(Modifier.weight(1f)) { Row(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalAlignment = Alignment.CenterVertically) { Txt(title(r), 16.5f, 600, lines = 1, m = Modifier.weight(1f, false)); if (!r.group) Seal(r.other); if (r.mute) Sym("bell-slash.fill", 13.dp, tones.dim) }; val s = if (w.isNotEmpty()) (if (r.group) t("{} is writing…", short(w[0])) else t("is writing…")) else if (r.group) t("{} people", r.people.size) else if (r.sms) Hub.people[r.other]?.v?.let { if (it.optBoolean("known")) t("Text message") + " · " + Sms.number(it.s("tel")) else t("Text message") }.orEmpty() else if (!Hub.line) t("Connecting…") else t("Details"); Txt(s, 13f, color = if (w.isNotEmpty()) GREEN else tones.dim, lines = 1) } }
        if (k.later.isNotEmpty()) Sym("clock", 20.dp, tones.dim) }; Box(Modifier.fillMaxWidth().height(.7.dp).background(tones.edge)) } }

/** What stands below the last message: who writes, and what goes out later. */
@Composable private fun End(k: Talk, most: Dp) { val w = Hub.writing(k.id)
    AnimatedVisibility(w.isNotEmpty(), enter = expandVertically(spring(.8f, 420f)) + scaleIn(spring(.6f, 420f), .3f, TransformOrigin(0f, 1f)) + fadeIn(), exit = shrinkVertically(tween(140)) + fadeOut(tween(90))) { Row(Modifier.padding(start = 10.dp, top = 6.dp), Arrangement.spacedBy(6.dp), Alignment.Bottom) { if (k.room.group) w.firstOrNull()?.let { Face(it, 28.dp) }; Said(false, true) { Box(Modifier.padding(vertical = 7.dp)) { Dots() } } } }
    for (m in k.later) Column(Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 5.dp), horizontalAlignment = Alignment.End) { Box(Modifier.graphicsLayer { alpha = .62f }) { Body(k, m, true, most) }; Row(Modifier.padding(end = 8.dp, top = 3.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) { Sym("clock", 13.dp, tones.dim); Txt(t("Goes out {}", fullTime(m.v.optLong("at"))), 12.5f, color = tones.dim); Box(Modifier.press { val b = org.json.JSONObject(m.v.toString()); for (x in listOf("id", "chat", "at", "who", "mine")) b.remove(x); k.later = k.later.filter { it.id != m.id }; Hub.order("chat.drop", obj("chat" to k.id, "id" to m.id)) { Hub.send(k.id, b) } }) { Txt(t("Send Now"), 13f, 600, GREEN) }; Box(Modifier.press { k.later = k.later.filter { it.id != m.id }; Hub.order("chat.drop", obj("chat" to k.id, "id" to m.id)) }) { Txt(t("Delete"), 13f, 600, RED) } } } }

/** One message with everything around it: the day, who, what it answers, the reactions, and how far it came. */
@OptIn(ExperimentalFoundationApi::class) @Composable private fun Said_(k: Talk, m: Msg, p: Msg?, n: Msg?, most: Dp, pull: Animatable<Float, AnimationVector1D>) { val r = k.room; val day = p == null || m.time - p.time > 3600 || !same(m.time, p.time); val first = day || p!!.who != m.who || p.quiet; val last = n == null || n.who != m.who || n.quiet || n.time - m.time > 3600 || !same(m.time, n.time); val mine = m.mine; val dim = tones.dim; val dens = LocalDensity.current.density
    Column(Modifier.fillMaxWidth()) {
        if (k.mark == m.id && k.marks > 0) Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { Box(Modifier.weight(1f).height(1.dp).background(GREEN.copy(alpha = .4f))); Txt(if (k.marks == 1) t("One new message") else t("{} new messages", k.marks), 13f, 600, GREEN); Box(Modifier.weight(1f).height(1.dp).background(GREEN.copy(alpha = .4f))) }
        if (day) Txt(dayText(m.time) + " " + clock(m.time), 12f, 600, dim, TextAlign.Center, m = Modifier.fillMaxWidth().padding(top = 16.dp, bottom = 6.dp))
        if (m.quiet) { Txt(gist(m).second, 13f, color = dim, align = TextAlign.Center, m = Modifier.fillMaxWidth().padding(horizontal = 40.dp, vertical = 5.dp)); return@Column }
        if (first && !mine && r.group) Txt(nameOf(m.who), 12.5f, 500, dim, m = Modifier.padding(start = 56.dp, top = 6.dp, bottom = 2.dp)) else Spacer(Modifier.height(if (first) 7.dp else 2.dp))
        val go = rememberCoroutineScope(); val buzz = LocalHapticFeedback.current; val off = remember { Animatable(0f) }; val lim = 64 * dens; val far = 74 * dens; var box by remember { mutableStateOf(Rect.Zero) }; val now by rememberUpdatedState(m); val can = r.full
        Box(Modifier.fillMaxWidth().pointerInput(m.id, can) { detectHorizontalDragGestures(onDragEnd = { if (off.value >= lim && can && now.seq > 0) { k.edit = null; k.reply = now }; go.launch { off.animateTo(0f, spring(.7f, 420f)) }; go.launch { pull.animateTo(0f, spring(.85f, 420f)) } }, onDragCancel = { go.launch { off.animateTo(0f) }; go.launch { pull.animateTo(0f) } }) { ch, d -> ch.consume(); if (d > 0 && pull.value <= 0f || off.value > 0) { val was = off.value; val v = (was + d * if (was > lim) .25f else .8f).coerceIn(0f, lim * 1.5f); if (was < lim && v >= lim && can) buzz.performHapticFeedback(HapticFeedbackType.LongPress); go.launch { off.snapTo(v) } } else go.launch { pull.snapTo((pull.value - d).coerceIn(0f, far)) } } }) {
            if (off.value > 4) Box(Modifier.align(Alignment.CenterStart).padding(start = 8.dp).graphicsLayer { val z = (off.value / lim).coerceIn(0f, 1f); alpha = z; scaleX = .5f + z / 2; scaleY = .5f + z / 2 }.size(32.dp).clip(CircleShape).background(tones.field), Alignment.Center) { Sym("arrow-bend-up-left.bold", 16.dp, dim) }
            Box(Modifier.align(Alignment.CenterEnd).graphicsLayer { translationX = far - pull.value; alpha = pull.value / far }.width(64.dp)) { Txt(clock(m.time), 12f, 500, dim) }
            Column(Modifier.fillMaxWidth().offset { IntOffset((off.value - if (mine) pull.value else 0f).roundToInt(), 0) }.padding(start = 8.dp, end = 8.dp), horizontalAlignment = if (mine) Alignment.End else Alignment.Start) {
                if (m.re.isNotEmpty()) { val o = k.msgs.find { it.id == m.re }; Row(Modifier.padding(start = if (r.group && !mine) 44.dp else 8.dp, end = 8.dp, bottom = 3.dp).widthIn(max = most).press(deep = .98f) { Hub.jump(m.re) }.clip(RoundedCornerShape(15.dp)).border(1.dp, tones.edge, RoundedCornerShape(15.dp)).padding(horizontal = 11.dp, vertical = 6.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) { Sym("arrow-bend-up-left.bold", 12.dp, dim); val g = gist(o); Txt(if (o == null) t("An earlier message") else short(o.who) + ": " + g.second, 13.5f, color = dim, lines = 2) } }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.Bottom) { if (r.group && !mine) Box(Modifier.width(30.dp)) { if (last) Face(m.who, 30.dp) }
                    Box { val lit by animateFloatAsState(if (k.lit == m.id) 1f else 0f, tween(300), label = "lit"); Column(Modifier.padding(top = if (m.reacts.isNotEmpty()) 15.dp else 0.dp).onGloballyPositioned { box = it.boundsInRoot() }.graphicsLayer { val z = 1 + .035f * lit; scaleX = z; scaleY = z; alpha = if (k.held?.m?.id == m.id) 0f else if (m.state == "sending" && m.files.isEmpty()) .78f else 1f }.entered(m, mine)
                            .combinedClickable(remember { MutableInteractionSource() }, null, onLongClick = { buzz.performHapticFeedback(HapticFeedbackType.LongPress); k.held = Held(m, box) }, onDoubleClick = if (can && m.seq > 0) ({ buzz.performHapticFeedback(HapticFeedbackType.LongPress); Hub.react(m, TAPS[0]) }) else null) { if (m.state == "failed") k.held = Held(m, box) }) { Body(k, m, last, most) }
                        if (m.reacts.isNotEmpty()) Reacts(m, Modifier.align(if (mine) Alignment.TopStart else Alignment.TopEnd).offset(x = if (mine) (-10).dp else 10.dp)) }
                    if (m.state == "failed") Box(Modifier.press(what = t("Not delivered")) { k.held = Held(m, box) }.padding(bottom = 6.dp)) { Sym("warning-circle.fill", 22.dp, RED) } }
                val own = remember(k.msgs) { k.msgs.lastOrNull { it.mine && it.real }?.id }; val s = if (m.state == "failed") t("Not delivered") else if (m.id == own) reached(r, m) else ""; val ed = if (m.edited) t("Edited") else ""; val fx = m.effect.isNotEmpty() && m.effect != "ink" && Hub.flag("effects") && m.seq > 0 && last
                if (s.isNotEmpty() || ed.isNotEmpty() || fx && n == null) Row(Modifier.padding(start = if (r.group && !mine) 46.dp else 10.dp, end = 10.dp, top = 3.dp), Arrangement.spacedBy(6.dp), Alignment.CenterVertically) { if (fx && n == null) Row(Modifier.press { replay(k, m) }, Arrangement.spacedBy(4.dp), Alignment.CenterVertically) { Sym("arrows-clockwise.bold", 11.dp, GREEN); Txt(t("Replay"), 12f, 600, GREEN) }; if (ed.isNotEmpty()) Txt(ed, 12f, color = dim); if (s.isNotEmpty()) { Txt(s, 12f, if (m.state == "failed") 600 else 500, if (m.state == "failed") RED else dim); if (r.group && m.seq > 0) { val l = r.people.filter { it.id != Hub.mine && it.seen >= m.seq }; if (l.size in 1..<r.others.size) Row(horizontalArrangement = Arrangement.spacedBy((-5).dp)) { for (x in l.take(6)) Face(x.id, 16.dp) } } } } } } } }
private fun reached(r: Room, m: Msg): String { if (m.state == "sending") { val l = m.files.indices.mapNotNull { Hub.parts[m.id + it] }; return if (l.isEmpty()) t("Sending…") else t("Sending… {}%", (l.average() * 100).roundToInt()) }; if (r.sms) return if (m.state == "delivered") t("Delivered") else t("Sent"); val l = r.people.filter { it.id != Hub.mine }; if (l.isEmpty()) return t("Sent"); return if (l.all { it.seen >= m.seq }) (if (r.group) t("Read by everybody") else t("Read")) else if (l.any { it.seen >= m.seq }) t("Read by") else if (l.all { it.got >= m.seq }) t("Delivered") else t("Sent") }
private val again = mutableStateMapOf<String, Int>()
fun replay(k: Talk, m: Msg) { if (m.effect in Hub.FULL) Hub.fete(k, m) else again[m.id] = (again[m.id] ?: 0) + 1 }
/** How it comes in: every bubble springs up from its corner; some with a bang. */
private fun Modifier.entered(m: Msg, mine: Boolean): Modifier = composed { val n = again[m.id] ?: 0; val fresh = n > 0 || System.currentTimeMillis() - m.born < 900; val a = remember(m.id, n) { Animatable(if (fresh) 0f else 1f) }; val fx = if (Hub.flag("effects")) m.effect else ""
    LaunchedEffect(m.id, n) { if (a.value < 1f) a.animateTo(1f, when (fx) { "slam" -> tween(520, easing = LinearEasing); "loud" -> tween(1100, easing = LinearEasing); "soft" -> tween(1900, easing = LinearEasing); else -> spring(.62f, 380f) }) }
    if (a.value == 1f && !a.isRunning) this else graphicsLayer { val x = a.value; transformOrigin = TransformOrigin(if (mine) 1f else 0f, 1f); when (fx) {
        "slam" -> { val z = if (x < .45f) mix(3.2f, .94f, (x / .45f).pow(2)) else 1 - .06f * cos((x - .45f) / .55f * PI.toFloat() * 2.5f) * (1 - x) / .55f; scaleX = z; scaleY = z; rotationZ = if (x < .45f) (1 - x / .45f) * -9f else 0f; alpha = (x * 5).coerceAtMost(1f) }
        "loud" -> { val z = 1 + .55f * sin(x * PI.toFloat()); scaleX = z; scaleY = z; rotationZ = sin(x * 42f) * 3.2f * sin(x * PI.toFloat()) }
        "soft" -> { val z = if (x < .55f) .52f else mix(.52f, 1f, ((x - .55f) / .45f).let { it * it * (3 - 2 * it) }); scaleX = z; scaleY = z; alpha = (x * 4).coerceAtMost(1f) }
        else -> { val z = mix(.55f, 1f, x); scaleX = z; scaleY = z; alpha = (x * 2.4f).coerceIn(0f, 1f); translationY = (1 - x) * 26 * density } } } }
@Composable private fun Reacts(m: Msg, mod: Modifier) { val l = m.reacts.values.groupingBy { it }.eachCount().entries.sortedByDescending { it.value }; val own = m.reacts[Hub.mine]; var who by remember { mutableStateOf(false) }
    Row(mod.press(what = l.joinToString { it.key }) { who = true }.clip(CircleShape).background(tones.back).padding(2.dp).clip(CircleShape).background(if (own != null) GREEN else tones.bubble).padding(horizontal = 7.dp, vertical = 3.dp), Arrangement.spacedBy(3.dp), Alignment.CenterVertically) { for (x in l.take(4)) key(x.key) { val z = remember { Animatable(.2f) }; LaunchedEffect(Unit) { z.animateTo(1f, spring(.4f, 420f)) }; Txt(x.key, 14f, m = Modifier.graphicsLayer { scaleX = z.value; scaleY = z.value }) }; if (m.reacts.size > 1) Txt("${m.reacts.size}", 12.5f, 600, if (own != null) Color.White else tones.dim) }
    if (who) Sheet({ who = false }) { for ((p, s) in m.reacts) Row(Modifier.fillMaxWidth().then(if (p == Hub.mine) Modifier.press { Hub.react(m, s); who = false } else Modifier).padding(vertical = 7.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) { Face(p, 40.dp); Column(Modifier.weight(1f)) { Txt(nameOf(p), 16f, 500); if (p == Hub.mine) Txt(t("Tap to remove"), 13f, color = tones.dim) }; Txt(s, 25f) } } }

/** What is under the messages: the field, or a question. */
@Composable private fun Foot(k: Talk) { val r = k.room; when (r.state) { "in" -> Write(k)
    "asked" -> Column(Modifier.fillMaxWidth().background(tones.bar).navigationBarsPadding().padding(16.dp), Arrangement.spacedBy(10.dp), Alignment.CenterHorizontally) { var no by remember { mutableStateOf(false) }; Txt(if (r.group) t("{} would like to have you in this group.", nameOf(r.by)) else t("{} would like to write to you.", title(r)), 16f, 600, align = TextAlign.Center); Txt(t("They do not see that you have read this until you accept."), 13.5f, color = tones.dim, align = TextAlign.Center); Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(9.dp)) { Btn(t("Block"), main = false, red = true, m = Modifier.weight(1f)) { no = true }; Btn(t("Delete"), main = false, m = Modifier.weight(1f)) { Hub.turn(k.id, "out") }; Btn(t("Accept"), m = Modifier.weight(1.2f)) { Hub.turn(k.id, "in") } }; if (no) Sheet({ no = false }) { Sure(r, "no") { no = false } } }
    else -> Box(Modifier.fillMaxWidth().background(tones.bar).navigationBarsPadding().padding(18.dp), Alignment.Center) { Txt(t("You are not in this conversation any more"), 14.5f, color = tones.dim, align = TextAlign.Center) } } }

/** A message that one holds: it comes forward, with signs above it and everything that can be done below. */
@Composable private fun Hold(k: Talk, h: Held) { val m = k.find(h.m.id) ?: h.m; val c = LocalContext.current; val a = remember { Animatable(0f) }; val dens = LocalDensity.current; LaunchedEffect(Unit) { a.animateTo(1f, spring(.72f, 420f)) }; var emoji by remember { mutableStateOf(false) }; var gone by remember { mutableStateOf(false) }; val can = k.room.full && m.seq > 0; val close = { k.held = null }; val r = k.room; var origin by remember { mutableStateOf(Offset.Zero) }
    BoxWithConstraints(Modifier.fillMaxSize().onGloballyPositioned { origin = it.positionInRoot() }.background((if (tones.dark) Color.Black else Color.White).copy(alpha = .42f * a.value.coerceIn(0f, 1f) + if (Build.VERSION.SDK_INT < 31) .35f else 0f)).clickable(remember { MutableInteractionSource() }, null) { close() }) { val H = constraints.maxHeight; val most = min(maxWidth.value * .76f, 430f).dp; val b = h.box.translate(-origin.x, -origin.y); val top = WindowInsets.statusBars.getTop(dens) + with(dens) { 70.dp.toPx() }; val foot = WindowInsets.navigationBars.getBottom(dens) + with(dens) { 14.dp.toPx() }; var mh by remember { mutableIntStateOf(0) }
        val shown = min(b.height, H * .42f); val y = b.top.coerceAtMost(H - foot - mh - shown - with(dens) { 10.dp.toPx() }).coerceAtLeast(top); val z = min(1f, shown / b.height.coerceAtLeast(1f)); val x = a.value; val o = TransformOrigin(if (m.mine) 1f else 0f, 0f)
        Box(Modifier.align(if (m.mine) Alignment.TopEnd else Alignment.TopStart).offset { IntOffset(if (m.mine) -(constraints.maxWidth - b.right).roundToInt() else b.left.roundToInt(), mix(b.top, y, x).roundToInt()) }.graphicsLayer { transformOrigin = o; val s = z * (1 + .02f * x); scaleX = s; scaleY = s }) { Body(k, m, true, most) }
        if (can) Row(Modifier.align(if (m.mine) Alignment.TopEnd else Alignment.TopStart).padding(horizontal = 12.dp).offset { IntOffset(0, (y - 62 * density).roundToInt()) }.graphicsLayer { transformOrigin = TransformOrigin(if (m.mine) .9f else .1f, 1f); scaleX = x; scaleY = x; alpha = x.coerceIn(0f, 1f) }.shadow(16.dp, CircleShape).clip(CircleShape).background(if (tones.dark) Color(0xff2a2a2e) else Color.White).padding(5.dp), Arrangement.spacedBy(1.dp), Alignment.CenterVertically) { val own = m.reacts[Hub.mine]; TAPS.forEachIndexed { i, s -> val q = remember { Animatable(0f) }; LaunchedEffect(Unit) { delay(40L * i); q.animateTo(1f, spring(.5f, 420f)) }; Box(Modifier.press(deep = .8f, what = s) { Hub.react(m, s); close() }.size(43.dp).clip(CircleShape).background(if (own == s) GREEN else Color.Transparent), Alignment.Center) { Txt(s, 23f, m = Modifier.graphicsLayer { scaleX = q.value; scaleY = q.value }) } }; Box(Modifier.press(deep = .8f, what = t("Other…")) { emoji = true }.size(43.dp).clip(CircleShape).background(if (own != null && own !in TAPS) GREEN else tones.field), Alignment.Center) { if (own != null && own !in TAPS) Txt(own, 22f) else Sym("smiley", 23.dp, tones.dim) } }
        Column(Modifier.align(if (m.mine) Alignment.TopEnd else Alignment.TopStart).padding(horizontal = 14.dp).offset { IntOffset(0, (y + shown + 12 * density).roundToInt()) }.onSizeChanged { mh = it.height }.graphicsLayer { transformOrigin = o; scaleX = mix(.6f, 1f, x); scaleY = mix(.6f, 1f, x); alpha = x.coerceIn(0f, 1f) }.width(238.dp).shadow(18.dp, RoundedCornerShape(17.dp)).clip(RoundedCornerShape(17.dp)).background(if (tones.dark) Color(0xff2a2a2e) else Color.White)) {
            @Composable fun act(sym: String, name: String, red: Boolean = false, f: () -> Unit) { Row(Modifier.press(deep = .98f) { f() }.fillMaxWidth().heightIn(min = 46.dp).padding(horizontal = 16.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) { Txt(name, 15.5f, color = if (red) RED else tones.text, lines = 1); Sym(sym, 19.dp, if (red) RED else tones.text) }; Box(Modifier.fillMaxWidth().height(.7.dp).background(tones.edge)) }
            if (m.state == "failed") { m.v.s("why").takeIf { it.isNotEmpty() && it != "null" }?.let { Txt(t(it), 13f, color = RED, m = Modifier.padding(16.dp, 10.dp)) }; act("arrows-clockwise", t("Send Again")) { Hub.order("chat.retry", obj("chat" to k.id, "id" to m.id)); close() }; act("trash", t("Delete"), true) { drop(k, m); close() } }
            else if (m.state == "waits") { act("arrow-circle-down", t("Fetch")) { Hub.order("chat.retry", obj("chat" to k.id, "id" to m.id)); close() }; act("trash", t("Delete"), true) { drop(k, m); close() } }
            else if (m.state == "sending") act("x-circle", t("Do not send"), true) { drop(k, m); close() }
            else { val text = plain(m); val sel = m.files.isNotEmpty() && m.t in listOf("pic", "file", "voice", "sticker")
                if (can) act("arrow-bend-up-left", t("Reply")) { k.edit = null; k.reply = m; close() }
                if (text.isNotEmpty()) act("copy", t("Copy")) { c.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("MeChat", text)); if (Build.VERSION.SDK_INT < 33) Hub.hint(t("Copied")); close() }
                if (can && m.change) act("pencil-simple-line", t("Edit")) { startEdit(k, m); close() }
                if (m.t in listOf("text", "pic", "file", "voice", "sticker", "draw", "card")) act("share-fat", t("Forward…")) { Hub.given = Hub.Given(emptyList(), "", m, k.id); close() }
                if (sel) act("floppy-disk", if (m.t == "pic") t("Save to the gallery") else t("Save")) { close(); Hub.work.execute { var ok = 0; for (i in m.files.indices) { val f = Hub.file(k.id, m, i) ?: continue; if (save(f, m.files[i].kind)) ok++ }; if (ok > 0) Hub.hint(t("Saved")) else Hub.oops(Oops("This file cannot be saved")) } }
                if (sel) act("share-network", t("Share")) { close(); Hub.work.execute { val f = Hub.file(k.id, m, 0); if (f != null) Hub.ui { shareFile(c, f, m.files[0].kind) } } }
                if (m.t == "sticker" && !m.mine) act("sticker", t("Keep this sticker")) { close(); Hub.work.execute { Hub.file(k.id, m)?.let { keepSticker(it) } } }
                if (m.effect.isNotEmpty() && m.effect != "ink") act("sparkle", t("Play the effect again")) { close(); replay(k, m) }
                if (can && m.young) act("arrow-counter-clockwise", t("Take Back"), true) { drop(k, m); close() }
                if (k.room.sms) act("trash", t("Delete"), true) { drop(k, m); close() }
                Txt(fullTime(m.time) + if (m.edited) " · " + t("Edited") else "", 12.5f, color = tones.dim, m = Modifier.padding(16.dp, 9.dp)) } } }
    if (emoji) Sheet({ emoji = false; close() }) { Emoji { Hub.react(m, it); emoji = false; close() } } }
private fun drop(k: Talk, m: Msg) { if (m.seq == 0L || k.room.sms) k.msgs = k.msgs.filter { it.id != m.id }; Hub.order("chat.drop", obj("chat" to k.id, "id" to m.id)) }
fun startEdit(k: Talk, m: Msg) { if (k.edit == null) k.before = k.writer.text.toString(); k.reply = null; k.edit = m; k.writer.edit { replace(0, length, m.text) } }
fun endEdit(k: Talk) { k.edit = null; k.writer.edit { replace(0, length, k.before) }; k.before = "" }
fun keepSticker(f: File) { runCatching { val d = File(Hub.app.filesDir, "stickers").apply { mkdirs() }; f.copyTo(File(d, java.util.UUID.randomUUID().toString() + "." + f.extension.ifEmpty { "png" })); Hub.hint(t("Kept with your stickers")) }.onFailure { Hub.oops(it) } }

/** Signs to react with. */
private val SMILES = "😀 😃 😄 😁 😆 😅 🤣 😂 🙂 🙃 😉 😊 😇 🥰 😍 🤩 😘 😗 😚 😋 😛 😜 🤪 😝 🤑 🤗 🤭 🤫 🤔 🤐 🤨 😐 😑 😶 😏 😒 🙄 😬 😌 😔 😪 😴 😷 🤒 🤕 🤢 🤮 🥵 🥶 🥴 😵 🤯 🤠 🥳 😎 🤓 🧐 😕 😟 🙁 😮 😯 😲 😳 🥺 😦 😨 😰 😥 😢 😭 😱 😖 😣 😞 😓 😩 😫 🥱 😤 😡 😠 🤬 😈 👿 💀 💩 🤡 👻 👽 🤖 😺 🙈 🙉 🙊 💋 💌 💘 💝 💖 💗 💓 💞 💕 💔 ❤️‍🔥 ❤️ 🧡 💛 💚 💙 💜 🤎 🖤 🤍 💯 💢 💥 💫 💦 💤 👋 🤚 ✋ 🖖 👌 🤌 🤏 ✌️ 🤞 🤟 🤘 🤙 👈 👉 👆 👇 ☝️ 👍 👎 ✊ 👊 👏 🙌 👐 🤲 🤝 🙏 💪 👀 🧠 🐶 🐱 🐭 🐰 🦊 🐻 🐼 🐨 🐯 🦁 🐮 🐷 🐸 🐵 🐔 🐧 🐦 🦄 🐝 🦋 🐢 🐙 🐳 🌸 🌹 🌻 🌲 🍀 🍎 🍓 🍉 🍑 🥑 🍕 🍔 🍟 🌮 🍣 🍝 🍪 🍰 🎂 🍫 🍿 ☕ 🍺 🍷 🥂 ⚽ 🏀 🎮 🎲 🎸 🎧 🎬 🎨 🚗 ✈️ 🚀 🏠 🏖️ ⛰️ 🌍 🌙 ⭐ 🌟 ✨ ⚡ 🔥 🌈 ☀️ ❄️ 🎉 🎊 🎁 🎈 🏆 🥇 💡 💰 📷 📞 💻 ⏰ 🔑 ✅ ❌ ❓ ❗ ‼️ ⚠️ ♻️ 🆗 🆒 🔝".split(' ')
@Composable fun Emoji(pick: (String) -> Unit) { androidx.compose.foundation.lazy.grid.LazyVerticalGrid(androidx.compose.foundation.lazy.grid.GridCells.Adaptive(46.dp), Modifier.fillMaxWidth().height(330.dp)) { items(SMILES.size) { i -> Box(Modifier.press(deep = .8f, what = SMILES[i]) { pick(SMILES[i]) }.size(46.dp), Alignment.Center) { Txt(SMILES[i], 27f) } } } }
