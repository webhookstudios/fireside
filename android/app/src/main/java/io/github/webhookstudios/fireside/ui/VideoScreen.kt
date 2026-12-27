package io.github.webhookstudios.fireside.ui

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Rect
import android.media.AudioManager
import android.os.Build
import android.provider.Settings.System as Phone
import android.view.SurfaceView
import android.view.accessibility.AccessibilityManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.media3.common.C
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.common.text.CueGroup
import androidx.media3.session.MediaController
import androidx.media3.ui.CaptionStyleCompat
import androidx.media3.ui.SubtitleView
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.play.PlaybackService
import io.github.webhookstudios.fireside.play.clock
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

private val Pale = Color(0xFFF8F9F5)
private val Veil = Color.Black.copy(alpha = 0.55f)

/** Something the finger is changing, shown in the middle while it does. */
private class Hint(val icon: Int?, val text: String, val part: Float? = null)

@Composable
fun VideoScreen(small: Boolean, canShrink: Boolean, onBack: () -> Unit, onShrink: () -> Unit, onRotate: () -> Unit, onSound: () -> Unit, onPlaced: (Rect) -> Unit) {
    val now by rememberNow()
    val settings = rememberSettings()
    val player by PlayerLink.player.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val tracks = rememberTracks(player)
    val bars = remember { SnackbarHostState() }
    var shown by remember { mutableStateOf(true) }
    var locked by remember { mutableStateOf(false) }
    var holding by remember { mutableStateOf(false) }
    var panel by remember { mutableStateOf("") }
    var hint by remember { mutableStateOf<Hint?>(null) }
    val away = now.tv.isNotEmpty()
    val view = remember { SurfaceView(context) }
    val snap = rememberSnapshot(view, player, now)
    // Someone using a screen reader can't tap an empty screen to bring the buttons back.
    val reader = remember { context.getSystemService(AccessibilityManager::class.java).isTouchExplorationEnabled }
    LaunchedEffect(shown, now.playing, holding, panel, locked, away) {
        if (shown && !away && now.playing && !holding && panel.isEmpty() && !reader) {
            delay(3600)
            shown = false
        }
    }
    // A new video or channel says its name.
    LaunchedEffect(now.media) { if (!small) shown = true }
    LaunchedEffect(now.ended, now.problem, away) { if (now.ended || now.problem != null || away) shown = true }
    LaunchedEffect(now.media, tracks) { missing(tracks)?.let { say(it) } }
    LaunchedEffect(small) { if (small) panel = "" }
    // Nothing came of it, such as a file that's gone: the notice says why, then the way back opens.
    LaunchedEffect(player, now.active) {
        if (player != null && !now.active) {
            delay(5000)
            onBack()
        }
    }
    ShowNotices(bars)
    BackHandler { if (locked) shown = true else if (panel.isNotEmpty()) panel = "" else onBack() }

    BoxWithConstraints(Modifier.fillMaxSize().background(Color.Black).clipToBounds(), contentAlignment = Alignment.Center) {
        val screen = maxWidth / maxHeight
        val sideways = maxWidth > maxHeight
        var last by remember { mutableFloatStateOf(0f) }
        if (now.shape > 0) last = now.shape
        val shape = if (last > 0) last else screen
        val across = when (settings.fit) {
            "fill" -> maxWidth to maxHeight
            "cover" -> if (shape > screen) maxHeight * shape to maxHeight else maxWidth to maxWidth / shape
            else -> if (shape > screen) maxWidth to maxWidth / shape else maxHeight * shape to maxHeight
        }
        Picture(view, player, Modifier.requiredSize(across.first, across.second).onGloballyPositioned { at -> at.boundsInWindow().let { onPlaced(Rect(it.left.roundToInt(), it.top.roundToInt(), it.right.roundToInt(), it.bottom.roundToInt())) } })
        val noPicture = !tracks.isEmpty && tracks.groups.none { it.type == C.TRACK_TYPE_VIDEO && it.isSelected } && !now.loading
        // Until the new picture comes, black instead of the one before it.
        if (now.shape <= 0 && !noPicture && !away) Box(Modifier.fillMaxSize().background(Color.Black))
        if (now.loading && (small || !shown || locked)) CircularProgressIndicator(Modifier.size(if (small) 28.dp else 44.dp), color = Pale, strokeWidth = 3.dp)
        if (noPicture || away) {
            Hearth(now.playing, Modifier.fillMaxSize().background(sedge.page))
            if (!small) Column(Modifier.padding(horizontal = 40.dp).padding(bottom = 210.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                if (away && !sideways) Glyph(R.drawable.ph_television_simple, null, Modifier.padding(bottom = 14.dp), size = 44.dp, tint = sedge.accent)
                Text(now.title, style = MaterialTheme.typography.headlineSmall, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(if (away) "Playing on ${now.tv}" else "Sound only", Modifier.padding(top = 4.dp), style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
            }
        }
        Words(player, settings.sub_size, if (small) 0.02f else if (shown && !locked) (if (sideways) 0.26f else 0.17f) else 0.06f)
        if (small) return@BoxWithConstraints

        Touch(
            now, locked, settings.swipes, settings.skip,
            onTap = { shown = !shown || away },
            onHint = { hint = it },
            onFit = { cover -> doing { Fireside.set("fit" to if (cover) "cover" else "contain") } },
        )

        hint?.let { h ->
            Row(Modifier.align(Alignment.TopCenter).windowInsetsPadding(WindowInsets.safeDrawing).padding(top = 26.dp).clip(CircleShape).background(Color.Black.copy(alpha = 0.7f)).padding(horizontal = 18.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                if (h.icon != null) Glyph(h.icon, null, size = 20.dp, tint = Pale)
                if (h.part != null) Bar(h.part, Modifier.clip(CircleShape).size(120.dp, 4.dp), full = sedge.accent, empty = Pale.copy(alpha = 0.25f))
                Text(h.text, color = Pale, style = MaterialTheme.typography.labelLarge.steady)
            }
        }

        AnimatedVisibility(shown && locked, Modifier.align(Alignment.BottomCenter).windowInsetsPadding(WindowInsets.safeDrawing).padding(bottom = 28.dp), enter = fadeIn(), exit = fadeOut()) {
            Row(Modifier.clip(CircleShape).background(Veil).clickable { locked = false }.heightIn(min = 52.dp).padding(horizontal = 22.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Glyph(R.drawable.ph_lock_simple, null, size = 20.dp, tint = Pale)
                Text("Tap to unlock", color = Pale, style = MaterialTheme.typography.labelLarge)
            }
        }

        AnimatedVisibility(shown && !locked, enter = fadeIn(), exit = fadeOut()) {
            // A light shade over everything, so the buttons show on a white picture too.
            Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.34f))) {
                Box(Modifier.align(Alignment.TopCenter).fillMaxWidth().background(Brush.verticalGradient(listOf(Color.Black.copy(alpha = 0.5f), Color.Transparent)))) {
                    Row(Modifier.windowInsetsPadding(WindowInsets.safeDrawing).padding(start = 8.dp, end = 8.dp, top = 6.dp, bottom = 30.dp), verticalAlignment = Alignment.CenterVertically) {
                        GlyphButton(R.drawable.ph_arrow_left, "Back", tint = Pale, onClick = onBack)
                        Column(Modifier.weight(1f).padding(horizontal = 8.dp)) {
                            Text(now.title, color = Pale, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            if (now.live) Text(now.artist, color = Pale.copy(alpha = 0.75f), style = MaterialTheme.typography.bodySmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        if (now.live) Text("LIVE", Modifier.padding(end = 6.dp).clip(RoundedCornerShape(6.dp)).background(Color(0xFFC0392B)).padding(horizontal = 8.dp, vertical = 3.dp), color = Color.White, style = MaterialTheme.typography.labelSmall)
                        GlyphButton(R.drawable.ph_screencast, if (away) "Playing on ${now.tv}. Change" else "Play on a TV or speaker", tint = if (away) sedge.accent else Pale) { panel = "tv" }
                        if (!away) GlyphButton(R.drawable.ph_subtitles, "Subtitles", tint = Pale) { panel = "subtitles" }
                        if (canShrink && !away) GlyphButton(R.drawable.ph_picture_in_picture, "Small window", tint = Pale, onClick = onShrink)
                        GlyphButton(R.drawable.ph_dots_three_vertical, "More", tint = Pale) { panel = "more" }
                    }
                }

                // The play button is the exact middle of the screen.
                Column(Modifier.align(Alignment.Center), horizontalAlignment = Alignment.CenterHorizontally) {
                    Row(Modifier.widthIn(max = 520.dp).fillMaxWidth().padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                        Row(Modifier.weight(1f), horizontalArrangement = Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
                            GlyphButton(R.drawable.ph_skip_back_fill, if (now.live) "Previous channel" else "Previous video", Modifier.size(52.dp), size = 25.dp, tint = Pale, enabled = now.previous) { PlayerLink.previous() }
                            if (!now.live) SkipButton(settings.skip, back = true, size = 60.dp, ink = Pale) { PlayerLink.back() }
                        }
                        PlayGlyph(now, 76.dp, ink = sedge.accentFg, back = sedge.accentBg)
                        Row(Modifier.weight(1f), horizontalArrangement = Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
                            if (!now.live) SkipButton(settings.skip, back = false, size = 60.dp, ink = Pale) { PlayerLink.forward() }
                            GlyphButton(R.drawable.ph_skip_forward_fill, if (now.live) "Next channel" else "Next video", Modifier.size(52.dp), size = 25.dp, tint = Pale, enabled = now.next) { PlayerLink.next() }
                        }
                    }
                }
                now.problem?.let {
                    Text(it, Modifier.align(Alignment.Center).padding(top = 150.dp).padding(horizontal = 28.dp).clip(RoundedCornerShape(14.dp)).background(Color.Black.copy(alpha = 0.7f)).padding(horizontal = 16.dp, vertical = 10.dp), color = Pale, style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center)
                }

                Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = 0.6f))))) {
                    Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing).padding(start = 20.dp, end = 20.dp, top = 30.dp, bottom = 8.dp)) {
                        if (!now.live && now.duration > 0) SeekBar(now, ink = Pale.copy(alpha = 0.85f), full = sedge.accent, empty = Pale.copy(alpha = 0.28f), onHold = { holding = it })
                        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                            GlyphButton(R.drawable.ph_lock_simple_open, "Lock the screen", size = 22.dp, tint = Pale) { locked = true }
                            GlyphButton(R.drawable.ph_device_rotate, "Rotate", size = 22.dp, tint = Pale, onClick = onRotate)
                            if (!away) GlyphButton(R.drawable.ph_camera, "Snapshot", size = 22.dp, tint = Pale, onClick = snap)
                            if (!away) GlyphButton(R.drawable.ph_headphones, "Listen in the background", size = 22.dp, tint = Pale, onClick = onSound)
                            Spacer(Modifier.weight(1f))
                            if (!now.live && !away) Box(Modifier.clip(CircleShape).clickable(onClickLabel = "Change speed") { panel = "speed" }.heightIn(min = 48.dp).padding(horizontal = 14.dp), contentAlignment = Alignment.Center) {
                                Text(PlaybackService.speedName(now.speed), color = if (now.speed != 1f) sedge.accent else Pale, style = MaterialTheme.typography.titleSmall.steady)
                            }
                            if (!away) GlyphButton(if (settings.fit == "cover") R.drawable.ph_corners_in else R.drawable.ph_corners_out, if (settings.fit == "cover") "Show all of the picture" else "Fill the screen", size = 22.dp, tint = Pale) {
                                doing { Fireside.set("fit" to if (settings.fit == "cover") "contain" else "cover") }
                            }
                        }
                    }
                }
            }
        }

        // Menus slide in from the side, or from below when the phone is upright.
        AnimatedVisibility(panel.isNotEmpty(), enter = fadeIn(), exit = fadeOut()) {
            Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.35f)).clickable(remember { MutableInteractionSource() }, null, onClickLabel = "Close menu") { panel = "" })
        }
        AnimatedVisibility(
            panel.isNotEmpty(), Modifier.align(if (sideways) Alignment.CenterEnd else Alignment.BottomCenter),
            enter = if (sideways) slideInHorizontally { it } else slideInVertically { it }, exit = if (sideways) slideOutHorizontally { it } else slideOutVertically { it },
        ) {
            // Keeps its last contents while it slides away.
            var last by remember { mutableStateOf(panel) }
            if (panel.isNotEmpty()) last = panel
            Column(
                (if (sideways) Modifier.width(360.dp).fillMaxHeight().clip(RoundedCornerShape(topStart = 22.dp, bottomStart = 22.dp)) else Modifier.fillMaxWidth().heightIn(max = this@BoxWithConstraints.maxHeight * 0.75f).clip(RoundedCornerShape(topStart = 22.dp, topEnd = 22.dp)))
                    .background(sedge.popover).clickable(remember { MutableInteractionSource() }, null) {}
                    // Only the edges the panel touches; the camera cutout on the far side isn't its concern.
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(if (sideways) WindowInsetsSides.End + WindowInsetsSides.Vertical else WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)).verticalScroll(rememberScrollState()).padding(vertical = 18.dp),
            ) { Panel(last, now, player, tracks, onSound, { panel = it }) { panel = "" } }
        }
        Notices(bars, Modifier.align(Alignment.BottomCenter).windowInsetsPadding(WindowInsets.safeDrawing).padding(bottom = 90.dp))
    }
}

