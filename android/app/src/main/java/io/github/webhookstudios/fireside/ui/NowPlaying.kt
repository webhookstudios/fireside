package io.github.webhookstudios.fireside.ui

import android.os.SystemClock
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Playlist
import io.github.webhookstudios.fireside.play.Lineup
import io.github.webhookstudios.fireside.play.PlaybackService
import io.github.webhookstudios.fireside.play.clock
import kotlinx.coroutines.delay

private val coverName: Now.() -> String = { album.ifEmpty { title } }

@Composable
fun MiniPlayer(now: Now, drag: Modifier, onOpen: () -> Unit) {
    val skip = rememberSettings().skip
    Column(Modifier.fillMaxWidth().then(drag).clickable(onClickLabel = "Open player", onClick = onOpen)) {
        Bar(if (now.duration > 0 && !now.live) rememberPosition().value.toFloat() / now.duration else 0f, Modifier.fillMaxWidth().height(2.dp))
        Row(Modifier.padding(start = 12.dp, end = 6.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Cover(now.art, now.coverName(), if (now.video && !now.live) Modifier.size(72.dp, 44.dp) else Modifier.size(46.dp), round = 9.dp, letter = 20, logo = now.live)
            Column(Modifier.weight(1f).padding(start = 12.dp, end = 4.dp)) {
                Text(now.title, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    now.problem ?: now.artist.ifEmpty { if (now.video) "Video" else "" }, style = MaterialTheme.typography.bodySmall,
                    color = if (now.problem != null) MaterialTheme.colorScheme.error else sedge.muted, maxLines = 1, overflow = TextOverflow.Ellipsis,
                )
            }
            if (now.video && !now.live) SkipButton(skip, back = true, size = 48.dp) { PlayerLink.back() }
            PlayGlyph(now, 48.dp, plain = true)
            if (now.video) GlyphButton(R.drawable.ph_x, "Close", size = 20.dp, tint = sedge.muted) { PlayerLink.stop() }
            else GlyphButton(R.drawable.ph_skip_forward_fill, "Next song", size = 22.dp, enabled = now.next) { PlayerLink.next() }
        }
    }
}

@Composable
fun PlayGlyph(now: Now, size: Dp, plain: Boolean = false, ink: Color = if (plain) sedge.ink else sedge.accentFg, back: Color = if (plain) Color.Transparent else sedge.accentBg) {
    val going = now.wantsToPlay
    val press by animateFloatAsState(if (going) 1f else 0.96f, spring(dampingRatio = 0.5f), label = "play")
    Box(
        Modifier.size(size).scale(if (plain) 1f else press).clip(CircleShape).background(back)
            .clickable(role = Role.Button) { PlayerLink.toggle() }.semantics { contentDescription = if (going) "Pause" else if (now.ended) "Play again" else "Play" },
        contentAlignment = Alignment.Center,
    ) {
        val inner = if (plain) 24.dp else size * 0.42f
        when {
            now.loading -> CircularProgressIndicator(Modifier.size(size * 0.42f), color = ink, strokeWidth = 2.5.dp)
            now.ended -> Glyph(R.drawable.ph_arrow_counter_clockwise, null, size = inner, tint = ink)
            else -> Glyph(if (going) R.drawable.ph_pause_fill else R.drawable.ph_play_fill, null, size = inner, tint = ink)
        }
    }
}

/** The full player for music. Videos have [VideoActivity]. */
@Composable
fun NowPlaying(now: Now, drag: Modifier, open: Boolean, onClose: () -> Unit, onGo: ((Go) -> Unit) -> Unit) {
    BackHandler(open, onClose)
    val settings = rememberSettings()
    var sheet by remember { mutableStateOf("") }
    BoxWithConstraints(Modifier.fillMaxSize().background(sedge.page).then(drag).clickable(remember { MutableInteractionSource() }, null) {}) {
        if (settings.backdrop != "plain") Hearth(now.playing, Modifier.fillMaxSize().alpha(if (sedge.dark) 0.8f else 0.55f), embers = settings.backdrop == "embers")
        val sideways = maxWidth > maxHeight
        val art = if (sideways) minOf(maxHeight - 110.dp, maxWidth * 0.38f) else minOf(maxWidth - 72.dp, maxHeight * 0.42f, 420.dp)
        // A folded phone's cover screen or half a screen: too narrow for the buttons beside the cover, too low for them under it.
        val small = if (sideways) maxWidth - art - 80.dp < BUTTONS else maxHeight < 580.dp
        Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing)) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                GlyphButton(R.drawable.ph_caret_down, "Close player", onClick = onClose)
                // As wide as the button on the other side, so the words stay in the middle.
                Spacer(Modifier.width(48.dp))
                Text(whence(now), Modifier.weight(1f), style = MaterialTheme.typography.labelMedium, color = sedge.muted, textAlign = TextAlign.Center, maxLines = 1, overflow = TextOverflow.Ellipsis)
                GlyphButton(R.drawable.ph_screencast, if (now.tv.isEmpty()) "Play on a TV or speaker" else "Playing on ${now.tv}. Change", tint = if (now.tv.isEmpty()) sedge.ink else sedge.accent) { sheet = "tv" }
                GlyphButton(R.drawable.ph_queue, "Queue") { onGo { it.to("queue") } }
            }
            val grow by animateFloatAsState(if (now.wantsToPlay) 1f else 0.93f, spring(dampingRatio = 0.7f, stiffness = 260f), label = "cover")
            if (small) Column(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 520.dp).padding(horizontal = 24.dp).padding(bottom = 8.dp)) {
                BoxWithConstraints(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.CenterStart) {
                    val side = minOf(maxHeight - 8.dp, maxWidth * 0.42f)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        if (side >= 40.dp) Cover(now.art, now.coverName(), Modifier.padding(end = 16.dp).size(side).scale(grow), round = 16.dp, letter = 48)
                        Heading(now, onGo, Modifier.weight(1f), lines = if (side < 72.dp) 1 else 2)
                    }
                }
                Controls(now, { sheet = it }, onGo, roomy = false)
            } else if (sideways) Row(Modifier.weight(1f).padding(horizontal = 24.dp), verticalAlignment = Alignment.CenterVertically) {
                Cover(now.art, now.coverName(), Modifier.size(art).scale(grow), round = 24.dp, letter = 100)
                Column(Modifier.weight(1f).padding(start = 32.dp), verticalArrangement = Arrangement.Center) { Heading(now, onGo); Controls(now, { sheet = it }, onGo, roomy = false) }
            } else Column(Modifier.weight(1f).fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                Spacer(Modifier.weight(0.6f))
                Cover(now.art, now.coverName(), Modifier.size(art).scale(grow), round = 24.dp, letter = 120)
                Spacer(Modifier.weight(0.8f))
                Column(Modifier.widthIn(max = 520.dp).padding(horizontal = 26.dp)) { Heading(now, onGo); Controls(now, { sheet = it }, onGo, roomy = true) }
                Spacer(Modifier.weight(0.5f))
            }
        }
    }
    when (sheet) {
        "speed" -> ModalBottomSheet({ sheet = "" }, containerColor = sedge.popover) { SpeedPicker(now, "Songs start at normal speed again when you play something else.") }
        "sleep" -> ModalBottomSheet({ sheet = "" }, containerColor = sedge.popover) { SleepPicker(now) { sheet = "" } }
        "tv" -> ModalBottomSheet({ sheet = "" }, containerColor = sedge.popover) { TvPicker(now) { sheet = "" } }
        "add" -> AddToPlaylist(listOf(now.loc)) { sheet = "" }
    }
}

