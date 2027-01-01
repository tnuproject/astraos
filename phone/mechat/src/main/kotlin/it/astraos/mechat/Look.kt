package it.astraos.mechat

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.*
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.*
import kotlinx.coroutines.launch
import kotlin.math.abs

/** One colour where there were two: what runs from one into the other looks cheap. */
fun wash(l: List<Color>): androidx.compose.ui.graphics.Brush = SolidColor(androidx.compose.ui.graphics.lerp(l.first(), l.last(), .4f))
/** The accent: the green of the sign. */
val GREEN = Color(0xff17b83f); val GREEN2 = Color(0xff078f38); val RED = Color(0xffff453a); val ORANGE = Color(0xffff9f0a)
/** The colours of astraOS, by day and by night. */
class Tones(val dark: Boolean) {
    val back = if (dark) Color.Black else Color.White; val under = if (dark) Color.Black else Color(0xfff2f2f7); val text = if (dark) Color(0xfff5f5f7) else Color(0xff1a1a1e); val dim = text.copy(alpha = if (dark) .60f else .58f); val faint = text.copy(alpha = .34f)
    /** What the others say. */
    val bubble = if (dark) Color(0xff26262a) else Color(0xffe9e9ee); val card = if (dark) Color(0xff1c1c1f) else Color.White; val sheet = if (dark) Color(0xff1c1c1f) else Color(0xfff6f6f9)
    val edge = if (dark) Color(0x1affffff) else Color(0x14000000); val field = if (dark) Color(0x1fffffff) else Color(0x0f000000); val bar = back.copy(alpha = .92f)
}
val LocalTones = staticCompositionLocalOf { Tones(true) }
val tones @Composable get() = LocalTones.current
@OptIn(ExperimentalTextApi::class) private fun inter(w: Int) = Font(R.font.inter, FontWeight(w), variationSettings = FontVariation.Settings(FontVariation.weight(w)))
val INTER = FontFamily(inter(400), inter(500), inter(600), inter(700))
fun style(size: Float, weight: Int, color: Color, align: TextAlign = TextAlign.Start) = TextStyle(color = color, fontSize = size.sp, fontFamily = INTER, fontWeight = FontWeight(weight), textAlign = align, letterSpacing = if (size >= 20f) (-.018f).em else 0.em, lineHeight = (size * if (size >= 20f) 1.24f else 1.36f).sp)

@Composable fun Txt(s: String, size: Float = 15f, weight: Int = 400, color: Color = tones.text, align: TextAlign = TextAlign.Start, lines: Int = Int.MAX_VALUE, m: Modifier = Modifier) = BasicText(s, m, style(size, weight, color, align), maxLines = lines, overflow = TextOverflow.Ellipsis)
@Composable fun Txt(s: AnnotatedString, size: Float = 15f, weight: Int = 400, color: Color = tones.text, lines: Int = Int.MAX_VALUE, m: Modifier = Modifier) = BasicText(s, m, style(size, weight, color), maxLines = lines, overflow = TextOverflow.Ellipsis)

// ---- symbols, the same as on the computer
private var paths: Map<String, String> = emptyMap(); private val made = HashMap<String, Path>()
@Composable fun Sym(name: String, size: Dp = 22.dp, color: Color = tones.text, m: Modifier = Modifier) { val c = LocalContext.current
    val p = remember(name) { if (paths.isEmpty()) paths = c.assets.open("symbols.txt").bufferedReader().readLines().associate { it.substringBefore('\t') to it.substringAfter('\t') }; made.getOrPut(name) { paths[name]?.let { PathParser().parsePathString(it).toPath() } ?: Path() } }
    Canvas(m.size(size)) { scale(this.size.width / 256f, Offset.Zero) { drawPath(p, color) } } }

/** Everything that can be pressed gives way and springs back. A finger that stays is not a press: it wants the menu. */
fun Modifier.press(on: Boolean = true, deep: Float = .95f, what: String? = null, act: () -> Unit): Modifier = composed {
    val go = rememberCoroutineScope(); val z = remember { Animatable(1f) }; val now by rememberUpdatedState(act); val buzz = LocalHapticFeedback.current
    this.graphicsLayer { scaleX = z.value; scaleY = z.value }
        .semantics(mergeDescendants = true) { role = Role.Button; if (what != null) contentDescription = what; if (!on) disabled(); onClick { if (on) now(); on } }
        .then(if (!on) Modifier else Modifier.pointerInput(Unit) { awaitEachGesture { awaitFirstDown(); go.launch { z.animateTo(deep, spring(.6f, 900f)) }
            val up = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) { waitForUpOrCancellation() }; go.launch { z.animateTo(1f, spring(.42f, 420f)) }
            if (up != null) { up.consume(); buzz.performHapticFeedback(HapticFeedbackType.TextHandleMove); now() } } })
}
fun Modifier.grey(on: Boolean) = graphicsLayer { alpha = if (on) .42f else 1f }