/** The moving picture itself. */
@Composable
private fun Picture(view: SurfaceView, player: MediaController?, modifier: Modifier) {
    DisposableEffect(player) {
        player?.setVideoSurfaceView(view)
        onDispose { player?.clearVideoSurfaceView(view) }
    }
    AndroidView({ view }, modifier)
}

/** What the camera button does. Phones from before 2019 want to be asked first. */
@Composable
private fun rememberSnapshot(view: SurfaceView, player: MediaController?, now: Now): () -> Unit {
    val context = LocalContext.current
    val title by rememberUpdatedState(now)
    val take = {
        val size = player?.videoSize ?: VideoSize.UNKNOWN
        val when_ = if (title.live) SimpleDateFormat("yyyy-MM-dd HH.mm.ss", Locale.ROOT).format(Date()) else clock(PlayerLink.position()).replace(':', '.')
        val name = "${title.title} $when_"
        doing {
            Snapshot.take(context, view, size, name)
            say("Snapshot saved in Pictures, in the ${Snapshot.FOLDER} folder.")
        }
    }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> if (ok) take() else say("Fireside needs that permission to save pictures.") }
    val old = Build.VERSION.SDK_INT < 29
    return {
        if (old && context.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) ask.launch(Manifest.permission.WRITE_EXTERNAL_STORAGE) else take()
    }
}

