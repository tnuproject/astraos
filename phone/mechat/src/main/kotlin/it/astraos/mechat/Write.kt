package it.astraos.mechat

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.provider.ContactsContract
import android.provider.MediaStore
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.content.MediaType
import androidx.compose.foundation.content.ReceiveContentListener
import androidx.compose.foundation.content.consume
import androidx.compose.foundation.content.contentReceiver
import androidx.compose.foundation.content.hasMediaType
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.runtime.*
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File

/** What goes with the next message, and how it is sent. */
fun sendWords(k: Talk, effect: String = "", at: Long = 0) { val s = k.writer.text.toString().trim(); val e = k.edit; val r = k.room
    if (e != null) { if (s.isNotEmpty() && s != e.text) Hub.send(k.id, obj("t" to "edit", "of" to e.id, "text" to s)); endEdit(k); return }
    val pics = k.clips.filter { it.pic }; val rest = k.clips.filter { !it.pic }; if (s.isEmpty() && k.clips.isEmpty()) return; val re = k.reply?.id
    val fill = { b: JSONObject -> if (re != null) b.put("re", re); val l = if (r.group) r.others.filter { p -> Hub.people[p]?.name.orEmpty().let { it.isNotEmpty() && s.contains("@$it") } } else emptyList(); if (l.isNotEmpty() && s.isNotEmpty()) b.put("at", org.json.JSONArray(l)); val fx = effect.ifEmpty { if (Hub.flag("effects")) glad(s) else "" }; if (fx.isNotEmpty() && !r.sms) b.put("effect", fx); b }
    val lots = pics.chunked(10); lots.forEachIndexed { i, l -> val b = obj("t" to "pic"); if (i == lots.size - 1 && s.isNotEmpty()) { b.put("text", s); fill(b) } else if (re != null) b.put("re", re); Hub.send(k.id, b, l.map { it.json() }, at) }
    rest.forEachIndexed { i, f -> val b = obj("t" to "file"); if (lots.isEmpty() && i == rest.size - 1 && s.isNotEmpty()) { b.put("text", s); fill(b) }; Hub.send(k.id, b, listOf(f.json()), at) }
    if (k.clips.isEmpty()) { val b = fill(obj("t" to "text", "text" to s)); Peek.now?.takeIf { it.first == k.id }?.let { b.put("link", it.second) }; Hub.send(k.id, b, emptyList(), at) }
    Peek.now = null; k.reply = null; k.clips.clear(); k.writer.edit { replace(0, length, "") }; Hub.draft(k); k.tray = ""; if (at > 0) Hub.hint(t("Goes out {}", fullTime(at))); if (k.cut) Hub.bottom() }
object Peek { var now by mutableStateOf<Pair<String, JSONObject>?>(null); val no = HashSet<String>() }

