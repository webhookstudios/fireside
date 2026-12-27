package io.github.webhookstudios.fireside.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Branch
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Kind
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Pin
import io.github.webhookstudios.fireside.core.Playlist
import io.github.webhookstudios.fireside.core.branches
import io.github.webhookstudios.fireside.core.rows
import io.github.webhookstudios.fireside.play.songCount
import io.github.webhookstudios.fireside.play.videoCount

/** What Home shows: its rows, and tiles for folders and playlists with the size of their grid. */
@Composable
fun HomeSettingsPage(go: Go) {
    val s = rememberSettings()
    val shelf = rememberShelf()
    var kind by rememberSaveable { mutableStateOf(Kind.Videos) }
    val video = kind == Kind.Videos
    val on = kind.on(s)
    val lists = rememberLoaded("playlists") { Fireside.get<List<Playlist>>("playlists") }.value
    val found = remember(shelf, kind) { if (kind == Kind.Playlists) emptyList() else branches(if (video) shelf.videos else shelf.songs) }
    // Folders on Home should be in sight from the start, however deep they are.
    var open by rememberSaveable(kind, found.isEmpty()) { mutableStateOf(found.holding(on)) }
    val list = remember(found, open) { found.rows(open) }
    val carets = found.any { it.inside.isNotEmpty() }
    val browse = rememberFolderPicker { uri -> star(Pin(kind, Library.add(uri, video).first), true) }
    Column(Modifier.fillMaxSize()) {
        BackBar("Customize Home", go)
        LazyColumn(contentPadding = ListEnd) {
            item {
                Section("Rows")
                Toggle("Continue watching", "Videos you stopped partway", s.home_going) { Fireside.set("home_going" to it) }
                Toggle("Played lately", "Albums you listened to last", s.home_played) { Fireside.set("home_played" to it) }
                Toggle("Channels and streams", "The ones you watched last", s.home_channels) { Fireside.set("home_channels" to it) }
                Toggle("New videos", "The latest videos on this phone", s.new_videos) { Fireside.set("new_videos" to it) }
                Toggle("New music", "The latest albums", s.new_music) { Fireside.set("new_music" to it) }
            }
            item {
                Section("Tiles")
                Text("Folders and playlists you turn on here open with one tap from Home. Each list has a size of its own. Hold a tile there to choose its cover.", Modifier.padding(horizontal = Edge).padding(bottom = 6.dp), style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
                Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Kind.entries.forEach { k -> Choice(k.title, k == kind) { kind = k } }
                }
                val (columns, rows) = s.grid(kind)
                GridSize(columns, rows) { c, r -> Fireside.grid(kind, c, r) }
            }
            items(list, key = { it.first.path }) { (b, deep) ->
                val inside = if (b.path in open) 0 else on.count { it.startsWith("${b.path}/") }
                val about = listOfNotNull(if (video) videoCount(b.count) else songCount(b.count), if (inside > 0) "$inside inside on Home" else b.place.takeIf { deep == 0 && it.isNotEmpty() }).joinToString("  ·  ")
                BranchRow(b, deep, about, b.path in on, carets, b.path in open, Modifier.animateItem(), onOpen = { open = if (b.path in open) open - b.path else open + b.path }) { Fireside.pin(Pin(kind, b.path), it) }
            }
            if (kind == Kind.Playlists) {
                items(lists.orEmpty(), key = { "playlist ${it.name}" }) { p -> Toggle(p.name, itemCount(p.items.size), p.name in on) { Fireside.pin(Pin(kind, p.name), it) } }
                if (lists != null && lists.isEmpty()) item { Text("No playlists yet. You can make one under Music.", Modifier.padding(horizontal = Edge, vertical = 12.dp), style = MaterialTheme.typography.bodyMedium, color = sedge.muted) }
            } else item {
                Row(Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = browse).heightIn(min = 60.dp).padding(horizontal = Edge, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Glyph(R.drawable.ph_folder_plus, null, Modifier.padding(end = 16.dp), tint = sedge.accent)
                    Column {
                        Text("Browse for a folder", style = MaterialTheme.typography.titleMedium)
                        Text("One that isn't listed here, such as on a USB drive", style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
                    }
                }
            }
            if (video && s.starred.isNotEmpty()) item {
                Toggle("Show the videos themselves", "Each video folder gets a grid of what's in it instead of a tile", s.home_folders == "videos") { Fireside.set("home_folders" to if (it) "videos" else "folders") }
            }
            // Room below a short list, so the page doesn't jump when another one is picked.
            item(key = "room") {
                val rows = if (kind == Kind.Playlists) lists.orEmpty().size.coerceAtLeast(1) else list.size + 1
                Spacer(Modifier.fillParentMaxHeight((0.72f - rows * 0.085f).coerceIn(0f, 1f)))
            }
        }
    }
}

/** The folders to open so that every one of [paths] can be seen. */
private fun List<Branch>.holding(paths: List<String>): List<String> =
    flatMap { b -> b.inside.holding(paths).let { deeper -> if (deeper.isNotEmpty() || b.inside.any { it.path in paths }) deeper + b.path else deeper } }

@Composable
private fun GridSize(columns: Int, rows: Int, onChange: suspend (Int, Int) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(horizontal = Edge).padding(top = 8.dp), verticalAlignment = Alignment.Top) {
        Column(Modifier.weight(1f).padding(end = 16.dp)) {
            Text("Columns", style = MaterialTheme.typography.titleMedium)
            Sizes(5, columns, "column") { onChange(it, rows) }
            Text("Rows", Modifier.padding(top = 6.dp), style = MaterialTheme.typography.titleMedium)
            Sizes(6, rows, "row") { onChange(columns, it) }
        }
        // The top of a small phone, as Home will look.
        Box(Modifier.padding(top = 4.dp).width(84.dp).height(138.dp).clip(RoundedCornerShape(12.dp)).background(sedge.page).border(1.dp, sedge.line, RoundedCornerShape(12.dp)).padding(8.dp)) {
            val gap = if (columns > 3) 2.dp else 3.dp
            Column(verticalArrangement = Arrangement.spacedBy(gap)) {
                Box(Modifier.padding(bottom = 3.dp).width(30.dp).height(4.dp).clip(RoundedCornerShape(2.dp)).background(sedge.muted))
                repeat(rows) {
                    Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
                        repeat(columns) { Box(Modifier.weight(1f).aspectRatio(1.45f).clip(RoundedCornerShape(3.dp)).background(sedge.accentBg)) }
                    }
                }
            }
        }
    }
    val n = columns * rows
    Text((if (n == 1) "Shows one." else "Shows up to $n.") + " “All” opens the rest.", Modifier.padding(horizontal = Edge).padding(top = 6.dp), style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
}

@Composable
private fun Sizes(most: Int, chosen: Int, what: String, onPick: suspend (Int) -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        for (n in 1..most) Choice("$n", n == chosen, label = if (n == 1) "1 $what" else "$n ${what}s") { doing { onPick(n) } }
    }
}
