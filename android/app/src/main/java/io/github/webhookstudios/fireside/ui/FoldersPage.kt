package io.github.webhookstudios.fireside.ui

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Added
import io.github.webhookstudios.fireside.core.Branch
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Folder
import io.github.webhookstudios.fireside.core.FolderCovers
import io.github.webhookstudios.fireside.core.Kind
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Pin
import io.github.webhookstudios.fireside.core.Playlist
import io.github.webhookstudios.fireside.core.Rules
import io.github.webhookstudios.fireside.core.branches
import io.github.webhookstudios.fireside.core.folderName
import io.github.webhookstudios.fireside.core.rows
import io.github.webhookstudios.fireside.core.volume
import io.github.webhookstudios.fireside.play.Items
import io.github.webhookstudios.fireside.play.songCount
import io.github.webhookstudios.fireside.play.videoCount

private fun hiddenIn(video: Boolean) = if (video) "hidden_videos" else "hidden_music"
private fun addedTo(video: Boolean) = if (video) "added_videos" else "added_music"
private fun count(n: Int, video: Boolean) = if (video) videoCount(n) else songCount(n)
private fun named(path: String) = "“${folderName(path)}”"

/** Android's own folder picker. Gives back the function that opens it. */
@Composable
fun rememberFolderPicker(onPicked: suspend (Uri) -> Unit): () -> Unit {
    val ask = rememberLauncherForActivityResult(object : ActivityResultContracts.OpenDocumentTree() {
        override fun createIntent(context: android.content.Context, input: Uri?) = super.createIntent(context, input).putExtra(Intent.EXTRA_LOCAL_ONLY, true)
    }) { uri -> if (uri != null) doing { onPicked(uri) } }
    return { try { ask.launch(null) } catch (_: ActivityNotFoundException) { say("This phone has no folder picker.") } }
}