@OptIn(ExperimentalFoundationApi::class) @Composable fun Write(k: Talk) { val s = k.writer.text.toString(); val focus = remember { FocusRequester() }; var tape by remember { mutableStateOf<Tape?>(null) }; val buzz = LocalHapticFeedback.current; val look = look(k.room)
    // others see that one writes
    LaunchedEffect(k) { var last = 0L; snapshotFlow { k.writer.text.toString() }.collectLatest { v -> if (v.isNotBlank() && k.edit == null) { if (now() - last > 4) { last = now(); Hub.order("chat.typing", obj("chat" to k.id, "on" to true)) }; delay(5000) }; if (last > 0) { last = 0; Hub.order("chat.typing", obj("chat" to k.id, "on" to false)) } } }
    // the page behind an address
    LaunchedEffect(k) { snapshotFlow { Page.address(k.writer.text.toString()) }.collectLatest { u -> if (Peek.now?.second?.s("url") != u) Peek.now = null; if (u.isNotEmpty() && !k.room.sms && Hub.flag("previews") && u !in Peek.no && k.edit == null && Peek.now == null) { delay(500); val p = withContext(Dispatchers.IO) { Page.look(u) }; if (p != null) Peek.now = k.id to p } } }
    LaunchedEffect(k.reply, k.edit) { if (k.reply != null || k.edit != null) runCatching { focus.requestFocus() } }
    DisposableEffect(k) { onDispose { tape?.drop() } }
    val mic = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> if (ok) tape = begin() else Hub.oops(Oops("MeChat may not use the microphone. You can allow it in the settings of the phone.")) }
    val keys = remember(k) { ReceiveContentListener { c -> if (!c.hasMediaType(MediaType.Image)) c else c.consume { i -> val u = i.uri; if (u != null) { Hub.work.execute { bring(u)?.let { x -> Hub.ui { k.clips.add(x) } } }; true } else false } } }
    Column(Modifier.fillMaxWidth().background(if (k.room.own.s("back") in BACKS) Color.Transparent else tones.bar).navigationBarsPadding()) {
        val call = if (k.room.group) called(s) else null; if (call != null) { val l = k.room.others.filter { p -> nameOf(p).split(' ').any { it.startsWith(call, true) } || nameOf(p).startsWith(call, true) }.take(5); if (l.isNotEmpty()) Column(Modifier.padding(horizontal = 10.dp, vertical = 4.dp).clip(RoundedCornerShape(16.dp)).background(if (tones.dark) Color(0xff2a2a2e) else Color.White).padding(5.dp)) { for (p in l) Row(Modifier.fillMaxWidth().press(deep = .98f) { val n = Hub.people[p]?.name.orEmpty(); k.writer.edit { val a = toString().lastIndexOf('@'); replace(a, length, "@$n ") } }.padding(7.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { Face(p, 30.dp); Txt(nameOf(p), 15f, 500, lines = 1) } } }
        AnimatedVisibility(k.reply != null || k.edit != null) { val m = k.edit ?: k.reply; Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 10.dp, top = 8.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { Box(Modifier.size(3.dp, 34.dp).clip(CircleShape).background(look[0])); Column(Modifier.weight(1f)) { Txt(if (k.edit != null) t("Edit the message") else m?.let { t("Reply to {}", if (it.mine) t("yourself") else short(it.who)) }.orEmpty(), 13.5f, 600, look[0], lines = 1); Txt(gist(m).second, 13.5f, color = tones.dim, lines = 1) }; Round("x.bold", t("Cancel"), 30.dp) { if (k.edit != null) endEdit(k) else k.reply = null } } }
        AnimatedVisibility(k.clips.isNotEmpty()) { Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 8.dp), Arrangement.spacedBy(9.dp)) { for (x in k.clips.toList()) key(x.path) { Box { val b = if (x.pic) picture(x.still.ifEmpty { x.path }, 320) else null; if (x.pic) Box(Modifier.size(78.dp).clip(RoundedCornerShape(14.dp)).background(tones.field), Alignment.Center) { if (b != null) Image(b, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop); if (x.secs > 0) Sym("play.fill", 22.dp, Color.White) } else Column(Modifier.size(130.dp, 78.dp).clip(RoundedCornerShape(14.dp)).background(tones.field).padding(10.dp), Arrangement.SpaceBetween) { Sym(fileSign(x.name), 22.dp, tones.dim); Txt(x.name, 12.5f, 500, lines = 1) }; Box(Modifier.align(Alignment.TopEnd).press(what = t("Remove")) { k.clips.remove(x) }.padding(4.dp).size(21.dp).clip(CircleShape).background(Color(0xb0000000)), Alignment.Center) { Sym("x.bold", 10.dp, Color.White) } } } } }
        Peek.now?.takeIf { it.first == k.id && k.clips.isEmpty() && k.edit == null }?.second?.let { p -> Row(Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp).clip(RoundedCornerShape(14.dp)).background(tones.field).padding(8.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { val b = p.s("pic").ifEmpty { null }?.let { picture(it, 200) }; if (b != null) Image(b, null, Modifier.size(44.dp).clip(RoundedCornerShape(9.dp)), contentScale = ContentScale.Crop) else Box(Modifier.size(44.dp), Alignment.Center) { Sym("link-simple.bold", 20.dp, tones.dim) }; Column(Modifier.weight(1f)) { Txt(p.s("title"), 14f, 600, lines = 1); Txt(Uri.parse(p.s("url")).host.orEmpty(), 12.5f, color = tones.dim, lines = 1) }; Round("x.bold", t("Without the preview"), 28.dp) { Peek.no.add(p.s("url")); Peek.now = null } } }
        val r = tape; if (r != null) Taping(r, look, { r.drop(); tape = null }) { tape = null; val b = r.end(); if (b == null) Hub.hint(t("Too short. Speak a little longer.")) else Hub.give(b, listOf(r.file.path)) }
        else Row(Modifier.fillMaxWidth().padding(horizontal = 9.dp, vertical = 8.dp), Arrangement.spacedBy(8.dp), Alignment.Bottom) { if (k.edit == null) Round("plus.bold", t("Add"), 38.dp) { k.tray = "add" }
            Row(Modifier.weight(1f).heightIn(min = 38.dp).clip(RoundedCornerShape(20.dp)).background(if (k.room.own.s("back") in BACKS) tones.back.copy(alpha = .72f) else Color.Transparent).border(1.dp, if (tones.dark) Color(0x2effffff) else Color(0x24000000), RoundedCornerShape(20.dp)), verticalAlignment = Alignment.Bottom) {
                BasicTextField(k.writer, Modifier.weight(1f).padding(start = 14.dp, top = 8.dp, bottom = 9.dp).focusRequester(focus).contentReceiver(keys).semantics { contentDescription = t("Message") }, textStyle = TextStyle(color = tones.text, fontSize = 16.5.sp, fontFamily = INTER, lineHeight = 21.sp), cursorBrush = SolidColor(look[0]), lineLimits = TextFieldLineLimits.MultiLine(1, 6), keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences), decorator = { f -> Box { if (s.isEmpty()) Txt(if (k.room.sms) t("Text message") else t("Message"), 16.5f, color = tones.faint, lines = 1); f() } })
                if (k.room.sms && s.length > 60) { val n = remember(s) { Sms.count(s) }; if (n > 1) Txt("$n SMS", 11.5f, 600, tones.dim, m = Modifier.padding(start = 6.dp, bottom = 12.dp)) }
                if (s.isEmpty() && k.clips.isEmpty() && !k.room.sms) Box(Modifier.press(what = t("Stickers"), deep = .85f) { k.tray = "stickers" }.size(38.dp), Alignment.Center) { Sym("sticker", 21.dp, tones.dim) } else Spacer(Modifier.width(12.dp)) }
            val full = s.isNotBlank() || k.clips.isNotEmpty(); AnimatedContent(full, transitionSpec = { (scaleIn(spring(.55f, 500f), .4f) + fadeIn()) togetherWith (scaleOut(targetScale = .4f) + fadeOut(tween(80))) using null }, label = "send") { on -> if (on) { val z = remember { MutableInteractionSource() }; Box(Modifier.size(38.dp).clip(CircleShape).background(Brush.verticalGradient(look)).combinedClickable(z, null, onClickLabel = t("Send"), onLongClickLabel = t("Send with an effect"), onLongClick = { if (k.edit == null && !k.room.sms) { buzz.performHapticFeedback(HapticFeedbackType.LongPress); k.tray = "effects" } }) { sendWords(k) }.semantics { contentDescription = t("Send") }, Alignment.Center) { Sym(if (k.edit != null) "check.bold" else "arrow-up.bold", 19.dp, Color.White) } }
                else if (!k.room.sms) Round("microphone.fill", t("Voice message"), 38.dp) { if (may(Manifest.permission.RECORD_AUDIO)) tape = begin() else mic.launch(Manifest.permission.RECORD_AUDIO) } } } } }