@Composable fun Card(m: Modifier = Modifier, pad: Dp = 0.dp, inside: @Composable ColumnScope.() -> Unit) { val t = tones; Column(m.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(t.card).padding(pad), content = inside) }
/** The line between two rows of a list; it begins where their words begin. */
@Composable fun Rule(from: Dp = 60.dp) = Box(Modifier.fillMaxWidth().padding(start = from).height(.7.dp).background(tones.edge))
@Composable fun Btn(s: String, sym: String? = null, main: Boolean = true, on: Boolean = true, red: Boolean = false, m: Modifier = Modifier, act: () -> Unit) { val t = tones; val c = if (main) Color.White else if (red) RED else t.text
    Row(m.press(on, deep = .97f, act = act).grey(!on).clip(RoundedCornerShape(15.dp)).background(if (main) wash(if (red) listOf(RED, RED) else listOf(GREEN, GREEN2)) else SolidColor(t.field)).heightIn(min = 48.dp).padding(horizontal = 20.dp, vertical = 10.dp), Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) { if (sym != null) Sym(sym, 19.dp, c); Txt(s, 15.5f, 600, c, lines = 1) } }
/** A sign on a small square of its colour, as in the Settings of the computer. */
@Composable fun Tile(sym: String, color: Color, size: Dp = 32.dp) = Box(Modifier.size(size).clip(RoundedCornerShape(size * .27f)).background(color), Alignment.Center) { Sym(sym, size * .58f, Color.White) }
@Composable fun Round(sym: String, what: String, size: Dp = 40.dp, back: Color = tones.field, color: Color = tones.text, m: Modifier = Modifier, act: () -> Unit) = Box(m.press(what = what, deep = .86f, act = act).size(size).clip(CircleShape).background(back), Alignment.Center) { Sym(sym, size * .48f, color) }
@Composable fun Toggle(on: Boolean, what: String, set: (Boolean) -> Unit) { val x by animateFloatAsState(if (on) 1f else 0f, spring(.62f, 520f), label = "x"); val off = tones.text.copy(alpha = .17f); val c by animateColorAsState(if (on) GREEN else off, label = "c")
    Box(Modifier.semantics { toggleableState = if (on) androidx.compose.ui.state.ToggleableState.On else androidx.compose.ui.state.ToggleableState.Off }.press(what = what, deep = .92f) { set(!on) }.size(50.dp, 30.dp).clip(CircleShape).drawBehind { drawRect(c) }) { Box(Modifier.offset(x = (2.5f + 20 * x).dp, y = 2.5.dp).size(25.dp).clip(CircleShape).background(Color.White)) } }
@Composable fun Field(v: String, hint: String, secret: Boolean = false, kind: KeyboardType = KeyboardType.Text, last: Boolean = false, m: Modifier = Modifier, lines: Int = 1, sym: String? = null, back: Color = tones.field, done: () -> Unit = {}, set: (String) -> Unit) { val t = tones; var see by remember { mutableStateOf(false) }
    Row(m.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(back).padding(horizontal = 14.dp), Arrangement.spacedBy(9.dp), Alignment.CenterVertically) {
        if (sym != null) Sym(sym, 18.dp, t.dim)
        BasicTextField(v, set, Modifier.weight(1f).padding(vertical = if (sym != null) 10.dp else 14.dp).semantics { contentDescription = hint }, textStyle = TextStyle(color = t.text, fontSize = 16.sp, fontFamily = INTER), singleLine = lines == 1, minLines = lines, maxLines = if (lines == 1) 1 else 8, cursorBrush = SolidColor(GREEN), keyboardOptions = KeyboardOptions(capitalization = if (kind == KeyboardType.Text && !secret) KeyboardCapitalization.Sentences else KeyboardCapitalization.None, keyboardType = if (secret) KeyboardType.Password else kind, imeAction = if (lines > 1) ImeAction.Default else if (last) ImeAction.Done else ImeAction.Next, autoCorrectEnabled = !secret && kind == KeyboardType.Text), keyboardActions = KeyboardActions(onDone = { done() }), visualTransformation = if (secret && !see) PasswordVisualTransformation() else VisualTransformation.None, decorationBox = { f -> Box { if (v.isEmpty()) Txt(hint, 16f, color = t.dim, lines = 1); f() } })
        if (secret) Box(Modifier.press(what = if (see) t("Hide the password") else t("Show the password")) { see = !see }.padding(8.dp)) { Sym(if (see) "eye-slash" else "eye", 21.dp, t.dim) }
        else if (sym != null && v.isNotEmpty()) Box(Modifier.press(what = t("Clear")) { set("") }.padding(4.dp)) { Sym("x-circle.fill", 18.dp, t.faint) } } }
