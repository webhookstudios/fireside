package io.github.webhookstudios.fireside.ui

import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.MediaStore
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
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
import io.github.webhookstudios.fireside.core.Track
import io.github.webhookstudios.fireside.core.folderName
import io.github.webhookstudios.fireside.core.sorted
import io.github.webhookstudios.fireside.play.Items
import io.github.webhookstudios.fireside.play.Lineup
import io.github.webhookstudios.fireside.play.clock
import io.github.webhookstudios.fireside.play.megabytes
import io.github.webhookstudios.fireside.play.videoCount
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

val SORTS = listOf("newest" to "Newest first", "name" to "Name", "longest" to "Longest first")

@Composable
fun VideosPage(go: Go) {
    val shelf = rememberShelf()
    val sort = rememberSettings().video_sort
    var folders by rememberSaveable { mutableStateOf(false) }
    var sorting by remember { mutableStateOf(false) }
    val videos = remember(shelf, sort) { shelf.videos.sorted(sort) }
    Column(Modifier.fillMaxSize()) {
        PageTitle("Videos") {
            GlyphButton(R.drawable.ph_magnifying_glass, "Search") { go.to("search") }
            if (!folders) GlyphButton(R.drawable.ph_sort_ascending, "Sort") { sorting = true }
            GlyphButton(R.drawable.ph_gear_six, "Video folders") { go.folders(video = true) }
        }
        when {
            !Library.mayVideo() -> Allow()
            shelf.read && videos.isEmpty() && shelf.allVideos.isNotEmpty() -> Quiet(R.drawable.ph_eye_slash, "Everything is hidden", "All the folders with videos are turned off.") { Pill("Video folders", icon = R.drawable.ph_folder) { go.folders(video = true) } }
            shelf.read && videos.isEmpty() -> Quiet(R.drawable.ph_film_strip, "No videos yet", if (Library.some()) "You let Fireside see only some videos. Choose which, or allow all of them." else "Videos on this phone show up here by themselves.") { if (Library.some()) MoreVideos() }
            else -> {
                Row(Modifier.padding(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Choice("All", !folders) { folders = false }
                    Choice("Folders", folders) { folders = true }
                    if (Library.some()) MoreVideos()
                }
                if (folders) LazyColumn(contentPadding = ListEnd) {
                    items(shelf.folders, key = { it.path }) { f -> FolderRow(f, Kind.Videos, Modifier.animateItem().padding(start = Edge, end = 8.dp)) { go.folder(f.path) } }
                } else VideoGrid(videos, Lineup.VIDEOS, go)
            }
        }
    }
    if (sorting) Menu("Sort videos", onClose = { sorting = false }) {
        SORTS.forEach { (id, name) -> PickRow(name, id == sort) { sorting = false; doing { Fireside.set("video_sort" to id) } } }
    }
}

/** Android 14 lets a person share only some videos; this asks again for more. */
@Composable
private fun MoreVideos() {
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { Library.read() }
    Choice("Choose more", false, R.drawable.ph_plus) { ask.launch(Library.permissions) }
}

@Composable
private fun VideoGrid(videos: List<Track>, from: String, go: Go, folders: List<Folder> = emptyList()) {
    val context = LocalContext.current
    var about by remember { mutableStateOf<Track?>(null) }
    val history = rememberLoaded("history") { Fireside.get<History>("history") }.value
    val left = remember(history) { history?.resume.orEmpty().associateBy { it.location } }
    LazyVerticalGrid(GridCells.Adaptive(158.dp), contentPadding = PaddingValues(start = Edge, end = Edge, top = 6.dp, bottom = 28.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        items(folders, key = { it.path }, span = { GridItemSpan(maxLineSpan) }) { f -> FolderRow(f, Kind.Videos, Modifier.animateItem()) { go.folder(f.path) } }
        items(videos, key = { it.loc }) { t -> VideoCard(t, Modifier.animateItem(), left[t.loc], onLong = { about = t }) { PlayerLink.play(context, from, t) } }
    }
    about?.let { t -> TrackMenu(t, go) { about = null } }
}

@Composable
fun FolderPage(path: String, go: Go) {
    val shelf = rememberShelf()
    val videos = remember(shelf, path) { shelf.own(path) }
    val beneath = remember(shelf, path) { shelf.beneath(path) }
    var more by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize()) {
        BackBar(folderName(path).ifEmpty { "Videos" }, go) {
            if (path.isNotEmpty()) {
                StarButton(Pin(Kind.Videos, path), sedge.ink)
                GlyphButton(R.drawable.ph_dots_three_vertical, "More") { more = true }
            }
        }
        if (shelf.read && videos.isEmpty() && beneath.isEmpty()) Quiet(R.drawable.ph_folder, "This folder is empty", "Its videos were moved, hidden or deleted.") else VideoGrid(videos, Lineup.folder(path), go, beneath)
    }
    if (more) PinMenu(Pin(Kind.Videos, path), videoCount(videos.size + beneath.sumOf { it.tracks.size }), onHidden = go::back) { more = false }
}

/** What can be done with one video or song. */
@Composable
fun TrackMenu(t: Track, go: Go, playlist: String? = null, onClose: () -> Unit) {
    val context = LocalContext.current
    var adding by remember { mutableStateOf(false) }
    val deleted = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) { if (it.resultCode == android.app.Activity.RESULT_OK) { Library.read(); onClose() } }
    if (adding) return AddToPlaylist(listOf(t.loc), onClose)
    val about = listOfNotNull(t.artist.ifEmpty { null }, t.album.ifEmpty { null }, clock(t.duration).takeIf { t.duration > 0 }, if (t.height > 0) "${t.width} × ${t.height}" else null, megabytes(t.size).takeIf { t.size > 0 }).joinToString("  ·  ")
    Menu(t.title, about, onClose) {
        if (t.video) {
            PickRow("Play from the beginning", false, R.drawable.ph_arrow_counter_clockwise) { onClose(); doing { Fireside.act("forget", "loc" to t.loc); main { PlayerLink.play(context, Lineup.folder(t.folder), t) } } }
            PickRow("Listen", false, R.drawable.ph_headphones, "Plays the sound in the background, like music") { onClose(); PlayerLink.play(context, Lineup.folder(t.folder), t.loc, soundOnly = true) }
            PickRow("Forget where I stopped", false, R.drawable.ph_x) { onClose(); doing { Fireside.act("forget", "loc" to t.loc) } }
        } else {
            PickRow("Play next", false, R.drawable.ph_queue) { onClose(); PlayerLink.queue(context, Lineup.ONE, t.loc, next = true, "“${t.title}”") }
            PickRow("Add to queue", false, R.drawable.ph_list_plus) { onClose(); PlayerLink.queue(context, Lineup.ONE, t.loc, next = false, "“${t.title}”") }
        }
        if (playlist == null) PickRow("Add to a playlist", false, R.drawable.ph_playlist) { adding = true }
        if (!t.video) {
            PickRow("Go to album", false, R.drawable.ph_vinyl_record) { onClose(); go.album(t.albumId) }
            PickRow("Go to artist", false, R.drawable.ph_user) { onClose(); go.artist(t.artist) }
        }
        if (t.id != 0L) PickRow("Share", false, R.drawable.ph_share_network) { onClose(); share(context, t) }
        if (t.id != 0L && Build.VERSION.SDK_INT >= 30) PickRow("Delete from this phone", false, R.drawable.ph_trash, tint = MaterialTheme.colorScheme.error) {
            // Android itself asks "are you sure".
            deleted.launch(IntentSenderRequest.Builder(MediaStore.createDeleteRequest(context.contentResolver, listOf(t.uri)).intentSender).build())
        }
        Spacer(Modifier.size(1.dp))
    }
}

fun share(context: Context, t: Track) {
    val send = Intent(Intent.ACTION_SEND).setType(if (t.video) "video/*" else "audio/*").putExtra(Intent.EXTRA_STREAM, t.uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    context.startActivity(Intent.createChooser(send, null))
}

/** Work on the player and screens belongs to the main thread. */
suspend fun main(block: () -> Unit) = withContext(Dispatchers.Main) { block() }