@Composable
private fun Words(player: MediaController?, size: Float, below: Float) {
    val context = LocalContext.current
    val view = remember {
        SubtitleView(context).apply {
            setStyle(CaptionStyleCompat(0xFFF8F9F5.toInt(), 0x00000000, 0x00000000, CaptionStyleCompat.EDGE_TYPE_OUTLINE, 0xE6000000.toInt(), null))
            // Films' own colors and places are kept; only the size is the person's.
            setApplyEmbeddedFontSizes(false)
        }
    }
    DisposableEffect(player) {
        val listen = object : Player.Listener {
            override fun onCues(cues: CueGroup) = view.setCues(cues.cues)
        }
        view.setCues(player?.currentCues?.cues.orEmpty())
        player?.addListener(listen)
        onDispose { player?.removeListener(listen) }
    }
    AndroidView({ view }, Modifier.fillMaxSize()) {
        it.setFractionalTextSize(SubtitleView.DEFAULT_TEXT_SIZE_FRACTION * size / 24f)
        it.setBottomPaddingFraction(below)
    }
}

@Composable
private fun rememberTracks(player: MediaController?): Tracks {
    var tracks by remember(player) { mutableStateOf(player?.currentTracks ?: Tracks.EMPTY) }
    DisposableEffect(player) {
        val listen = object : Player.Listener {
            override fun onTracksChanged(t: Tracks) {
                tracks = t
            }
        }
        player?.addListener(listen)
        onDispose { player?.removeListener(listen) }
    }
    return tracks
}

