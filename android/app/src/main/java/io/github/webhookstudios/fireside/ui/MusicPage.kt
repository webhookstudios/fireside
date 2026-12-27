package io.github.webhookstudios.fireside.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Album
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Kind
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Pin
import io.github.webhookstudios.fireside.core.Playlist
import io.github.webhookstudios.fireside.core.Track
import io.github.webhookstudios.fireside.core.sorting
import io.github.webhookstudios.fireside.play.CoverProvider
import io.github.webhookstudios.fireside.play.Items
import io.github.webhookstudios.fireside.play.Lineup
import io.github.webhookstudios.fireside.play.clock
import io.github.webhookstudios.fireside.play.length
import io.github.webhookstudios.fireside.play.songCount
import kotlinx.coroutines.launch

@Composable
fun MusicPage(go: Go) {
    val shelf = rememberShelf()
    val context = LocalContext.current
    var part by rememberSaveable { mutableIntStateOf(0) }
    Column(Modifier.fillMaxSize()) {
        PageTitle("Music") {
            GlyphButton(R.drawable.ph_magnifying_glass, "Search") { go.to("search") }
            if (shelf.songs.isNotEmpty()) GlyphButton(R.drawable.ph_shuffle, "Shuffle all songs") { PlayerLink.play(context, Lineup.SONGS, shuffle = true) }
            GlyphButton(R.drawable.ph_gear_six, "Music folders") { go.folders(video = false) }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("Albums", "Artists", "Songs", "Playlists").forEachIndexed { i, name -> Choice(name, part == i) { part = i } }
        }
        when {
            part == 3 -> Playlists(go)
            !Library.mayMusic() -> Allow()
            shelf.read && shelf.songs.isEmpty() && shelf.allSongs.isNotEmpty() -> Quiet(R.drawable.ph_eye_slash, "Everything is hidden", "All the folders with music are turned off.") { Pill("Music folders", icon = R.drawable.ph_folder) { go.folders(video = false) } }
            shelf.read && shelf.songs.isEmpty() -> Quiet(R.drawable.ph_music_notes, "No music yet", "Songs saved on this phone show up here by themselves.")
            part == 0 -> LazyVerticalGrid(GridCells.Adaptive(142.dp), contentPadding = PaddingValues(start = Edge, end = Edge, top = 6.dp, bottom = 28.dp), horizontalArrangement = Arrangement.spacedBy(14.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                items(shelf.albums, key = { it.id }) { a -> AlbumTile(a, Modifier) { go.album(a.id) } }
            }
            part == 1 -> {
                val state = rememberLazyListState()
                Box {
                    LazyColumn(state = state, contentPadding = ListEnd) {
                        items(shelf.artists, key = { it.name }) { a ->
                            Row(Modifier.fillMaxWidth().clickable { go.artist(a.name) }.padding(horizontal = Edge, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                                Cover(CoverProvider.album(a.songs.first().albumId, a.name), a.name, Modifier.size(52.dp), round = 26.dp, letter = 22)
                                Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
                                    Text(a.name, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text((if (a.albums == 1) "1 album" else "${a.albums} albums") + "  ·  " + songCount(a.songs.size), style = MaterialTheme.typography.bodySmall, color = sedge.muted)
                                }
                            }
                        }
                    }
                    FastScroll(state, shelf.artists.size, Modifier.align(Alignment.CenterEnd)) { shelf.artists[it].name }
                }
            }
            else -> {
                val state = rememberLazyListState()
                Box {
                    SongList(shelf.songs, Lineup.SONGS, go, state)
                    FastScroll(state, shelf.songs.size, Modifier.align(Alignment.CenterEnd)) { shelf.songs[it].title }
                }
            }
        }
    }
}

@Composable
fun AlbumRow(albums: List<Album>, go: Go) = LazyRow(contentPadding = PaddingValues(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
    items(albums, key = { it.id }) { a -> AlbumTile(a, Modifier.width(128.dp)) { go.album(a.id) } }
}

@Composable
fun AlbumTile(a: Album, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Column(modifier.clip(RoundedCornerShape(14.dp)).clickable(onClick = onClick)) {
        Cover(CoverProvider.album(a.id, a.title), a.title, Modifier.fillMaxWidth().aspectRatio(1f), round = 14.dp, letter = 44)
        Text(a.title, Modifier.padding(top = 7.dp, start = 2.dp, end = 2.dp), style = MaterialTheme.typography.labelMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(a.artist, Modifier.padding(start = 2.dp, end = 2.dp, bottom = 4.dp), style = MaterialTheme.typography.bodySmall, color = sedge.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun SongList(songs: List<Track>, from: String, go: Go, state: LazyListState = rememberLazyListState()) {
    val now by rememberNow()
    var about by remember { mutableStateOf<Track?>(null) }
    LazyColumn(state = state, contentPadding = ListEnd) { items(songs, key = { it.loc }) { t -> SongRow(t, from, now, onMore = { about = t }) } }
    about?.let { t -> TrackMenu(t, go) { about = null } }
}

@Composable
fun SongRow(t: Track, from: String, now: Now, modifier: Modifier = Modifier, number: Int? = null, trailing: (@Composable () -> Unit)? = null, onMore: () -> Unit) {
    val context = LocalContext.current
    val current = now.loc == t.loc
    Row(
        modifier.fillMaxWidth().combinedClickable(onLongClickLabel = "More", onLongClick = onMore) { if (current && !now.video) PlayerLink.toggle() else PlayerLink.play(context, from, t) }.padding(start = Edge, end = 6.dp, top = 5.dp, bottom = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (number == null) Box(Modifier.size(48.dp)) { Cover(Items.art(t), t.album.ifEmpty { t.title }, Modifier.fillMaxSize(), round = 9.dp, letter = 20) }
        else Box(Modifier.size(28.dp, 44.dp), contentAlignment = Alignment.CenterStart) { if (!current) Text(if (number > 0) "$number" else "·", style = MaterialTheme.typography.bodyMedium.steady, color = sedge.muted) else Mark(now) }
        Column(Modifier.weight(1f).padding(start = if (number == null) 14.dp else 6.dp, end = 10.dp)) {
            Text(t.title, style = MaterialTheme.typography.titleSmall, color = if (current) sedge.accent else sedge.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(if (number != null) t.artist else listOf(t.artist, t.album).filter { it.isNotEmpty() }.joinToString("  ·  "), style = MaterialTheme.typography.bodySmall, color = sedge.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (current && number == null) Mark(now)
        if (t.duration > 0) Text(clock(t.duration), Modifier.padding(start = 8.dp), style = MaterialTheme.typography.bodySmall.steady, color = sedge.muted)
        GlyphButton(R.drawable.ph_dots_three_vertical, "More about ${t.title}", size = 20.dp, tint = sedge.muted, onClick = onMore)
        trailing?.invoke()
    }
}

@Composable
private fun Mark(now: Now) = if (now.loading) CircularProgressIndicator(Modifier.size(16.dp), color = sedge.accent, strokeWidth = 2.dp) else Flicker(now.playing, Modifier.size(20.dp, 20.dp))

/** A strip at the edge to drag through a long list, showing the letter it's at. */
@Composable
private fun FastScroll(state: LazyListState, count: Int, modifier: Modifier = Modifier, name: (Int) -> String) {
    if (count < 60) return
    val scope = rememberCoroutineScope()
    var tall by remember { mutableIntStateOf(1) }
    var held by remember { mutableStateOf(false) }
    val shown by remember(count) { derivedStateOf { state.layoutInfo.visibleItemsInfo.size.coerceAtLeast(1) } }
    val part by remember(count) { derivedStateOf { (state.firstVisibleItemIndex.toFloat() / (count - shown).coerceAtLeast(1)).coerceIn(0f, 1f) } }
    Box(
        modifier.fillMaxHeight().width(if (held) 120.dp else 22.dp).padding(vertical = 6.dp).pointerInput(count) {
            tall = size.height
            detectVerticalDragGestures(onDragStart = { held = true }, onDragEnd = { held = false }, onDragCancel = { held = false }) { change, _ ->
                change.consume()
                val to = (change.position.y / size.height).coerceIn(0f, 1f) * (count - shown)
                scope.launch { state.scrollToItem(to.toInt().coerceIn(0, count - 1)) }
            }
        },
    ) {
        if (held || state.isScrollInProgress) {
            Row(Modifier.align(Alignment.TopEnd).offset { IntOffset(0, ((size(tall) - 44.dp.roundToPx()) * part).toInt()) }, verticalAlignment = Alignment.CenterVertically) {
                if (held) Box(Modifier.padding(end = 14.dp).size(54.dp).clip(CircleShape).background(sedge.accentBg), contentAlignment = Alignment.Center) {
                    Text(name(state.firstVisibleItemIndex.coerceIn(0, count - 1)).sorting().firstOrNull()?.uppercase() ?: "#", style = MaterialTheme.typography.headlineSmall, color = sedge.accentFg)
                }
                Box(Modifier.padding(end = 4.dp).size(5.dp, 44.dp).clip(CircleShape).background(if (held) sedge.accent else sedge.muted.copy(alpha = 0.5f)))
            }
        }
    }
}

private fun size(tall: Int) = tall

@Composable
private fun PlayShuffle(from: String, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Pill("Play", icon = R.drawable.ph_play_fill, filled = true) { PlayerLink.play(context, from) }
        Pill("Shuffle", icon = R.drawable.ph_shuffle) { PlayerLink.play(context, from, shuffle = true) }
    }
}

@Composable
fun AlbumPage(id: Long, go: Go) {
    val album = rememberShelf().album(id)
    val now by rememberNow()
    var about by remember { mutableStateOf<Track?>(null) }
    var menu by remember { mutableStateOf(false) }
    var adding by remember { mutableStateOf(false) }
    val context = LocalContext.current
    Column(Modifier.fillMaxSize()) {
        BackBar("", go) { if (album != null) GlyphButton(R.drawable.ph_dots_three_vertical, "More") { menu = true } }
        if (album == null) return@Column Quiet(R.drawable.ph_vinyl_record, "This album is gone", "Its songs were moved or deleted.")
        val from = Lineup.album(id)
        LazyColumn(contentPadding = ListEnd) {
            item {
                Column(Modifier.fillMaxWidth().padding(horizontal = Edge), horizontalAlignment = Alignment.CenterHorizontally) {
                    Cover(CoverProvider.album(id, album.title), album.title, Modifier.size(212.dp), round = 20.dp, letter = 92)
                    Text(album.title, Modifier.padding(top = 16.dp), style = MaterialTheme.typography.headlineMedium, textAlign = TextAlign.Center, maxLines = 3, overflow = TextOverflow.Ellipsis)
                    if (album.artist == "Various artists") Text(album.artist, Modifier.padding(vertical = 6.dp), style = MaterialTheme.typography.titleSmall, color = sedge.muted)
                    else QuietButton(album.artist) { go.artist(album.artist) }
                    Text(listOfNotNull(album.year.takeIf { it > 0 }?.toString(), songCount(album.songs.size), length(album.songs.sumOf { it.duration })).joinToString("  ·  "), style = MaterialTheme.typography.bodySmall, color = sedge.muted)
                    PlayShuffle(from, Modifier.padding(top = 10.dp, bottom = 12.dp))
                }
            }
            // Some files count discs in the thousands: 2005 is disc 2, song 5.
            items(album.songs, key = { it.loc }) { t -> SongRow(t, from, now, number = t.number % 1000) { about = t } }
        }
        about?.let { t -> TrackMenu(t, go) { about = null } }
        if (menu) Menu(album.title, album.artist, { menu = false }) {
            PickRow("Play next", false, R.drawable.ph_queue) { menu = false; PlayerLink.queue(context, from, next = true, what = "“${album.title}”") }
            PickRow("Add to queue", false, R.drawable.ph_list_plus) { menu = false; PlayerLink.queue(context, from, next = false, what = "“${album.title}”") }
            PickRow("Add to a playlist", false, R.drawable.ph_playlist) { menu = false; adding = true }
        }
        if (adding) AddToPlaylist(album.songs.map { it.loc }) { adding = false }
    }
}

@Composable
fun ArtistPage(name: String, go: Go) {
    val shelf = rememberShelf()
    val artist = shelf.artist(name)
    val now by rememberNow()
    var about by remember { mutableStateOf<Track?>(null) }
    Column(Modifier.fillMaxSize()) {
        BackBar("", go)
        if (artist == null) return@Column Quiet(R.drawable.ph_user, "Nothing by $name", "Their songs were moved or deleted.")
        val from = Lineup.artist(name)
        val albums = remember(artist) { artist.songs.map { it.albumId }.distinct().mapNotNull(shelf::album).sortedByDescending { it.year } }
        LazyColumn(contentPadding = ListEnd) {
            item {
                Text(name, Modifier.padding(horizontal = Edge), style = MaterialTheme.typography.displaySmall)
                PlayShuffle(from, Modifier.padding(horizontal = Edge, vertical = 10.dp))
            }
            item { Section(if (albums.size == 1) "Album" else "Albums") }
            item { AlbumRow(albums, go) }
            item { Section("Songs") }
            items(artist.songs, key = { it.loc }) { t -> SongRow(t, from, now) { about = t } }
        }
        about?.let { t -> TrackMenu(t, go) { about = null } }
    }
}

/** A folder of music: what's in it, in the order of its files, and the folders further in. */
@Composable
fun MusicFolderPage(path: String, go: Go) {
    val shelf = rememberShelf()
    val songs = remember(shelf, path) { shelf.own(path, music = true) }
    val beneath = remember(shelf, path) { shelf.beneath(path, music = true) }
    val now by rememberNow()
    var about by remember { mutableStateOf<Track?>(null) }
    var menu by remember { mutableStateOf(false) }
    val pin = Pin(Kind.Music, path)
    Column(Modifier.fillMaxSize()) {
        BackBar(pin.name, go) {
            StarButton(pin, sedge.ink)
            GlyphButton(R.drawable.ph_dots_three_vertical, "More") { menu = true }
        }
        if (shelf.read && songs.isEmpty() && beneath.isEmpty()) Quiet(R.drawable.ph_folder, "This folder is empty", "Its songs were moved, hidden or deleted.")
        else LazyColumn(contentPadding = ListEnd) {
            item { PlayShuffle(Lineup.songsIn(path), Modifier.padding(horizontal = Edge, vertical = 8.dp)) }
            items(beneath, key = { it.path }) { f -> FolderRow(f, Kind.Music, Modifier.animateItem().padding(start = Edge, end = 8.dp)) { go.musicFolder(f.path) } }
            items(songs, key = { it.loc }) { t -> SongRow(t, Lineup.songsIn(path), now) { about = t } }
        }
    }
    about?.let { t -> TrackMenu(t, go) { about = null } }
    if (menu) PinMenu(pin, songCount(songs.size + beneath.sumOf { it.tracks.size }), onHidden = go::back) { menu = false }
}

// ---- playlists ----------------------------------------------------------------------------------

@Composable
private fun Playlists(go: Go) {
    val lists = rememberLoaded("playlists") { Fireside.get<List<Playlist>>("playlists") }.value
    val shelf = rememberShelf()
    var naming by rememberSaveable { mutableStateOf(false) }
    if (lists != null && lists.isEmpty()) Quiet(R.drawable.ph_playlist, "No playlists yet", "Make one here, then add songs and videos to it from their ⋮ menu.") { Pill("New playlist", icon = R.drawable.ph_plus, filled = true) { naming = true } }
    else LazyColumn(contentPadding = ListEnd) {
        items(lists.orEmpty(), key = { it.name }) { p ->
            val first = p.items.firstNotNullOfOrNull(shelf::find)
            Row(Modifier.fillMaxWidth().clickable { go.playlist(p.name) }.padding(horizontal = Edge, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Cover(first?.let(Items::art), p.name, Modifier.size(56.dp), round = 10.dp, letter = 24)
                Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
                    Text(p.name, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(itemCount(p.items.size), style = MaterialTheme.typography.bodySmall, color = sedge.muted)
                }
                Glyph(R.drawable.ph_caret_right, null, size = 18.dp, tint = sedge.muted)
            }
        }
        item { Pill("New playlist", Modifier.padding(horizontal = Edge, vertical = 10.dp), icon = R.drawable.ph_plus) { naming = true } }
    }
    if (naming) NewPlaylist(emptyList()) { naming = false }
}

@Composable
private fun NewPlaylist(items: List<String>, onClose: () -> Unit) = Asking("New playlist", "Name", "Create", onClose = onClose) { name ->
    doing {
        Fireside.act("playlist_add", "name" to name, "items" to items)
        say(if (items.isEmpty()) "“$name” is ready" else "Added to “$name”")
    }
}

@Composable
fun AddToPlaylist(items: List<String>, onClose: () -> Unit) {
    val lists = rememberLoaded("playlists") { Fireside.get<List<Playlist>>("playlists") }.value.orEmpty()
    var naming by rememberSaveable { mutableStateOf(false) }
    if (naming) return NewPlaylist(items, onClose)
    Menu("Add to a playlist", onClose = onClose) {
        PickRow("New playlist", false, R.drawable.ph_plus) { naming = true }
        lists.forEach { p ->
            PickRow(p.name, false, R.drawable.ph_playlist) {
                onClose()
                doing {
                    Fireside.act("playlist_add", "name" to p.name, "items" to items)
                    say("Added to “${p.name}”", "Undo") { Fireside.act("playlist_save", "name" to p.name, "items" to p.items) }
                }
            }
        }
    }
}

private class Entry(val key: String, val loc: String, val track: Track?)

@Composable
fun PlaylistPage(name: String, go: Go) {
    val page = rememberLoaded("playlist:$name") { Fireside.get<List<String>>("playlist", "name" to name) }
    val shelf = rememberShelf()
    val now by rememberNow()
    val context = LocalContext.current
    val list = remember { mutableStateListOf<Entry>() }
    val hold = rememberHold()
    var about by remember { mutableStateOf<Entry?>(null) }
    var menu by remember { mutableStateOf(false) }
    var naming by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(page.value, shelf) {
        if (hold.key == null) {
            val seen = HashMap<String, Int>()
            val new = page.value.orEmpty().map { loc -> Entry("$loc#${seen.merge(loc, 1, Int::plus)}", loc, Lineup.track(loc, shelf)) }
            list.clear()
            list.addAll(new)
        }
    }
    val pin = Pin(Kind.Playlists, name)
    var covering by rememberSaveable { mutableStateOf(false) }
    val save = { items: List<String> -> doing { Fireside.act("playlist_save", "name" to name, "items" to items) } }
    val from = Lineup.playlist(name)
    val state = rememberLazyListState()
    Column(Modifier.fillMaxSize()) {
        BackBar(name, go) { GlyphButton(R.drawable.ph_dots_three_vertical, "More") { menu = true } }
        when {
            page.value == null -> Waiting(page)
            page.value.orEmpty().isEmpty() -> Quiet(R.drawable.ph_playlist, "Nothing in it yet", "Add songs and videos from their ⋮ menu, or by holding a finger on them.")
            else -> LazyColumn(state = state, contentPadding = ListEnd) {
                item(key = "play") { PlayShuffle(from, Modifier.padding(horizontal = Edge, vertical = 8.dp)) }
                itemsIndexed(list, key = { _, e -> e.key }) { i, e ->
                    val moved = { save(list.map { it.loc }) }
                    val row = hold.row(e.key, this).semantics {
                        customActions = listOfNotNull(
                            if (i > 0) CustomAccessibilityAction("Move up") { list.add(i - 1, list.removeAt(i)); moved(); true } else null,
                            if (i < list.size - 1) CustomAccessibilityAction("Move down") { list.add(i + 1, list.removeAt(i)); moved(); true } else null,
                        )
                    }
                    val grip: @Composable () -> Unit = { hold.Grip(e.key, state, { list.indexOfFirst { it.key == e.key } }, { list.size }, { a, b -> list.add(b, list.removeAt(a)) }, moved) }
                    if (e.track != null) SongRow(e.track, from, now, row, trailing = grip) { about = e }
                    else Row(row.fillMaxWidth().padding(start = Edge, end = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(e.loc.substringAfterLast('/') + " isn't on this phone", Modifier.weight(1f).padding(vertical = 14.dp), style = MaterialTheme.typography.bodyMedium, color = sedge.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        GlyphButton(R.drawable.ph_x, "Remove", size = 18.dp, tint = sedge.muted) { save(list.filter { it.key != e.key }.map { it.loc }) }
                    }
                }
            }
        }
    }
    about?.let { e ->
        val t = e.track ?: return@let
        Menu(t.title, t.artist, { about = null }) {
            PickRow("Remove from this playlist", false, R.drawable.ph_x) {
                about = null
                val before = page.value.orEmpty()
                doing {
                    Fireside.act("playlist_save", "name" to name, "items" to list.filter { it.key != e.key }.map { it.loc })
                    say("Removed", "Undo") { Fireside.act("playlist_save", "name" to name, "items" to before) }
                }
            }
            if (!t.video) {
                PickRow("Play next", false, R.drawable.ph_queue) { about = null; PlayerLink.queue(context, Lineup.ONE, t.loc, next = true, "“${t.title}”") }
                PickRow("Add to queue", false, R.drawable.ph_list_plus) { about = null; PlayerLink.queue(context, Lineup.ONE, t.loc, next = false, "“${t.title}”") }
                PickRow("Go to album", false, R.drawable.ph_vinyl_record) { about = null; go.album(t.albumId) }
            }
        }
    }
    if (covering) CoverSheet(pin) { covering = false }
    if (menu) Menu(name, onClose = { menu = false }) {
        HomeRows(pin, { menu = false; covering = true }) { menu = false }
        PickRow("Rename", false, R.drawable.ph_pencil_simple) { menu = false; naming = true }
        PickRow("Delete playlist", false, R.drawable.ph_trash, "The songs themselves stay on your phone") {
            menu = false
            go.back()
            doing {
                val items = Fireside.act("playlist_delete", "name" to name)
                say("“$name” deleted", "Undo") { Fireside.act("playlist_save", "name" to name, "items" to items) }
            }
        }
    }
    if (naming) Asking("Rename playlist", "Name", "Rename", first = name, onClose = { naming = false }) { new ->
        if (new != name) doing { Fireside.renamePlaylist(name, new); main { go.back(); go.playlist(new) } }
    }
}

// ---- dragging rows to reorder them ----------------------------------------------------------------

@Composable
fun rememberHold(): Hold {
    val touch = LocalHapticFeedback.current
    return remember { Hold { touch.performHapticFeedback(HapticFeedbackType.LongPress) } }
}

/** Which row is being dragged, and how far it is from its place. */
class Hold(private val buzz: () -> Unit) {
    var key by mutableStateOf<String?>(null)
    private var shift by mutableFloatStateOf(0f)

    fun row(k: String, scope: androidx.compose.foundation.lazy.LazyItemScope): Modifier {
        val mine = key == k
        return (if (mine) Modifier else with(scope) { Modifier.animateItem() }).zIndex(if (mine) 1f else 0f).graphicsLayer { translationY = if (key == k) shift else 0f; alpha = if (key == k) 0.92f else 1f }
    }

    @Composable
    fun Grip(k: String, state: LazyListState, at: () -> Int, count: () -> Int, swap: (Int, Int) -> Unit, onDone: () -> Unit) = Box(
        Modifier.size(40.dp, 48.dp).pointerInput(k) {
            var from = 0
            detectDragGestures(
                onDragStart = { key = k; from = at(); shift = 0f; buzz() },
                onDragEnd = { key = null; shift = 0f; if (at() != from) onDone() },
                onDragCancel = { key = null; shift = 0f; if (at() != from) onDone() },
            ) { change, amount ->
                change.consume()
                shift += amount.y
                val here = at()
                val row = state.layoutInfo.visibleItemsInfo.firstOrNull { it.key == k } ?: return@detectDragGestures
                // Swap once the row is more than halfway over its neighbor.
                if (shift > row.size / 2f && here < count() - 1) {
                    swap(here, here + 1)
                    shift -= row.size
                } else if (shift < -row.size / 2f && here > 0) {
                    swap(here, here - 1)
                    shift += row.size
                }
            }
        },
        contentAlignment = Alignment.Center,
    ) { Glyph(R.drawable.ph_dots_six_vertical, "Drag to reorder", size = 22.dp, tint = sedge.muted) }
}