private fun whence(now: Now) = when (now.from.substringBefore('/')) {
    "album" -> now.album
    "artist", "playlist" -> Lineup.name(now.from)
    "songs" -> "All songs"
    else -> ""
}

/** The room the row around the play button needs at full size. */
private val BUTTONS = 302.dp

@Composable
private fun Heading(now: Now, onGo: ((Go) -> Unit) -> Unit, modifier: Modifier = Modifier, lines: Int = 2) {
    val track = rememberShelf().find(now.loc)
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            AnimatedContent(now.title, transitionSpec = { fadeIn() togetherWith fadeOut() }, label = "title") { title ->
                Text(title, Modifier.fillMaxWidth(), style = MaterialTheme.typography.headlineSmall, maxLines = lines, overflow = TextOverflow.Ellipsis)
            }
            Text(
                now.artist,
                Modifier.clip(MaterialTheme.shapes.small).then(if (track != null) Modifier.clickable(onClickLabel = "Open artist") { onGo { it.artist(track.artist) } } else Modifier).padding(vertical = 8.dp),
                style = MaterialTheme.typography.titleSmall, color = sedge.accent, maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
        }
        Heart(now)
    }
}

@Composable
private fun Controls(now: Now, onSheet: (String) -> Unit, onGo: ((Go) -> Unit) -> Unit, roomy: Boolean) = BoxWithConstraints {
    val settings = rememberSettings()
    // Smaller on a narrow screen, so nothing is squeezed or cut off.
    val fit = (maxWidth / BUTTONS).coerceIn(0.5f, 1f)
    val tool = minOf(68.dp, maxWidth / 4)
    Column {
    if (now.problem != null) Text(now.problem, Modifier.fillMaxWidth().padding(bottom = 6.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.error)
    SeekBar(now)
    Spacer(Modifier.height(if (roomy) 12.dp else 2.dp))
    // The play button sits exactly in the middle, with the same on either side.
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            GlyphButton(R.drawable.ph_shuffle, if (now.shuffle) "Turn shuffle off" else "Shuffle", Modifier.size(52.dp * fit), size = 23.dp, tint = if (now.shuffle) sedge.accent else sedge.muted) { PlayerLink.shuffle() }
            GlyphButton(R.drawable.ph_skip_back_fill, "Previous song", Modifier.size(56.dp * fit), size = 27.dp * fit) { PlayerLink.previous() }
            Spacer(Modifier.width(4.dp))
        }
        PlayGlyph(now, 78.dp * fit)
        Row(Modifier.weight(1f), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
            Spacer(Modifier.width(4.dp))
            GlyphButton(R.drawable.ph_skip_forward_fill, "Next song", Modifier.size(56.dp * fit), size = 27.dp * fit, enabled = now.next) { PlayerLink.next() }
            GlyphButton(
                if (now.repeat == Player.REPEAT_MODE_ONE) R.drawable.ph_repeat_once else R.drawable.ph_repeat,
                when (now.repeat) { Player.REPEAT_MODE_ONE -> "Repeating this song. Turn repeat off"; Player.REPEAT_MODE_ALL -> "Repeating all. Repeat this song"; else -> "Repeat all" },
                Modifier.size(52.dp * fit), size = 23.dp, tint = if (now.repeat != Player.REPEAT_MODE_OFF) sedge.accent else sedge.muted,
            ) { PlayerLink.repeat() }
        }
    }
    Spacer(Modifier.height(if (roomy) 20.dp else 2.dp))
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        Tool(sleepLeft(now), "Sleep timer", if (now.sleeping) R.drawable.ph_moon_fill else R.drawable.ph_moon, now.sleeping, tool) { onSheet("sleep") }
        // Neither reaches a TV or speaker.
        val here = now.tv.isEmpty()
        Tool("Sound", "Equalizer", R.drawable.ph_sliders_horizontal, settings.eq_on && here, tool, here) { onGo { it.to("equalizer") } }
        Tool(PlaybackService.speedName(now.speed), "Speed", null, now.speed != 1f && here, tool, here) { onSheet("speed") }
        Tool("Add", "Add to a playlist", R.drawable.ph_list_plus, false, tool) { onSheet("add") }
    }
    }
}