/** Says so when the phone has no way to play a video's sound or picture. */
private fun missing(tracks: Tracks): String? {
    fun lacks(type: Int) = tracks.groups.filter { it.type == type }.takeIf { all -> all.isNotEmpty() && all.none { it.isSupported(true) } }?.first()?.getTrackFormat(0)?.sampleMimeType
    val sound = lacks(C.TRACK_TYPE_AUDIO)
    val picture = lacks(C.TRACK_TYPE_VIDEO)
    return when {
        picture != null -> "This phone can't show this kind of picture (${kindOf(picture)})."
        sound != null -> "This phone can't play this video's sound (${kindOf(sound)})."
        else -> null
    }
}

private fun kindOf(mime: String) = when (mime) {
    MimeTypes.AUDIO_AC3 -> "Dolby Digital"
    MimeTypes.AUDIO_E_AC3, MimeTypes.AUDIO_E_AC3_JOC -> "Dolby Digital Plus"
    MimeTypes.AUDIO_TRUEHD -> "Dolby TrueHD"
    MimeTypes.AUDIO_DTS, MimeTypes.AUDIO_DTS_HD, MimeTypes.AUDIO_DTS_EXPRESS -> "DTS"
    MimeTypes.VIDEO_DOLBY_VISION -> "Dolby Vision"
    MimeTypes.VIDEO_AV1 -> "AV1"
    MimeTypes.VIDEO_H265 -> "HEVC"
    else -> mime.substringAfter('/').removePrefix("x-").uppercase()
}