private fun begin(): Tape? { Player.hold(); return runCatching { Tape() }.onFailure { Hub.warn("tape", it); Hub.oops(Oops("The microphone is not free")) }.getOrNull() }
/** "@ma": somebody is being called. */
private fun called(s: String): String? { val i = s.lastIndexOf('@'); if (i < 0 || i > 0 && s[i - 1] !in " \n(") return null; val w = s.substring(i + 1); return if (w.contains(' ') || w.contains('\n') || w.length > 24) null else w }
@Composable private fun Taping(r: Tape, look: List<Color>, drop: () -> Unit, send: () -> Unit) { var secs by remember { mutableDoubleStateOf(0.0) }; LaunchedEffect(r) { while (true) { r.look(); secs = r.secs; if (secs > 600) { send(); break }; delay(80) } }; val a by rememberInfiniteTransition("on").animateFloat(1f, .25f, infiniteRepeatable(tween(700), RepeatMode.Reverse), "a")
    Row(Modifier.fillMaxWidth().padding(horizontal = 9.dp, vertical = 8.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) { Round("trash", t("Discard"), 38.dp, color = RED, act = drop); Row(Modifier.weight(1f).height(38.dp).clip(CircleShape).background(tones.field).padding(horizontal = 14.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { Box(Modifier.size(9.dp).graphicsLayer { alpha = a }.clip(CircleShape).background(RED)); Txt(secsText(secs), 14.5f, 500); val l = r.shown.toList(); Canvas(Modifier.weight(1f).height(26.dp)) { val u = 4.5f * density; val n = (size.width / u).toInt(); l.takeLast(n).asReversed().forEachIndexed { i, v -> val h = (size.height * v).coerceAtLeast(3 * density); drawRoundRect(look[0], Offset(size.width - (i + 1) * u, (size.height - h) / 2), Size(2.8f * density, h), CornerRadius(3 * density)) } } }; Box(Modifier.press(what = t("Send"), act = send).size(38.dp).clip(CircleShape).background(Brush.verticalGradient(look)), Alignment.Center) { Sym("arrow-up.bold", 19.dp, Color.White) } } }

// ---- what can be added
@Composable fun Trays(k: Talk) { val c = LocalContext.current; val shut = { k.tray = "" }; var shot by remember { mutableStateOf("") }; var film by remember { mutableStateOf("") }
    fun take(l: List<Uri>) { if (l.isEmpty()) return; Hub.work.execute { for (u in l) bring(u)?.let { x -> Hub.ui { k.clips.add(x) } } } }
    val photos = rememberLauncherForActivityResult(ActivityResultContracts.PickMultipleVisualMedia(20)) { take(it) }; val files = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { take(it.take(20)) }
    val camera = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { ok -> val f = File(shot); if (ok && f.length() > 0) Hub.work.execute { val x = look(f, "image/jpeg"); Hub.ui { k.clips.add(x) } } }; val video = rememberLauncherForActivityResult(ActivityResultContracts.CaptureVideo()) { val f = File(film); if (f.length() > 0) Hub.work.execute { val x = look(f, "video/mp4"); Hub.ui { k.clips.add(x) } } }
    val stick = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { u -> if (u != null) Hub.work.execute { bring(u)?.let { keepSticker(File(it.path)) } } }
    val person = rememberLauncherForActivityResult(ActivityResultContracts.StartActivityForResult()) { r -> r.data?.data?.let { u -> Hub.work.execute { card(u)?.let { Hub.ui { Hub.give(it) } } } } }
    val place = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { m -> if (m.values.any { it }) here(k) else Hub.oops(Oops("MeChat may not see where you are. You can allow it in the settings of the phone.")) }
    when (k.tray) { "" -> {}
        "add" -> Sheet(shut) { val l = listOf(Triple("image.fill", t("Photos"), 0xff2f97ff), Triple("camera.fill", t("Camera"), 0xff6e6e76), Triple("video-camera.fill", t("Video"), 0xffe8097c), Triple("file.fill", t("File"), 0xff5d6780), Triple("sticker.fill", t("Stickers"), 0xffffa21a), Triple("scribble", t("Drawing"), 0xff8b3dff), Triple("chart-bar.fill", t("Poll"), 0xfff8861a), Triple("game-controller.fill", t("Games"), 0xff5d35de), Triple("calendar-blank.fill", t("Event"), 0xffff3b30), Triple("check-circle.fill", t("Reminder"), 0xff0b5cf0), Triple("user.fill", t("Contact"), 0xff8e8e93), Triple("map-pin.fill", t("My location"), 0xff17b83f))
            for (row in l.withIndex().filter { !k.room.sms || it.index in Sms.CAN }.chunked(4)) Row(Modifier.fillMaxWidth().padding(vertical = 7.dp)) { for ((i, x) in row) Column(Modifier.weight(1f).press(deep = .9f) { when (i) { 0 -> { shut(); photos.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageAndVideo)) }; 1 -> { shut(); val f = fresh("photo.jpg"); shot = f.path; runCatching { camera.launch(uri(f)) }.onFailure { Hub.oops(Oops("There is no app for this")) } }; 2 -> { shut(); val f = fresh("video.mp4"); film = f.path; runCatching { video.launch(uri(f)) }.onFailure { Hub.oops(Oops("There is no app for this")) } }; 3 -> { shut(); files.launch(arrayOf("*/*")) }; 4 -> k.tray = "stickers"; 5 -> k.tray = "draw"; 6 -> k.tray = "poll"; 7 -> k.tray = "games"; 8 -> k.tray = "event"; 9 -> k.tray = "task"
                10 -> { shut(); runCatching { person.launch(Intent(Intent.ACTION_PICK, if (may(Manifest.permission.READ_CONTACTS)) ContactsContract.Contacts.CONTENT_URI else ContactsContract.CommonDataKinds.Phone.CONTENT_URI)) }.onFailure { Hub.oops(Oops("There is no app for this")) } }; else -> { shut(); if (may(Manifest.permission.ACCESS_COARSE_LOCATION)) here(k) else place.launch(arrayOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION)) } } }, Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally) { val z = remember { Animatable(.3f) }; LaunchedEffect(Unit) { delay(18L * i); z.animateTo(1f, spring(.55f, 420f)) }; Box(Modifier.graphicsLayer { scaleX = z.value; scaleY = z.value }) { Tile(x.first, Color(x.third), 56.dp) }; Txt(x.second, 12.5f, 500, lines = 1) }; repeat(4 - row.size) { Spacer(Modifier.weight(1f)) } } }
        "stickers" -> Stickers(k, shut) { stick.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }
        "games" -> Sheet(shut) { Txt(t("Games"), 19f, 600); Spacer(Modifier.height(10.dp)); Card { listOf("three" to "hash.bold", "four" to "circles-four.fill", "chess" to "crown.fill").forEachIndexed { i, (g, s) -> if (i > 0) Rule(); Line(s, listOf(Color(0xff17b83f), Color(0xff2149c4), Color(0xff7fa66b))[i], gameName(g), t("Whoever moves first plays against the one who answers."), act = { Hub.give(obj("t" to "game", "game" to g)) }) { More() } } } }
        "draw" -> DrawSheet(k, shut); "poll" -> PollSheet(shut); "event" -> EventSheet(shut); "task" -> TaskSheet(shut); "effects" -> EffectSheet(k, shut); "later" -> LaterSheet(k, shut) } }
