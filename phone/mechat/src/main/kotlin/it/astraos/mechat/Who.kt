package it.astraos.mechat

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.json.JSONObject

// Words for things: who somebody is, and what a message is in one line.
private val INKS = listOf(0xffe5484d, 0xffd6409f, 0xff8e4ec6, 0xff6e56cf, 0xff3e63dd, 0xff0090ff, 0xff12a594, 0xff30a46c, 0xfff76b15, 0xffad7f58).map { Color(it) }
val SIGNS = mapOf("pic" to "image.fill", "file" to "file.fill", "voice" to "microphone.fill", "sticker" to "sticker.fill", "draw" to "scribble", "poll" to "chart-bar.fill", "game" to "game-controller.fill", "event" to "calendar-blank.fill", "contact" to "user.fill", "song" to "music-note.fill", "note" to "note.fill", "weather" to "cloud-sun.fill", "place" to "map-pin.fill", "task" to "check-circle.fill", "app" to "storefront.fill", "lost" to "lock-simple")
fun kindName(k: String) = when (k) { "pic" -> t("Photo"); "file" -> t("File"); "voice" -> t("Voice message"); "sticker" -> t("Sticker"); "draw" -> t("Drawing"); "poll" -> t("Poll"); "game" -> t("Game"); "event" -> t("Event"); "contact" -> t("Contact"); "song" -> t("Song"); "note" -> t("Note"); "weather" -> t("Weather"); "place" -> t("Place"); "task" -> t("Reminder"); "app" -> t("App"); "lost" -> t("This message cannot be opened"); else -> t("New message") }
fun gameName(k: String) = when (k) { "three" -> t("Tic-tac-toe"); "four" -> t("Four in a Row"); "chess" -> t("Chess"); else -> t("Game") }
/** What one's own bubbles look like: a colour for every conversation, and what is behind them. */
val LOOKS = linkedMapOf("green" to (0xff17b83f to 0xff078f38), "blue" to (0xff2f97ff to 0xff0b5cf0), "astra" to (0xffff4f9f to 0xff8b3dff), "sun" to (0xfff8861a to 0xffe8470b), "red" to (0xfff4506a to 0xffc91f45), "sea" to (0xff12a5ae to 0xff0a6f9c), "grape" to (0xff9b6bff to 0xff5d35de), "night" to (0xff5d6780 to 0xff343c50)).mapValues { listOf(Color(it.value.first), Color(it.value.second)) }
val BACKS = linkedMapOf("dawn" to listOf(0xffffe3ec, 0xffe6dcff, 0xff3b1d33, 0xff1d1836), "sky" to listOf(0xffd9ecff, 0xffeef6ff, 0xff11283f, 0xff0e1524), "mint" to listOf(0xffd8f7e9, 0xffedfbe8, 0xff0f3129, 0xff101c1c), "peach" to listOf(0xffffe9d2, 0xffffdfe0, 0xff3d2417, 0xff28141c), "dusk" to listOf(0xffd8d3ff, 0xffffd9ec, 0xff221c4b, 0xff3a1734), "smoke" to listOf(0xffe9ebf0, 0xffdcdfe7, 0xff23262d, 0xff16181d)).mapValues { l -> l.value.map { Color(it) } }
/** (what goes by the phone's number is blue, so that one sees at once that it is not MeChat) */ fun look(r: Room) = LOOKS[lookName(r)] ?: LOOKS.getValue("green")
fun lookName(r: Room) = r.own.s("look").ifEmpty { if (r.sms) "blue" else "green" }