/**
 * Everything a finger can do on the picture. Tap for the buttons, twice at the sides to skip,
 * hold for double speed, slide sideways to move through the video, up and down for brightness
 * (left) and volume (right), and pinch to fill the screen.
 */
@Composable
private fun Touch(now: Now, locked: Boolean, swipes: Boolean, skip: Int, onTap: () -> Unit, onHint: (Hint?) -> Unit, onFit: (Boolean) -> Unit) {
    val here by rememberUpdatedState(now)
    val window = LocalActivity.current?.window
    val context = LocalContext.current
    val audio = remember { context.getSystemService(AudioManager::class.java) }
    val tap by rememberUpdatedState(onTap)
    val tell by rememberUpdatedState(onHint)
    val fit by rememberUpdatedState(onFit)
    val step by rememberUpdatedState(skip)
    var run by remember { mutableIntStateOf(0) }
    LaunchedEffect(run) {
        if (run != 0) {
            delay(750)
            run = 0
            tell(null)
        }
    }
    Box(
        Modifier.fillMaxSize()
            .pointerInput(locked) {
                if (locked) return@pointerInput detectTapGestures { tap() }
                var fast = false
                detectTapGestures(
                    onTap = { tap() },
                    onDoubleTap = { at ->
                        val side = if (here.live) 0 else if (at.x < size.width * 0.36f) -1 else if (at.x > size.width * 0.64f) 1 else 0
                        if (side == 0) PlayerLink.toggle() else {
                            if (side < 0) PlayerLink.back() else PlayerLink.forward()
                            run = if (run * side > 0) run + side else side
                            tell(Hint(if (side < 0) R.drawable.ph_arrow_counter_clockwise else R.drawable.ph_arrow_clockwise, "${if (side < 0) "Back" else "Forward"} ${abs(run) * step} seconds"))
                        }
                    },
                    onLongPress = { if (here.playing && !here.live) { fast = true; PlayerLink.rush(true); tell(Hint(R.drawable.ph_gauge, "Double speed")) } },
                    onPress = {
                        tryAwaitRelease()
                        if (fast) { fast = false; PlayerLink.rush(false); tell(null) }
                    },
                )
            }
            .pointerInput(locked, swipes) {
                if (locked) return@pointerInput
                val edge = 36.dp.toPx()
                val slop = viewConfiguration.touchSlop * 1.4f
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val start = down.position
                    // The edges belong to the phone's own gestures.
                    val inside = start.x > edge && start.x < size.width - edge && start.y > edge && start.y < size.height - edge
                    var way = 0 // 1 sideways, 2 brightness, 3 volume, 4 pinch
                    var zoom = 1f
                    var level = 0f
                    val from = PlayerLink.position()
                    var to = from
                    while (true) {
                        val event = awaitPointerEvent()
                        val fingers = event.changes.count { it.pressed }
                        if (fingers == 0) break
                        if (fingers > 1 && way == 0) way = 4
                        if (way == 4) {
                            zoom *= event.calculateZoom()
                            event.changes.forEach { it.consume() }
                            continue
                        }
                        val change = event.changes.first()
                        if (change.isConsumed) break
                        val moved = change.position - start
                        if (way == 0 && inside) {
                            if (abs(moved.x) > slop && abs(moved.x) > abs(moved.y) * 1.3f && !here.live && here.duration > 0) way = 1
                            else if (swipes && abs(moved.y) > slop && abs(moved.y) > abs(moved.x) * 1.3f) {
                                way = if (start.x < size.width / 2) 2 else 3
                                level = if (way == 3) audio.getStreamVolume(AudioManager.STREAM_MUSIC).toFloat() / audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
                                else window?.attributes?.screenBrightness?.takeIf { it >= 0 } ?: (Phone.getInt(context.contentResolver, Phone.SCREEN_BRIGHTNESS, 128) / 255f)
                            }
                        }
                        when (way) {
                            1 -> {
                                // Across the whole screen is a minute and a half, or the whole of a short video.
                                to = (from + moved.x / size.width * minOf(90_000L, here.duration)).toLong().coerceIn(0, here.duration)
                                val by = (to - from) / 1000
                                tell(Hint(if (by < 0) R.drawable.ph_arrow_counter_clockwise else R.drawable.ph_arrow_clockwise, "${clock(to)}   ${if (by < 0) "−" else "+"}${clock(abs(by) * 1000)}"))
                                change.consume()
                            }
                            2, 3 -> {
                                level = (level - (change.position.y - change.previousPosition.y) / (size.height * 0.75f)).coerceIn(0f, 1f)
                                if (way == 3) runCatching { audio.setStreamVolume(AudioManager.STREAM_MUSIC, (level * audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)).roundToInt(), 0) }
                                else window?.let { w -> w.attributes = w.attributes.apply { screenBrightness = level.coerceAtLeast(0.01f) } }
                                tell(Hint(if (way == 3) R.drawable.ph_speaker_high else R.drawable.ph_sun, "${(level * 100).roundToInt()}%", level))
                                change.consume()
                            }
                        }
                    }
                    if (way == 1 && to != from) PlayerLink.seek(to)
                    if (way == 4 && abs(zoom - 1) > 0.08f) fit(zoom > 1)
                    if (way in 1..3) tell(null)
                }
            },
    )
}

