package io.github.webhookstudios.fireside.ui

import android.content.Intent
import android.net.Uri
import android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxWithConstraintsScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Folder
import io.github.webhookstudios.fireside.core.History
import io.github.webhookstudios.fireside.core.Kind
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Pin
import io.github.webhookstudios.fireside.core.Playlist
import io.github.webhookstudios.fireside.core.Resume
import io.github.webhookstudios.fireside.core.Track
import io.github.webhookstudios.fireside.core.folderName
import io.github.webhookstudios.fireside.core.under
import io.github.webhookstudios.fireside.core.text
import io.github.webhookstudios.fireside.play.Items
import io.github.webhookstudios.fireside.play.Lineup
import io.github.webhookstudios.fireside.play.clock
import io.github.webhookstudios.fireside.play.minutes
import io.github.webhookstudios.fireside.play.songCount
import io.github.webhookstudios.fireside.play.videoCount
import kotlin.math.roundToInt

@Composable
fun HomePage(go: Go) {
    val shelf = rememberShelf()
    val context = LocalContext.current
    val history = rememberLoaded("history") { Fireside.get<History>("history") }.value ?: History()
    val going = remember(history, shelf) { history.resume.mapNotNull { r -> shelf.find(r.location)?.takeIf(shelf::shows)?.let { it to r } }.take(12) }
    val recent = remember(history, shelf) { history.recent.mapNotNull { shelf.find(it.location)?.takeIf { t -> !t.video }?.albumId }.distinct().mapNotNull(shelf::album) }
    val streams = remember(history) { history.recent.filter { "://" in it.location && !it.location.startsWith("content") && !it.location.startsWith("file") } }
    val set = rememberSettings()
    val starred = remember(shelf, set.starred) { set.starred.map { it to shelf.videos.under(it).size }.filter { it.second > 0 } }
    val lists = rememberLoaded("playlists") { Fireside.get<List<Playlist>>("playlists") }.value
    // Each kind has a list of its own, with what its tiles are and how much is in them.
    val pins = remember(shelf, starred, set.starred_music, set.home_playlists, set.home_folders, lists) {
        listOf(
            Kind.Videos to if (set.home_folders == "videos") emptyList() else starred.map { (path, n) -> Pin(Kind.Videos, path) to videoCount(n) },
            Kind.Music to set.starred_music.map { it to shelf.songs.under(it).size }.filter { it.second > 0 }.map { (path, n) -> Pin(Kind.Music, path) to songCount(n) },
            Kind.Playlists to set.home_playlists.mapNotNull { name -> lists?.firstOrNull { it.name == name } }.map { Pin(Kind.Playlists, it.name) to itemCount(it.items.size) },
        ).filter { it.second.isNotEmpty() }
    }
    val left = remember(history) { history.resume.associateBy { it.location } }
    val videos = remember(shelf) { shelf.videos.sortedByDescending { it.added }.take(12) }
    val albums = remember(shelf) { shelf.albums.sortedByDescending { it.added }.take(12) }
    var opening by remember { mutableStateOf(false) }
    var address by rememberSaveable { mutableStateOf(false) }
    var about by remember { mutableStateOf<Track?>(null) }
    var held by rememberSaveable { mutableStateOf<Pair<String, String>?>(null) }
    var opened by rememberSaveable { mutableStateOf(emptyList<String>()) }
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) context.startActivity(Intent(context, MainActivity::class.java).setAction(Intent.ACTION_VIEW).setData(uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
    }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = ListEnd) {
        item {
            PageTitle("Fireside") {
                GlyphButton(R.drawable.ph_magnifying_glass, "Search") { go.to("search") }
                GlyphButton(R.drawable.ph_plus, "Open something") { opening = true }
                GlyphButton(R.drawable.ph_gear_six, "Settings") { go.to("settings") }
            }
        }
        if (!Library.mayVideo() || !Library.mayMusic()) item { Allow() }
        if (set.home_going && going.isNotEmpty()) {
            item { Section("Continue watching") }
            item {
                LazyRow(contentPadding = PaddingValues(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    items(going, key = { it.first.loc }) { (t, r) -> VideoCard(t, Modifier.width(236.dp), r, onLong = { about = t }) { PlayerLink.play(context, if (t.video) Lineup.folder(t.folder) else Lineup.album(t.albumId), t) } }
                }
            }
        }
        if (set.home_folders == "videos") items(starred, key = { "star ${it.first}" }) { (path, _) ->
            // Its folders come first, as tiles, then its own videos.
            val inside = remember(shelf, path) { shelf.beneath(path) + shelf.own(path) }
            Column(Modifier.animateItem()) {
                Section(folderName(path), action = "All") { go.folder(path) }
                BoxWithConstraints {
                    val (columns, rows) = set.grid(Kind.Videos)
                    val across = across(columns)
                    Tiles(inside.take(across * rows), across, columns, { if (it is Folder) it.path else (it as Track).loc }) { t, modifier ->
                        if (t is Folder) PinTile(Pin(Kind.Videos, t.path), videoCount(t.tracks.size), columns, modifier, onLong = { held = Kind.Videos.name to t.path }) { go.folder(t.path) }
                        else if (t is Track) VideoCard(t, modifier, left[t.loc], small = columns > 2, onLong = { about = t }) { PlayerLink.play(context, Lineup.folder(path), t) }
                    }
                }
            }
        }
        items(pins, key = { it.first }) { (kind, list) ->
            BoxWithConstraints(Modifier.animateItem()) {
                val (columns, rows) = set.grid(kind)
                val across = across(columns)
                val fits = across * rows
                val all = kind.name in opened
                Column {
                    Section(kind.title, action = if (list.size <= fits) null else if (all) "Fewer" else "All") { opened = if (all) opened - kind.name else opened + kind.name }
                    Tiles(if (all) list else list.take(fits), across, columns, { it.first.id }) { (pin, count), modifier ->
                        PinTile(pin, count, columns, modifier, onLong = { held = pin.kind.name to pin.id }) { go.pin(pin) }
                    }
                }
            }
        }
        if (set.home_played && recent.isNotEmpty()) {
            item { Section("Played lately") }
            item { AlbumRow(recent, go) }
        }
        if (set.home_channels && streams.isNotEmpty()) {
            item { Section("Channels and streams") }
            item {
                LazyRow(contentPadding = PaddingValues(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(streams, key = { it.location }) { r -> Pill(r.title.take(28), icon = R.drawable.ph_play_fill) { doing { val live = Fireside.ask("channel", "url" to r.location) is kotlinx.serialization.json.JsonObject; main { PlayerLink.play(context, if (live) Lineup.TV else Lineup.ONE, r.location, video = true) } } } }
                }
            }
        }
        if (set.new_videos && videos.isNotEmpty()) {
            item { Section("New videos", action = "All") { go.tab(Tab.Videos) } }
            item {
                LazyRow(contentPadding = PaddingValues(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    items(videos, key = { it.loc }) { t -> VideoCard(t, Modifier.width(176.dp), onLong = { about = t }) { PlayerLink.play(context, Lineup.VIDEOS, t) } }
                }
            }
        }
        if (set.new_music && albums.isNotEmpty()) {
            item { Section("New music", action = "All") { go.tab(Tab.Music) } }
            item { AlbumRow(albums, go) }
        }
        val full = shelf.videos.isNotEmpty() || shelf.songs.isNotEmpty()
        val bare = !(set.home_going && going.isNotEmpty() || starred.isNotEmpty() || pins.isNotEmpty() || set.home_played && recent.isNotEmpty() || set.home_channels && streams.isNotEmpty() || set.new_videos && videos.isNotEmpty() || set.new_music && albums.isNotEmpty())
        if (full && bare) item(key = "bare") {
            Quiet(R.drawable.ph_house, "Home is clear", "Choose what shows here in Settings, under Customize Home.", inList = true)
        }
        if (shelf.read && shelf.videos.isEmpty() && shelf.songs.isEmpty() && Library.mayVideo() && Library.mayMusic()) item {
            Quiet(R.drawable.ph_fire, "Nothing to play yet", "Videos and music on this phone show up here by themselves. You can also play a web address, or add your own channels under Live TV.", inList = true) {
                Pill("Open something", icon = R.drawable.ph_plus) { opening = true }
            }
        }
    }
    val keep = rememberFolderPicker { uri -> star(Pin(Kind.Videos, Library.add(uri, video = true).first), true) }
    if (opening) Menu("Open", onClose = { opening = false }) {
        PickRow("A file", false, R.drawable.ph_folder, "From this phone, a card or cloud storage") { opening = false; pick.launch(arrayOf("video/*", "audio/*", "application/ogg", "application/x-matroska", "application/octet-stream")) }
        PickRow("A folder of videos", false, R.drawable.ph_star, "Pick one to keep on Home") { opening = false; keep() }
        PickRow("A web address", false, R.drawable.ph_link_simple, "A video, song or live stream") { opening = false; address = true }
    }
    if (address) Asking("Play a web address", "https://", "Play", onClose = { address = false }) { typed ->
        doing { val url = Fireside.ask("address", "text" to typed).text; main { PlayerLink.play(context, Lineup.ONE, url, video = true) } }
    }
    about?.let { t -> TrackMenu(t, go) { about = null } }
    held?.let { (kind, id) ->
        val pin = Pin(Kind.valueOf(kind), id)
        PinMenu(pin, pins.firstNotNullOfOrNull { (_, list) -> list.firstOrNull { it.first == pin }?.second }) { held = null }
    }
}

/** As many columns as were chosen for an upright phone, and more of the same size where it's wider. */
private fun BoxWithConstraintsScope.across(columns: Int) = columns * (maxWidth / 420.dp).roundToInt().coerceIn(1, 3)

/** Things of one size, side by side, inside a list. */
@Composable
private fun <T> Tiles(list: List<T>, across: Int, columns: Int, id: (T) -> String, tile: @Composable (T, Modifier) -> Unit) {
    val gap = if (columns > 3) 8.dp else 12.dp
    Column(Modifier.fillMaxWidth().padding(horizontal = Edge), verticalArrangement = Arrangement.spacedBy(gap)) {
        list.chunked(across).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
                row.forEach { x -> key(id(x)) { tile(x, Modifier.weight(1f)) } }
                repeat(across - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

/** Asks for the phone's videos and music, and says why. */
@Composable
fun Allow(modifier: Modifier = Modifier) {
    val activity = LocalActivity.current
    val context = LocalContext.current
    var refused by rememberSaveable { mutableStateOf(false) }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { got ->
        Library.read()
        // Android stops showing the question after two refusals, so then it's done in its settings.
        refused = !got.values.any { it } && Library.permissions.none { activity?.shouldShowRequestPermissionRationale(it) == true }
    }
    val (video, music) = Library.mayVideo() to Library.mayMusic()
    Column(modifier.padding(horizontal = Edge, vertical = 10.dp).fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(sedge.tint).padding(18.dp)) {
        Glyph(R.drawable.ph_fire_fill, null, size = 30.dp, tint = sedge.accent)
        Text(if (video) "Show your music" else if (music) "Show your videos" else "Show your videos and music", Modifier.padding(top = 8.dp), style = MaterialTheme.typography.titleLarge)
        Text("Fireside needs your OK to see what's on this phone. Nothing leaves it.", Modifier.padding(top = 4.dp, bottom = 12.dp), style = MaterialTheme.typography.bodyMedium)
        Pill(if (refused) "Open Android's settings" else "Allow", filled = true) {
            if (refused) context.startActivity(Intent(ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null))) else ask.launch(Library.permissions)
        }
    }
}

@Composable
fun VideoCard(t: Track, modifier: Modifier = Modifier, r: Resume? = null, small: Boolean = false, onLong: () -> Unit, onClick: () -> Unit) {
    val round = if (small) 10.dp else 14.dp
    Column(modifier.clip(RoundedCornerShape(round)).combinedClickable(onLongClickLabel = "More", onLongClick = onLong, onClick = onClick)) {
        Box(Modifier.fillMaxWidth().aspectRatio(16 / 9f).clip(RoundedCornerShape(round))) {
            Cover(Items.art(t), t.title, Modifier.fillMaxSize(), round = round, letter = if (small) 22 else 34)
            if (r == null && t.duration > 0) Text(
                clock(t.duration), Modifier.align(Alignment.BottomEnd).padding(if (small) 4.dp else 6.dp).clip(RoundedCornerShape(6.dp)).background(Color.Black.copy(alpha = 0.62f)).padding(horizontal = 6.dp, vertical = 2.dp),
                style = MaterialTheme.typography.labelSmall.steady, color = Color.White,
            )
            if (r != null) Bar(r.fraction, Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(4.dp), full = sedge.accent, empty = Color.White.copy(alpha = 0.45f))
        }
        Text(t.title, Modifier.padding(top = 7.dp, start = 2.dp, end = 2.dp), style = MaterialTheme.typography.labelMedium, maxLines = 2, minLines = if (r == null) 2 else 1, overflow = TextOverflow.Ellipsis)
        if (r != null) Text("${minutes(r.left)} left", Modifier.padding(start = 2.dp, bottom = 4.dp), style = MaterialTheme.typography.bodySmall, color = sedge.muted)
    }
}