const val LIKED = "Favorites"

/** Favorite songs are a playlist like any other, so they can be played and rearranged like one. */
@Composable
private fun Heart(now: Now) {
    val liked = rememberLoaded("playlists") { Fireside.get<List<Playlist>>("playlists") }.value?.firstOrNull { it.name == LIKED }?.items.orEmpty()
    val on = now.loc in liked
    GlyphButton(if (on) R.drawable.ph_heart_fill else R.drawable.ph_heart, if (on) "Remove from Favorites" else "Add to Favorites", tint = if (on) sedge.accent else sedge.ink) {
        doing { if (on) Fireside.act("playlist_save", "name" to LIKED, "items" to liked - now.loc) else { Fireside.act("playlist_add", "name" to LIKED, "items" to listOf(now.loc)); say("Added to Favorites") } }
    }
}

@Composable
fun sleepLeft(now: Now): String {
    if (now.sleepEnd) return "At end"
    if (now.sleepAt == 0L) return "Sleep"
    var left by remember(now.sleepAt) { mutableLongStateOf(now.sleepAt - SystemClock.elapsedRealtime()) }
    LaunchedEffect(now.sleepAt) {
        while (left > 0) {
            left = now.sleepAt - SystemClock.elapsedRealtime()
            delay(1000)
        }
    }
    return clock(left)
}