@Composable
private fun Panel(which: String, now: Now, player: MediaController?, tracks: Tracks, onSound: () -> Unit, onGo: (String) -> Unit, onClose: () -> Unit) {
    val settings = rememberSettings()
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) PlayerLink.subtitles(uri); onClose() }
    when (which) {
        "speed" -> SpeedPicker(now, "Kept for your next videos.")
        "sleep" -> SleepPicker(now, onClose)
        "subtitles" -> {
            val chosen = tracks.groups.any { it.type == C.TRACK_TYPE_TEXT && it.isSelected }
            Title("Subtitles")
            PickRow("Off", !chosen) { choose(player, C.TRACK_TYPE_TEXT, null, 0); onClose() }
            TrackRows(tracks, C.TRACK_TYPE_TEXT, "Subtitles") { g, i -> choose(player, C.TRACK_TYPE_TEXT, g, i); onClose() }
            if (chosen) {
                Text("Timing", Modifier.padding(start = 24.dp, top = 12.dp), style = MaterialTheme.typography.labelLarge, color = sedge.muted)
                Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp), verticalAlignment = Alignment.CenterVertically) {
                    val by = { ms: Long -> PlayerLink.delay(now.delay + ms) }
                    Pill("−1", label = "One second earlier") { by(-1000) }
                    Spacer(Modifier.width(6.dp))
                    Pill("−0.1", label = "A tenth of a second earlier") { by(-100) }
                    Text(
                        if (now.delay == 0L) "As written" else "%.1f s %s".format(abs(now.delay) / 1000f, if (now.delay > 0) "later" else "earlier"),
                        Modifier.weight(1f).clip(CircleShape).clickable(onClickLabel = "Back to as written") { PlayerLink.delay(0) }.padding(vertical = 12.dp),
                        style = MaterialTheme.typography.labelLarge.steady, color = if (now.delay == 0L) sedge.muted else sedge.accent, textAlign = TextAlign.Center, maxLines = 1,
                    )
                    Pill("+0.1", label = "A tenth of a second later") { by(100) }
                    Spacer(Modifier.width(6.dp))
                    Pill("+1", label = "One second later") { by(1000) }
                }
            }
            if (!now.live) PickRow("Add a subtitle file", false, R.drawable.ph_file_plus, ".srt, .vtt, .ass or .ttml") { pick.launch(arrayOf("*/*")) }
            Text("Size", Modifier.padding(start = 24.dp, top = 12.dp), style = MaterialTheme.typography.labelLarge, color = sedge.muted)
            FlowRow(Modifier.padding(horizontal = 20.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf(18 to "Small", 24 to "Medium", 32 to "Large", 42 to "Huge").forEach { (size, name) -> Choice(name, abs(settings.sub_size - size) < 1) { doing { Fireside.set("sub_size" to size) } } }
            }
        }
        "tv" -> TvPicker(now, onClose)
        "audio" -> {
            Title("Sound")
            TrackRows(tracks, C.TRACK_TYPE_AUDIO, "Track") { g, i -> choose(player, C.TRACK_TYPE_AUDIO, g, i); onClose() }
        }
        else -> {
            Title(now.title)
            val sounds = tracks.groups.filter { it.type == C.TRACK_TYPE_AUDIO }.sumOf { it.length }
            if (sounds > 1) PickRow("Language or sound track", false, R.drawable.ph_waveform) { onGo("audio") }
            PickRow("Play on a TV or speaker", now.tv.isNotEmpty(), R.drawable.ph_screencast, now.tv.ifEmpty { null }) { onGo("tv") }
            if (now.tv.isEmpty()) PickRow("Subtitles", false, R.drawable.ph_subtitles) { onGo("subtitles") }
            if (!now.live && now.tv.isEmpty()) PickRow("Speed", false, R.drawable.ph_gauge, PlaybackService.speedName(now.speed)) { onGo("speed") }
            PickRow("Sleep timer", false, R.drawable.ph_moon, if (now.sleeping) sleepLeft(now) else null) { onGo("sleep") }
            if (!now.live) PickRow("Repeat this video", now.repeat == Player.REPEAT_MODE_ONE, R.drawable.ph_repeat_once) { PlayerLink.repeat(if (now.repeat == Player.REPEAT_MODE_ONE) Player.REPEAT_MODE_OFF else Player.REPEAT_MODE_ONE); onClose() }
            if (now.tv.isEmpty()) PickRow("Stretch to fill", settings.fit == "fill", R.drawable.ph_corners_out) { doing { Fireside.set("fit" to if (settings.fit == "fill") "contain" else "fill") }; onClose() }
            if (now.tv.isEmpty()) PickRow("Listen", false, R.drawable.ph_headphones, "The sound plays on in the background, like music") { onSound() }
        }
    }
}