private fun here(k: Talk) { Hub.hint(t("Looking for where you are…")); where { a, b -> val at = "%.5f, %.5f".format(java.util.Locale.ROOT, a, b); Hub.work.execute { @Suppress("DEPRECATION") val x = runCatching { android.location.Geocoder(Hub.app).getFromLocation(a, b, 1)?.firstOrNull()?.getAddressLine(0) }.getOrNull(); Hub.ui { if (Hub.talk === k) Hub.give(obj("t" to "card", "kind" to "place", "title" to t("Where I am"), "body" to (x ?: at), "lat" to a, "lon" to b)) } } } }
/** Only what somebody chose just now. Without a look at the contacts it is one number of a person, with it the whole card. */
private fun card(u: Uri): JSONObject? = runCatching { val r = Hub.app.contentResolver; var id = ""; var name = ""; val ph = ArrayList<JSONObject>(); val ma = ArrayList<JSONObject>()
    if (u.path.orEmpty().contains("/data/")) r.query(u, arrayOf(ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME, ContactsContract.CommonDataKinds.Phone.NUMBER), null, null, null)?.use { if (it.moveToFirst()) { name = it.getString(0).orEmpty(); ph.add(obj("k" to "mobile", "v" to it.getString(1).orEmpty().trim())) } }
    else { r.query(u, arrayOf(ContactsContract.Contacts._ID, ContactsContract.Contacts.DISPLAY_NAME_PRIMARY), null, null, null)?.use { if (it.moveToFirst()) { id = it.getString(0); name = it.getString(1).orEmpty() } }
        val look = { to: Uri, col: String, key: String, l: ArrayList<JSONObject>, k: String -> r.query(to, arrayOf(col), "$key=?", arrayOf(id), null)?.use { while (it.moveToNext()) { val v = it.getString(0).orEmpty().trim(); if (v.isNotEmpty() && l.none { x -> x.s("v").replace(" ", "") == v.replace(" ", "") }) l.add(obj("k" to k, "v" to v)) } } }
        look(ContactsContract.CommonDataKinds.Phone.CONTENT_URI, ContactsContract.CommonDataKinds.Phone.NUMBER, ContactsContract.CommonDataKinds.Phone.CONTACT_ID, ph, "mobile"); look(ContactsContract.CommonDataKinds.Email.CONTENT_URI, ContactsContract.CommonDataKinds.Email.ADDRESS, ContactsContract.CommonDataKinds.Email.CONTACT_ID, ma, "home") }
    if (name.isEmpty()) return null; obj("t" to "card", "kind" to "contact", "title" to name, "first" to name.substringBefore(' '), "last" to name.substringAfter(' ', ""), "phones" to ph, "mails" to ma) }.onFailure { Hub.oops(it) }.getOrNull()