/** What shows in Videos or in Music: folders to add, to hide and to bring back. */
@Composable
fun FoldersPage(video: Boolean, go: Go) {
    val shelf = rememberShelf()
    val set = rememberSettings()
    val add = rememberFolderPicker { uri ->
        val (path, new) = Library.add(uri, video)
        say(if (new) "${named(path)} is in ${if (video) "Videos" else "Music"} now" else "Fireside already shows ${named(path)}")
    }
    val added = set.added(video)
    val paths = remember(added) { added.mapNotNull { Added.path(Uri.parse(it)) } }
    val rules = remember(set.hidden(video)) { Rules(set.hidden(video)) }
    // Added ones have a list of their own, where they're taken out rather than hidden.
    val found = remember(shelf, paths) { branches((if (video) shelf.allVideos else shelf.allSongs).filter { t -> t.id != 0L }) }
    var open by rememberSaveable { mutableStateOf(emptyList<String>()) }
    val rows = remember(found, open) { found.rows(open) }
    val carets = found.any { it.inside.isNotEmpty() }
    Column(Modifier.fillMaxSize()) {
        BackBar(if (video) "Video folders" else "Music folders", go)
        LazyColumn(contentPadding = ListEnd) {
            item {
                Row(Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = add).heightIn(min = 60.dp).padding(horizontal = Edge, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Glyph(R.drawable.ph_folder_plus, null, Modifier.padding(end = 16.dp), tint = sedge.accent)
                    Column {
                        Text("Add a folder", style = MaterialTheme.typography.titleMedium)
                        Text("For ones Android leaves out, like a USB drive or a hidden folder. To see hidden ones, open the ⋮ menu in the list that comes up.", style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
                    }
                }
            }
            if (added.isNotEmpty()) {
                item { Section("Added by you") }
                items(added, key = { it }) { tree ->
                    val path = Added.path(Uri.parse(tree)).orEmpty()
                    val n = shelf.added[tree]
                    Row(Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(start = Edge, end = 8.dp, top = 6.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                        Column(Modifier.weight(1f).padding(end = 12.dp)) {
                            Text(path.removePrefix(volume(path)).trim('/').substringAfterLast('/').ifEmpty { "USB drive or card" }, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(if (n == null) "Looking…" else if (n < 0) "Can't be reached right now" else count(n, video), style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
                        }
                        GlyphButton(R.drawable.ph_x, "Take out ${named(path)}", size = 20.dp) {
                            doing {
                                Fireside.folder(addedTo(video), tree, false)
                                Library.read()
                                say("${named(path)} was taken out. Its files are still there.", "Undo") { Fireside.folder(addedTo(video), tree, true); Library.read() }
                            }
                        }
                    }
                }
            }
            if (rows.isNotEmpty()) {
                item { Section("On this phone") }
                item { Text("Turn a folder off to keep it out of ${if (video) "Videos, Home" else "Music, Home, your car"} and search. Nothing is deleted.", Modifier.padding(horizontal = Edge).padding(bottom = 6.dp), style = MaterialTheme.typography.bodyMedium, color = sedge.muted) }
            }
            items(rows, key = { it.first.path }) { (b, deep) ->
                val above = rules.above(b.path)
                val on = b.path !in rules.hidden && above == null
                val partly = if (on) rules.beneath(b.path).size else 0
                val about = listOfNotNull(
                    count(b.count, video),
                    if (above != null) "hidden with ${named(above)}" else if (partly > 0) "$partly hidden inside" else b.place.takeIf { deep == 0 && it.isNotEmpty() },
                ).joinToString("  ·  ")
                BranchRow(b, deep, about, on, carets, b.path in open, Modifier.animateItem(), above == null, { open = if (b.path in open) open - b.path else open + b.path }) { Fireside.folder(hiddenIn(video), b.path, !it) }
            }
        }
    }
}

/** One folder in a tree of them, with a switch. */
@Composable
fun BranchRow(b: Branch, deep: Int, about: String, on: Boolean, carets: Boolean, open: Boolean, modifier: Modifier, enabled: Boolean = true, onOpen: () -> Unit, onChange: suspend (Boolean) -> Unit) {
    Row(modifier.fillMaxWidth().padding(start = (deep * 22).dp), verticalAlignment = Alignment.CenterVertically) {
        if (b.inside.isNotEmpty()) GlyphButton(R.drawable.ph_caret_right, if (open) "Close ${b.name}" else "Show what's in ${b.name}", Modifier.padding(start = 6.dp).rotate(if (open) 90f else 0f), size = 18.dp, tint = sedge.muted, onClick = onOpen)
        else Spacer(Modifier.width(if (carets) 54.dp else Edge))
        Row(
            Modifier.weight(1f).toggleable(on, enabled = enabled, role = Role.Switch) { doing { onChange(it) } }
                .heightIn(min = 60.dp).padding(end = Edge, top = 6.dp, bottom = 6.dp).alpha(if (enabled) 1f else 0.5f),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f).padding(start = if (carets) 2.dp else 0.dp, end = 16.dp)) {
                Text(b.name, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(about, style = MaterialTheme.typography.bodyMedium, color = sedge.muted, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
            }
            Switch(on, null, enabled = enabled)
        }
    }
}

/** A folder among videos or songs. Holding it opens its menu. */
@Composable
fun FolderRow(f: Folder, kind: Kind, modifier: Modifier, onOpen: () -> Unit) {
    var menu by remember { mutableStateOf(false) }
    val pin = Pin(kind, f.path)
    val about = count(f.tracks.size, kind == Kind.Videos)
    // The whole width can be tapped; the caller's padding only moves what's in it.
    Row(Modifier.fillMaxWidth().combinedClickable(onLongClickLabel = "More", onLongClick = { menu = true }, onClick = onOpen).then(modifier).padding(vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) {
        Box {
            Cover(Items.art(f.tracks.maxBy { it.added }), f.name, if (kind == Kind.Videos) Modifier.size(84.dp, 52.dp) else Modifier.size(52.dp), round = 10.dp)
            // A small folder on the picture, to tell it from a video.
            Box(Modifier.align(Alignment.BottomEnd).padding(4.dp).clip(RoundedCornerShape(6.dp)).background(sedge.page).padding(3.dp)) { Glyph(R.drawable.ph_folder_fill, null, size = 14.dp, tint = sedge.accent) }
        }
        Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
            Text(f.name, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(about, style = MaterialTheme.typography.bodySmall, color = sedge.muted)
        }
        StarButton(pin)
    }
    if (menu) PinMenu(pin, about) { menu = false }
}

/** Keeps something on Home, or takes it off again. */
fun star(pin: Pin, on: Boolean) = doing {
    Fireside.pin(pin, on)
    say(if (on) "“${pin.name}” is on Home now" else "“${pin.name}” is off Home", if (on) null else "Undo") { Fireside.pin(pin, true) }
}

@Composable
fun StarButton(pin: Pin, tint: Color = sedge.muted) {
    val on = pin.id in pin.kind.on(rememberSettings())
    GlyphButton(if (on) R.drawable.ph_star_fill else R.drawable.ph_star, if (on) "Take “${pin.name}” off Home" else "Keep “${pin.name}” on Home", size = 22.dp, tint = if (on) sedge.accent else tint) { star(pin, !on) }
}

/** The rows of a menu that are about Home: the cover once it's there, and putting it there. */
@Composable
fun HomeRows(pin: Pin, onCover: () -> Unit, onClose: () -> Unit) {
    val on = pin.id in pin.kind.on(rememberSettings())
    if (on) PickRow("Cover image", false, R.drawable.ph_image, "What it looks like on Home", onClick = onCover)
    PickRow(if (on) "Take off Home" else "Keep on Home", false, if (on) R.drawable.ph_star_fill else R.drawable.ph_star, if (on) null else "One tap away on the main screen") { onClose(); star(pin, !on) }
}

/** What can be done with a folder, or with a tile on Home. */
@Composable
fun PinMenu(pin: Pin, about: String?, onHidden: () -> Unit = {}, onClose: () -> Unit) {
    var covering by rememberSaveable { mutableStateOf(false) }
    if (covering) CoverSheet(pin, onClose) else Menu(pin.name, about, onClose) {
        HomeRows(pin, { covering = true }, onClose)
        if (pin.kind != Kind.Playlists) PickRow("Hide this folder", false, R.drawable.ph_eye_slash, "Keeps it out of ${pin.kind.name}, Home and search. Nothing is deleted.") {
            onClose()
            onHidden()
            val list = hiddenIn(pin.kind == Kind.Videos)
            doing {
                Fireside.folder(list, pin.id, true)
                say("“${pin.name}” is hidden", "Undo") { Fireside.folder(list, pin.id, false) }
            }
        }
    }
}

/** Chooses what a tile on Home looks like: an icon, a picture from the phone or one of what's inside. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CoverSheet(pin: Pin, onClose: () -> Unit) {
    val context = LocalContext.current
    val set = rememberSettings()
    val shelf = rememberShelf()
    val lists = rememberLoaded("playlists") { Fireside.get<List<Playlist>>("playlists") }.value
    // Songs of one album share a picture, so one of them will do.
    val inside = remember(shelf, pin, lists) {
        val all = when (pin.kind) {
            Kind.Videos -> shelf.inside(pin.id)
            Kind.Music -> shelf.inside(pin.id, music = true)
            Kind.Playlists -> lists?.firstOrNull { it.name == pin.id }?.items.orEmpty().mapNotNull(shelf::find)
        }
        all.distinctBy { if (it.video || it.albumId == 0L) it.loc else "${it.albumId}" }.take(60)
    }
    // The sheet stays until a picture comes back, and when none was picked.
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri -> if (uri != null) doing { FolderCovers.picture(context, pin.key, uri); main { onClose() } } }
    ModalBottomSheet(onClose, containerColor = sedge.popover) {
        Text("Cover for “${pin.name}”", Modifier.fillMaxWidth().padding(horizontal = Edge), style = MaterialTheme.typography.titleLarge, maxLines = 2, overflow = TextOverflow.Ellipsis)
        LazyVerticalGrid(
            GridCells.Adaptive(104.dp), contentPadding = PaddingValues(start = Edge, end = Edge, top = 14.dp, bottom = 28.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item { CoverChoice(if (pin.kind == Kind.Playlists) "Playlist icon" else "Folder icon", FolderCovers.art(context, pin.key, set, shelf) == null, { onClose(); doing { FolderCovers.none(context, pin.key) } }) { Glyph(icon(pin.kind), null, size = 34.dp, tint = sedge.accent) } }
            item {
                val mine = if (FolderCovers.isPicture(pin.key, set)) FolderCovers.art(context, pin.key, set, shelf) else null
                CoverChoice(if (mine == null) "Choose a picture" else "Another picture", mine != null, { pick.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }) {
                    if (mine != null) AsyncImage(mine, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) else Glyph(R.drawable.ph_image, null, size = 30.dp, tint = sedge.accent)
                }
            }
            items(inside, key = { it.loc }) { t ->
                val name = if (t.video) t.title else t.album.ifEmpty { t.title }
                CoverChoice(name, FolderCovers.isItem(pin.key, set, t), { onClose(); doing { FolderCovers.item(context, pin.key, t) } }) { Cover(Items.art(t), name, Modifier.fillMaxSize(), round = 12.dp) }
            }
        }
    }
}

private fun icon(kind: Kind) = when (kind) {
    Kind.Videos -> R.drawable.ph_folder_fill
    Kind.Music -> R.drawable.ph_music_notes_fill
    Kind.Playlists -> R.drawable.ph_playlist
}

@Composable
private fun CoverChoice(name: String, chosen: Boolean, onClick: () -> Unit, picture: @Composable () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Column(Modifier.clip(shape).clickable(role = Role.RadioButton, onClick = onClick).semantics { selected = chosen }) {
        Box(Modifier.fillMaxWidth().aspectRatio(4 / 3f).clip(shape).background(sedge.tint).border(if (chosen) 3.dp else 0.dp, if (chosen) sedge.accent else Color.Transparent, shape), contentAlignment = Alignment.Center) { picture() }
        Text(name, Modifier.padding(horizontal = 2.dp, vertical = 5.dp), style = MaterialTheme.typography.labelSmall, color = if (chosen) sedge.accent else sedge.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** Something on Home, with its cover or an icon. */
@Composable
fun PinTile(pin: Pin, about: String, columns: Int, modifier: Modifier, onLong: () -> Unit, onOpen: () -> Unit) {
    val context = LocalContext.current
    val set = rememberSettings()
    val shelf = rememberShelf()
    val art = remember(pin, set.folder_covers[pin.key], shelf) { FolderCovers.art(context, pin.key, set, shelf) }
    val small = columns > 2
    val shape = RoundedCornerShape(if (small) 12.dp else 16.dp)
    Column(modifier.clip(shape).combinedClickable(onLongClickLabel = "More", onLongClick = onLong, onClick = onOpen)) {
        Box(Modifier.fillMaxWidth().aspectRatio(if (columns == 1) 16 / 9f else 4 / 3f).clip(shape).background(sedge.tint), contentAlignment = Alignment.Center) {
            Glyph(icon(pin.kind), null, size = if (columns == 1) 72.dp else if (columns == 2) 54.dp else if (columns == 3) 40.dp else 30.dp, tint = sedge.accent)
            if (art != null) AsyncImage(art, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        }
        Text(pin.name, Modifier.padding(top = 7.dp, start = 2.dp, end = 2.dp), style = if (small) MaterialTheme.typography.labelMedium else MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(about, Modifier.padding(start = 2.dp, end = 2.dp, bottom = 4.dp), style = MaterialTheme.typography.bodySmall, color = sedge.muted, maxLines = 1)
    }
}

fun itemCount(n: Int) = if (n == 1) "1 item" else "$n items"