@Composable
private fun Title(text: String) = Text(text, Modifier.padding(horizontal = 24.dp).padding(bottom = 8.dp), style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)

@Composable
private fun TrackRows(tracks: Tracks, type: Int, other: String, onPick: (Tracks.Group, Int) -> Unit) {
    var n = 0
    tracks.groups.filter { it.type == type }.forEach { g ->
        for (i in 0 until g.length) {
            n++
            val f = g.getTrackFormat(i)
            val language = f.language?.takeIf { it != "und" }?.let { Locale.forLanguageTag(it).displayLanguage.replaceFirstChar { c -> c.uppercase() } }
            val name = listOfNotNull(language, f.label?.takeIf { it != language }).joinToString("  ·  ").ifEmpty { "$other $n" }
            val about = when {
                !g.isTrackSupported(i, true) -> "This phone can't play it" + (f.sampleMimeType?.let { " (${kindOf(it)})" } ?: "")
                type == C.TRACK_TYPE_AUDIO && f.channelCount > 2 -> if (f.channelCount == 6) "Surround 5.1" else if (f.channelCount == 8) "Surround 7.1" else "${f.channelCount} channels"
                else -> null
            }
            PickRow(name, g.isTrackSelected(i), about = about) { if (g.isTrackSupported(i, true)) onPick(g, i) }
        }
    }
}

private fun choose(player: MediaController?, type: Int, group: Tracks.Group?, index: Int) {
    val p = player ?: return
    val new = p.trackSelectionParameters.buildUpon().clearOverridesOfType(type).setTrackTypeDisabled(type, group == null)
    if (group != null) new.setOverrideForType(TrackSelectionOverride(group.mediaTrackGroup, index))
    p.trackSelectionParameters = new.build()
}