fun nameOf(id: String): String { if (id == Hub.mine) return t("You"); val p = Hub.people[id]; return p?.mail?.let { Book.name(it) }?.ifEmpty { null } ?: p?.name?.ifEmpty { null } ?: t("Somebody") }
fun short(id: String) = if (id == Hub.mine) t("You") else nameOf(id).substringBefore(' ')
fun title(r: Room): String { r.own.s("name").let { if (it.isNotEmpty()) return it }; if (!r.group) return nameOf(r.other); if (r.title.isNotEmpty()) return r.title; val l = r.others.map { short(it) }; return if (l.isEmpty()) t("Group") else if (l.size <= 3) l.joinToString(", ") else l.take(2).joinToString(", ") + " +" + (l.size - 2) }
fun tint(id: String): Color { var n = 0; for (c in id.take(16)) n = (n * 7 + c.code) % 9973; return INKS[n % INKS.size] }
fun initials(s: String): String { val l = s.split(' ').filter { it.isNotEmpty() && it[0].isLetter() }; return if (l.isEmpty()) "" else l[0].take(1).uppercase() + if (l.size > 1) l.last().take(1).uppercase() else "" }

/** People come and go, and names change. */
fun happened(m: Msg): String { val w = nameOf(m.who); val i = m.who == Hub.mine; if (m.t == "named") return if (i) t("You named the group “{}”", m.v.s("title")) else t("{} named the group “{}”", w, m.v.s("title"))
    val l = m.v.strings("of"); val of = l.joinToString(", ") { nameOf(it) }; val self = l.isEmpty() || l == listOf(m.who)
    return when (m.v.s("what")) { "new" -> if (i) t("You made the group") else t("{} made the group", w); "in" -> if (self) t("{} joined", w) else if (i) t("You added {}", of) else t("{} added {}", w, of); "out" -> if (self) (if (i) t("You left the group") else t("{} left the group", w)) else if (i) t("You removed {}", of) else t("{} removed {}", w, of); else -> "" } }
/** A sign and words: what a message is in one line. */
fun gist(m: Msg?): Pair<String, String> { if (m == null) return "" to ""; if (m.t == "sys" || m.t == "named") return "" to happened(m); if (m.t == "gone") return "" to if (m.mine) t("You took back a message") else t("{} took back a message", short(m.who))
    val k = if (m.t == "card") m.kind.ifEmpty { "note" } else m.t; if (m.effect == "ink" && !m.mine) return "sparkle" to t("Message in invisible ink"); if (k == "text") return "" to m.text.replace('\n', ' ').trim()
    val n = m.files.size; val film = n == 1 && m.files[0].film
    val s = m.text.ifEmpty { when { k == "pic" -> if (n > 1) t("{} photos", n) else if (film) t("Video") else t("Photo"); k == "file" && n > 0 -> m.files[0].name; k == "poll" -> m.v.s("q"); k == "game" -> gameName(m.v.s("game")); k == "voice" -> t("Voice message") + m.v.optDouble("secs", 0.0).let { if (it > 0) " " + secsText(it) else "" }; k == "song" -> m.v.s("title") + m.v.s("artist").let { if (it.isEmpty()) "" else " – $it" }; m.v.s("title").isNotEmpty() -> m.v.s("title"); else -> kindName(k) } }
    return (if (film) "video-camera.fill" else SIGNS[k] ?: "") to s.replace('\n', ' ') }
