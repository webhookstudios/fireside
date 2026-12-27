package io.github.webhookstudios.fireside.ui

import android.net.Uri
import androidx.annotation.DrawableRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsDraggedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import coil3.compose.AsyncImagePainter
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.play.CoverProvider

val Edge = 20.dp

@Composable
fun Glyph(@DrawableRes id: Int, label: String?, modifier: Modifier = Modifier, size: Dp = 24.dp, tint: Color = sedge.ink) =
    Icon(painterResource(id), label, modifier.size(size), tint)

@Composable
fun GlyphButton(@DrawableRes id: Int, label: String, modifier: Modifier = Modifier, size: Dp = 24.dp, tint: Color = sedge.ink, enabled: Boolean = true, onClick: () -> Unit) =
    IconButton(onClick, modifier, enabled) { Glyph(id, label, size = size, tint = if (enabled) tint else tint.copy(alpha = 0.35f)) }

/**
 * An album cover, a frame of a video or a channel's logo. Underneath there's always a tile with
 * the first letter, in the same muted tone the car screen uses.
 */
@Composable
fun Cover(art: Uri?, name: String, modifier: Modifier = Modifier, round: Dp = 12.dp, letter: Int = 24, logo: Boolean = false) {
    var shown by remember(art) { mutableStateOf(false) }
    val tone = Color(CoverProvider.tone(name))
    Box(modifier.clip(RoundedCornerShape(round)).background(if (shown && logo) Color(0xFFF8F9F5) else tone), contentAlignment = Alignment.Center) {
        if (!shown) Text(CoverProvider.initial(name), color = lerp(tone, Color(0xFFF8F9F5), 0.9f), fontFamily = YoungSerif, fontSize = letter.sp)
        if (art != null && art.pathSegments.firstOrNull() != "tile") {
            AsyncImage(
                model = art, contentDescription = null,
                modifier = if (logo) Modifier.fillMaxSize().padding(5.dp) else Modifier.fillMaxSize(),
                contentScale = if (logo) ContentScale.Fit else ContentScale.Crop,
                onState = { s -> if (s is AsyncImagePainter.State.Success) shown = true },
            )
        }
    }
}

/** Three small flames that flicker beside whatever is playing. */
@Composable
fun Flicker(burning: Boolean, modifier: Modifier = Modifier, color: Color = sedge.accent) {
    val beat = if (burning) rememberInfiniteTransition(label = "fire").animateFloat(0f, 1f, infiniteRepeatable(tween(1400, easing = LinearEasing), RepeatMode.Restart), label = "beat").value else -1f
    Canvas(modifier) {
        val w = size.width / 4.2f
        for (i in 0..2) {
            val sway = if (beat < 0) 0.45f else 0.55f + 0.45f * kotlin.math.sin((beat * (1 + i % 2) + i * 0.37f) * 2 * Math.PI.toFloat())
            val h = size.height * (if (i == 1) 0.5f + 0.5f * sway else 0.35f + 0.4f * sway)
            val x = size.width / 2 + (i - 1) * w * 1.5f
            // A drop shape: round at the foot, drawn to a point.
            val path = Path().apply {
                moveTo(x, size.height - h)
                cubicTo(x + w * 0.25f, size.height - h * 0.6f, x + w * 0.62f, size.height - h * 0.42f, x + w * 0.5f, size.height - w * 0.42f)
                cubicTo(x + w * 0.4f, size.height, x - w * 0.4f, size.height, x - w * 0.5f, size.height - w * 0.42f)
                cubicTo(x - w * 0.62f, size.height - h * 0.42f, x - w * 0.25f, size.height - h * 0.6f, x, size.height - h)
                close()
            }
            drawPath(path, color)
        }
    }
}

@Composable
fun PageTitle(text: String, modifier: Modifier = Modifier, actions: @Composable RowScope.() -> Unit = {}) {
    Row(modifier.fillMaxWidth().padding(start = Edge, end = 8.dp, top = 14.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.displaySmall)
        actions()
    }
}

@Composable
fun Section(text: String, modifier: Modifier = Modifier, action: String? = null, onAction: () -> Unit = {}) {
    Row(modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = Edge, end = 8.dp, top = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleLarge)
        if (action != null) QuietButton(action, onClick = onAction)
    }
}