/** Something goes on, and nobody knows how far. */
@Composable fun Ring(size: Dp = 22.dp, color: Color = tones.dim, part: Float? = null) { val a by rememberInfiniteTransition("ring").animateFloat(0f, 360f, infiniteRepeatable(tween(850, easing = LinearEasing)), "a")
    Canvas(Modifier.size(size)) { val w = this.size.minDimension * .11f; val o = Offset(w / 2, w / 2); val s = Size(this.size.width - w, this.size.height - w); drawArc(color.copy(alpha = color.alpha * .25f), 0f, 360f, false, o, s, style = androidx.compose.ui.graphics.drawscope.Stroke(w)); drawArc(color, if (part != null) -90f else a, if (part != null) 360 * part else 90f, false, o, s, style = androidx.compose.ui.graphics.drawscope.Stroke(w, cap = StrokeCap.Round)) } }
/** A line of a list: a sign, words, and something at the end. */
@Composable fun Line(sym: String, color: Color, name: String, sub: String = "", act: (() -> Unit)? = null, end: @Composable () -> Unit = {}) = Row((if (act != null) Modifier.press(deep = .985f, act = act) else Modifier).fillMaxWidth().heightIn(min = 54.dp).padding(horizontal = 14.dp, vertical = 9.dp), Arrangement.spacedBy(13.dp), Alignment.CenterVertically) { Tile(sym, color); Column(Modifier.weight(1f)) { Txt(name, 15.5f, 500); if (sub.isNotEmpty()) Txt(sub, 12.5f, color = tones.dim) }; end() }
@Composable fun Head(s: String) = Txt(s, 13f, 600, tones.dim, m = Modifier.padding(start = 16.dp, top = 10.dp, bottom = 0.dp))

/** The arrow beside something that leads further. */
@Composable fun More() = Sym("caret-right.bold", 14.dp, tones.faint)

/** A bubble: round, and at the last one of somebody a small tail that points to them. */
const val TAIL = 6f
class Bubble(private val mine: Boolean, private val tail: Boolean, private val round: Dp = 19.dp) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline { val d = density.density; val t = TAIL * d; val r = minOf(with(density) { round.toPx() }, size.height / 2, (size.width - t) / 2); val w = size.width; val h = size.height; val b = w - t; val p = Path()
        // (drawn for one's own, at the right; turned round for the others)
        p.moveTo(r, 0f); p.lineTo(b - r, 0f); p.cubicTo(b - r * .45f, 0f, b, r * .45f, b, r); if (tail) { p.lineTo(b, h - 13 * d); p.cubicTo(b, h - 6 * d, b + 2 * d, h - 1.6f * d, b + t, h - .4f * d); p.cubicTo(b + 1 * d, h + .5f * d, b - 5 * d, h - .8f * d, b - 8.5f * d, h - 4.6f * d); p.cubicTo(b - 11 * d, h - 1.6f * d, b - 15 * d, h, b - r - 2 * d, h) } else { p.lineTo(b, h - r); p.cubicTo(b, h - r * .45f, b - r * .45f, h, b - r, h) }
        p.lineTo(r, h); p.cubicTo(r * .45f, h, 0f, h - r * .45f, 0f, h - r); p.lineTo(0f, r); p.cubicTo(0f, r * .45f, r * .45f, 0f, r, 0f); p.close()
        if (!mine) p.transform(Matrix().apply { scale(-1f, 1f); translate(-w, 0f) }); return Outline.Generic(p) }
}
/** The three points of somebody who is writing. */
@Composable fun Dots(color: Color = tones.dim, size: Dp = 8.dp) { val a by rememberInfiniteTransition("dots").animateFloat(0f, 1f, infiniteRepeatable(tween(1150, easing = LinearEasing)), "a")
    Row(horizontalArrangement = Arrangement.spacedBy(size * .55f)) { for (i in 0..2) Box(Modifier.size(size).graphicsLayer { val x = ((a - i * .16f + 1) % 1f); val k = if (x < .5f) kotlin.math.sin(x * 2 * Math.PI).toFloat().coerceAtLeast(0f) else 0f; alpha = .38f + .62f * k; translationY = -k * this.size.height * .38f }.clip(CircleShape).background(color)) } }
fun mix(a: Float, b: Float, k: Float) = a + (b - a) * k
fun near(a: Float, b: Float) = abs(a - b) < .5f