fun plain(m: Msg) = m.text.ifEmpty { if (m.t == "card") listOf("title", "place", "body").map { m.v.s(it) }.filter { it.isNotEmpty() }.joinToString("\n") else if (m.t == "poll") m.v.s("q") else "" }
/** Only signs that laugh, cry and dance: how many (up to three), or 0. */
fun signs(s: String): Int { val v = s.trim(); if (v.isEmpty() || v.length > 40) return 0; val b = java.text.BreakIterator.getCharacterInstance(); b.setText(v); var n = 0; var a = b.first(); var e = b.next(); while (e != java.text.BreakIterator.DONE) { val g = v.substring(a, e); a = e; e = b.next(); if (g.isBlank()) continue; val c = g.codePointAt(0); val ok = c >= 0x1F000 || c in 0x2600..0x27BF || c in 0x2B00..0x2BFF || c in 0x2190..0x21FF && g.length > 1 || c == 0x203C || c == 0x2049 || c == 0x200D || c == 0xFE0F || (c == 0xA9 || c == 0xAE || c in 0x30..0x39 || c == 0x23) && g.length > 1 && g.contains('\u20E3'); if (!ok) return 0; if (c != 0x200D && c != 0xFE0F) n++ }; return if (n in 1..3) n else 0 }
private val GLAD = mapOf("balloons" to listOf("happy birthday", "buon compleanno", "tanti auguri", "feliz cumpleaños", "joyeux anniversaire", "alles gute zum geburtstag", "feliz aniversário", "parabéns pelo", "с днём рождения", "с днем рождения", "з днем народження", "誕生日おめでとう", "생일 축하", "生日快乐"), "confetti" to listOf("congratulations", "congrats", "congratulazioni", "complimenti", "felicidades", "enhorabuena", "félicitations", "glückwunsch", "parabéns", "поздравляю", "вітаю", "おめでとう", "축하", "恭喜"), "fireworks" to listOf("happy new year", "buon anno", "feliz año", "bonne année", "frohes neues", "feliz ano novo", "с новым годом", "з новим роком", "あけましておめでとう", "새해 복", "新年快乐"))
fun glad(s: String): String { val v = s.lowercase(); return GLAD.entries.firstOrNull { e -> e.value.any { it in v } }?.key ?: "" }

/** The round picture of a person. */
@Composable fun Face(id: String, size: Dp, m: Modifier = Modifier) { val p = Hub.people[id]; val pic = p?.face?.ifEmpty { null } ?: p?.mail?.let { Book.face(it) }; Portrait(if (p == null && id != Hub.mine) "" else if (id == Hub.mine) Hub.name else nameOf(id), pic, tint(id), size, m) }
@Composable fun Portrait(name: String, pic: String?, ink: Color, size: Dp, m: Modifier = Modifier) = Box(m.size(size).clip(CircleShape).background(Brush.verticalGradient(listOf(ink.copy(alpha = .78f).over(), ink))), Alignment.Center) { val b = pic?.let { picture(it, 256) }; if (b != null) Image(b, null, Modifier.fillMaxSize(), contentScale = androidx.compose.ui.layout.ContentScale.Crop) else { val i = initials(name); if (i.isEmpty()) Sym("user.fill", size * .52f, Color.White) else Txt(i, size.value * .37f, 600, Color.White) } }
private fun Color.over(): Color { val a = alpha; return Color(red * a + 1 - a, green * a + 1 - a, blue * a + 1 - a) }
/** And that of a conversation: a group without one shows those who are in it. */
@Composable fun RoomFace(r: Room, size: Dp, m: Modifier = Modifier) { if (!r.group) Face(r.other, size, m) else if (r.pic.isNotEmpty()) Portrait(title(r), r.pic, tint(r.id), size, m) else { val l = r.others; if (l.size < 2) Box(m.size(size).clip(CircleShape).background(Color(0xff747d93)), Alignment.Center) { Sym("users.fill", size * .5f, Color.White) } else Box(m.size(size)) { Face(l[0], size * .68f, Modifier.align(Alignment.TopStart)); Box(Modifier.align(Alignment.BottomEnd).size(size * .68f).clip(CircleShape).background(tones.back), Alignment.Center) { Face(l[1], size * .61f) } } } }
/** The safety number: compared, or another one than before. */
@Composable fun Seal(id: String) { val p = Hub.people[id]; if (p?.changed == true) Sym("warning.fill", 13.dp, ORANGE) else if (p?.sure == true) Sym("seal-check.fill", 14.dp, GREEN) }
@Composable fun Count(n: Int, back: Color = GREEN) = Box(Modifier.defaultMinSize(20.dp, 20.dp).clip(CircleShape).background(back).padding(horizontal = 6.dp), Alignment.Center) { Txt(if (n > 99) "99+" else "$n", 12f, 600, Color.White, lines = 1) }