@Composable
fun QuietButton(text: String, modifier: Modifier = Modifier, color: Color = sedge.accent, onClick: () -> Unit) =
    Box(modifier.clip(CircleShape).clickable(role = Role.Button, onClick = onClick).heightIn(min = 48.dp).padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
        Text(text, color = color, style = MaterialTheme.typography.labelLarge)
    }

@Composable
fun Pill(
    text: String?,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    filled: Boolean = false,
    label: String? = null,
    enabled: Boolean = true,
    wide: Boolean = false,
    onClick: () -> Unit,
) {
    val bg by animateColorAsState(if (filled) sedge.accentBg else sedge.soft, label = "pill")
    val fg = if (filled) sedge.accentFg else sedge.ink
    // The pill looks 40 dp tall but answers touches over 48.
    Box(
        modifier.clip(CircleShape).clickable(enabled, role = Role.Button, onClick = onClick).heightIn(min = 48.dp)
            .semantics(mergeDescendants = true) { if (label != null) contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Row(
            (if (wide) Modifier.fillMaxWidth() else Modifier).clip(CircleShape).background(bg).heightIn(min = if (wide) 46.dp else 40.dp).padding(horizontal = if (text == null) 10.dp else 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        ) {
            if (icon != null) Glyph(icon, null, size = 20.dp, tint = fg)
            if (text != null) Text(text, color = fg, style = MaterialTheme.typography.labelLarge, maxLines = 1)
        }
    }
}

@Composable
fun Choice(text: String, chosen: Boolean, @DrawableRes icon: Int? = null, label: String? = null, onClick: () -> Unit) {
    val bg by animateColorAsState(if (chosen) sedge.tint else sedge.soft, label = "choice")
    Box(Modifier.clip(CircleShape).clickable(role = Role.Tab, onClick = onClick).semantics { selected = chosen; if (label != null) contentDescription = label }.heightIn(min = 48.dp), contentAlignment = Alignment.Center) {
        Row(
            Modifier.clip(CircleShape).background(bg).heightIn(min = 36.dp).padding(horizontal = 14.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (icon != null) Glyph(icon, null, size = 16.dp)
            Text(text, style = MaterialTheme.typography.labelLarge, color = if (chosen) sedge.ink else sedge.muted, maxLines = 1)
        }
    }
}

@Composable
fun BackBar(title: String, go: Go, actions: @Composable RowScope.() -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(start = 6.dp, end = 8.dp, top = 6.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        GlyphButton(R.drawable.ph_arrow_left, "Back") { go.back() }
        Text(title, Modifier.weight(1f).padding(start = 6.dp).semantics { heading() }, style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
        actions()
    }
}

@Composable
fun PickRow(text: String, chosen: Boolean, @DrawableRes icon: Int? = null, about: String? = null, tint: Color = sedge.ink, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth().clickable(onClick = onClick).heightIn(min = 52.dp).padding(horizontal = 24.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) Glyph(icon, null, Modifier.padding(end = 18.dp), size = 22.dp, tint = if (tint == sedge.ink) sedge.muted else tint)
        Column(Modifier.weight(1f)) {
            Text(text, style = MaterialTheme.typography.bodyLarge, color = if (chosen) sedge.accent else tint)
            if (about != null) Text(about, style = MaterialTheme.typography.bodySmall, color = sedge.muted)
        }
        if (chosen) Glyph(R.drawable.ph_check, "Chosen", size = 20.dp, tint = sedge.accent)
    }
}

/** A menu that rises from the bottom, about one thing. */
@Composable
fun Menu(title: String, about: String? = null, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    ModalBottomSheet(onClose, containerColor = sedge.popover) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 20.dp)) {
            Text(title, Modifier.fillMaxWidth().padding(horizontal = 24.dp), style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (about != null) Text(about, Modifier.padding(horizontal = 24.dp, vertical = 2.dp), style = MaterialTheme.typography.bodySmall, color = sedge.muted)
            Spacer(Modifier.height(8.dp))
            content()
        }
    }
}

/** Asks for a line of text, such as a playlist's name. */
@Composable
fun Asking(title: String, hint: String, button: String, first: String = "", about: String? = null, onClose: () -> Unit, onDone: (String) -> Unit) {
    var text by rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue(first, TextRange(0, first.length))) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    val done = { if (text.text.isNotBlank()) { onClose(); onDone(text.text.trim()) } }
    AlertDialog(
        onDismissRequest = onClose, containerColor = sedge.popover,
        title = { Text(title, style = MaterialTheme.typography.titleLarge) },
        text = {
            Column {
                if (about != null) Text(about, Modifier.padding(bottom = 12.dp), style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
                Field(text, hint, Modifier.focusRequester(focus), onDone = done) { text = it }
            }
        },
        confirmButton = { QuietButton(button, onClick = done) },
        dismissButton = { QuietButton("Cancel", color = sedge.muted, onClick = onClose) },
    )
}

@Composable
fun Field(value: TextFieldValue, hint: String, modifier: Modifier = Modifier, action: ImeAction = ImeAction.Done, web: Boolean = false, onDone: () -> Unit = {}, onChange: (TextFieldValue) -> Unit) = BasicTextField(
    value, onChange, modifier.fillMaxWidth(), singleLine = true,
    textStyle = MaterialTheme.typography.bodyLarge.copy(color = sedge.ink), cursorBrush = SolidColor(sedge.accent),
    keyboardOptions = KeyboardOptions(imeAction = action, keyboardType = if (web) KeyboardType.Uri else KeyboardType.Text, capitalization = if (web) KeyboardCapitalization.None else KeyboardCapitalization.Sentences),
    keyboardActions = KeyboardActions(onDone = { onDone() }),
    decorationBox = { field ->
        Box(Modifier.clip(RoundedCornerShape(14.dp)).background(sedge.soft).heightIn(min = 50.dp).padding(horizontal = 16.dp), contentAlignment = Alignment.CenterStart) {
            if (value.text.isEmpty()) Text(hint, color = sedge.muted, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            field()
        }
    },
)

/** A slim slider with a small knob. */
@Composable
fun Slim(value: Float, label: String, modifier: Modifier = Modifier, state: String = "", enabled: Boolean = true, full: Color = sedge.accent, empty: Color = sedge.soft, onDone: () -> Unit = {}, onChange: (Float) -> Unit) {
    val touch = remember { MutableInteractionSource() }
    val dragging by touch.collectIsDraggedAsState()
    val thick by animateDpAsState(if (dragging) 6.dp else 4.dp, label = "bar")
    val knob by animateDpAsState(if (dragging) 18.dp else 12.dp, label = "knob")
    Slider(
        value = value.coerceIn(0f, 1f), onValueChange = onChange, onValueChangeFinished = onDone, enabled = enabled, interactionSource = touch,
        modifier = modifier.fillMaxWidth().height(36.dp).semantics { contentDescription = label; stateDescription = state },
        thumb = { Box(Modifier.size(18.dp), contentAlignment = Alignment.Center) { Box(Modifier.size(knob).clip(CircleShape).background(full)) } },
        track = { s ->
            Box(Modifier.fillMaxWidth().height(thick).drawBehind {
                val r = CornerRadius(size.height / 2)
                drawRoundRect(empty, cornerRadius = r)
                drawRoundRect(full, size = Size(size.width * s.value, size.height), cornerRadius = r)
            })
        },
    )
}

/** How far along something is, as a line. */
@Composable
fun Bar(part: Float, modifier: Modifier = Modifier, full: Color = sedge.accent, empty: Color = sedge.soft) = Canvas(modifier) {
    drawRect(empty)
    drawRect(full, size = Size(size.width * part.coerceIn(0f, 1f), size.height))
}

@Composable
fun SearchField(value: String, hint: String, modifier: Modifier = Modifier, onChange: (String) -> Unit, onSearch: () -> Unit) {
    val focus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    BasicTextField(
        value, onChange, modifier.fillMaxWidth(), singleLine = true,
        textStyle = MaterialTheme.typography.bodyLarge.copy(color = sedge.ink), cursorBrush = SolidColor(sedge.accent),
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { keyboard?.hide(); focus.clearFocus(); onSearch() }),
        decorationBox = { field ->
            Row(Modifier.clip(RoundedCornerShape(16.dp)).background(sedge.soft).height(52.dp).padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Glyph(R.drawable.ph_magnifying_glass, null, size = 20.dp, tint = sedge.muted)
                Box(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                    if (value.isEmpty()) Text(hint, color = sedge.muted, style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    field()
                }
                if (value.isNotEmpty()) GlyphButton(R.drawable.ph_x, "Clear", size = 18.dp, tint = sedge.muted) { onChange("") }
            }
        },
    )
}

@Composable
fun Quiet(@DrawableRes icon: Int, title: String, text: String, modifier: Modifier = Modifier, inList: Boolean = false, actions: @Composable ColumnScope.() -> Unit = {}) {
    // A page of its own scrolls, for a phone on its side or large text; inside a list, the list does.
    Column((if (inList) modifier else modifier.verticalScroll(rememberScrollState())).fillMaxWidth().padding(horizontal = 36.dp, vertical = 44.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Glyph(icon, null, size = 38.dp, tint = sedge.accent)
        Text(title, Modifier.padding(top = 14.dp), style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
        Text(text, Modifier.padding(top = 6.dp, bottom = 14.dp), style = MaterialTheme.typography.bodyMedium, color = sedge.muted, textAlign = TextAlign.Center)
        actions()
    }
}

/** What to show while a page has nothing yet: a spinner, or what went wrong with a way on. */
@Composable
fun Waiting(state: Loaded<*>, modifier: Modifier = Modifier) {
    val problem = state.problem
    if (problem != null && !state.busy) {
        Quiet(R.drawable.ph_wifi_slash, "That didn't load", problem, modifier) { Pill("Try again", icon = R.drawable.ph_arrow_clockwise) { state.again() } }
    } else {
        Box(modifier.fillMaxWidth().padding(56.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator(color = sedge.accent, strokeWidth = 3.dp) }
    }
}

@Composable
fun Rule(modifier: Modifier = Modifier) = Box(modifier.fillMaxWidth().padding(horizontal = Edge).height(1.dp).background(sedge.line.copy(alpha = 0.6f)))

/** Skip back or forward: a turning arrow with the seconds inside. */
@Composable
fun SkipButton(seconds: Int, back: Boolean, size: Dp = 56.dp, ink: Color = sedge.ink, onClick: () -> Unit) {
    var turns by remember { mutableStateOf(0) }
    val turn by animateFloatAsState(turns * (if (back) -30f else 30f), tween(260, easing = FastOutSlowInEasing), finishedListener = { turns = 0 }, label = "skip")
    Box(
        Modifier.size(size).clip(CircleShape).clickable(role = Role.Button) { turns = 1; onClick() }
            .semantics(mergeDescendants = true) { contentDescription = if (back) "Back $seconds seconds" else "Forward $seconds seconds" },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(size * 0.66f)) {
            val s = this.size.minDimension
            val w = s * 0.066f
            val r = s / 2 - w * 1.4f
            // The arrow ends at the top, pointing the way time moves.
            val top = -90f + turn
            drawArc(ink, top + (if (back) -58f else 58f), if (back) -302f else 302f, false, Offset(center.x - r, center.y - r), Size(r * 2, r * 2), style = Stroke(w, cap = StrokeCap.Round))
            val a = Math.toRadians(top.toDouble())
            val way = a + if (back) -Math.PI / 2 else Math.PI / 2
            fun from(p: Offset, angle: Double, far: Float) = Offset(p.x + far * kotlin.math.cos(angle).toFloat(), p.y + far * kotlin.math.sin(angle).toFloat())
            val tip = from(from(center, a, r), way, s * 0.05f)
            for (side in listOf(0.75, -0.75)) drawLine(ink, tip, from(tip, way + Math.PI + side, s * 0.17f), w, StrokeCap.Round)
        }
        Text("$seconds", color = ink, style = MaterialTheme.typography.labelMedium.steady, fontSize = with(LocalDensity.current) { (size * 0.21f).toSp() })
    }
}

@Suppress("unused")
val FadeDown @Composable get() = Brush.verticalGradient(listOf(Color.Transparent, sedge.page))

val ListEnd = PaddingValues(bottom = 28.dp)