@Composable
private fun Tool(text: String, label: String, icon: Int?, lit: Boolean, width: Dp, enabled: Boolean = true, onClick: () -> Unit) {
    val tint = if (lit) sedge.accent else sedge.ink
    Column(
        Modifier.alpha(if (enabled) 1f else 0.38f).clip(MaterialTheme.shapes.medium).clickable(enabled, role = Role.Button, onClick = onClick).widthIn(min = width).heightIn(min = 56.dp).padding(horizontal = if (width < 68.dp) 0.dp else 6.dp, vertical = 6.dp)
            .semantics(mergeDescendants = true) { contentDescription = "$label, $text" },
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        Box(Modifier.height(26.dp), contentAlignment = Alignment.Center) { if (icon != null) Glyph(icon, null, size = 23.dp, tint = tint) else Text(text, style = MaterialTheme.typography.titleMedium.steady, color = tint) }
        Text(if (icon != null) text else label, style = MaterialTheme.typography.labelSmall.steady, color = if (lit) sedge.accent else sedge.muted, maxLines = 1)
    }
}

/** The time follows the finger, and playback jumps on release. */
@Composable
fun SeekBar(now: Now, ink: Color = sedge.muted, full: Color = sedge.accent, empty: Color = sedge.soft, onHold: (Boolean) -> Unit = {}) {
    val at by rememberPosition()
    val length = now.duration
    var held by remember { mutableFloatStateOf(-1f) }
    val shown = if (held >= 0) (held * length).toLong() else at
    Column {
        Slim(
            if (length > 0) shown.toFloat() / length else 0f, "Position", state = "${clock(shown)} of ${clock(length)}", enabled = length > 0, full = full, empty = empty,
            onDone = { if (held >= 0) PlayerLink.seek((held * length).toLong()); held = -1f; onHold(false) },
        ) { if (held < 0) onHold(true); held = it }
        Row(Modifier.fillMaxWidth().padding(horizontal = 2.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(clock(shown), style = MaterialTheme.typography.labelSmall.steady, color = ink)
            Text(if (length > 0) "-" + clock(length - shown) else "", style = MaterialTheme.typography.labelSmall.steady, color = ink)
        }
    }
}

@Composable
fun SpeedPicker(now: Now, about: String) {
    val set = { x: Float -> PlayerLink.speed((Math.round(x * 20) / 20f).coerceIn(0.25f, 3f)) }
    Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp).padding(bottom = 28.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Text("Speed", style = MaterialTheme.typography.titleLarge)
        Row(Modifier.padding(vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Pill("−", label = "Slower") { set(now.speed - 0.05f) }
            Text(PlaybackService.speedName(now.speed), Modifier.width(128.dp), style = MaterialTheme.typography.displaySmall, textAlign = TextAlign.Center)
            Pill("+", label = "Faster") { set(now.speed + 0.05f) }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) { PlaybackService.SPEEDS.forEach { s -> Choice(PlaybackService.speedName(s), kotlin.math.abs(now.speed - s) < 0.01f) { set(s) } } }
        Text(about, Modifier.padding(top = 12.dp), style = MaterialTheme.typography.bodySmall, color = sedge.muted, textAlign = TextAlign.Center)
    }
}

@Composable
fun SleepPicker(now: Now, onClose: () -> Unit) = Column(Modifier.padding(bottom = 20.dp)) {
    Text("Sleep timer", Modifier.padding(horizontal = 24.dp).padding(bottom = 6.dp), style = MaterialTheme.typography.titleLarge)
    if (now.sleeping) PickRow("Turn off", false) { PlayerLink.sleep(0); onClose() }
    if (!now.live) PickRow(if (now.video) "When this video ends" else "When this song ends", now.sleepEnd) { PlayerLink.sleep(PlaybackService.AT_END); onClose() }
    listOf(10, 20, 30, 45, 60, 90).forEach { m -> PickRow(if (m == 60) "In 1 hour" else if (m == 90) "In an hour and a half" else "In $m minutes", false) { PlayerLink.sleep(m); onClose() } }
}
