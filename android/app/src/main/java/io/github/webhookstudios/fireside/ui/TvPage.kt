package io.github.webhookstudios.fireside.ui

import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Channel
import io.github.webhookstudios.fireside.core.Channels
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.FiresideError
import io.github.webhookstudios.fireside.core.Imported
import io.github.webhookstudios.fireside.core.Tv
import io.github.webhookstudios.fireside.core.TvList
import io.github.webhookstudios.fireside.play.CoverProvider
import io.github.webhookstudios.fireside.play.Lineup
import io.github.webhookstudios.fireside.play.channelCount

private const val FAVORITES = "\u0000favorites"

@Composable
fun TvPage(go: Go) {
    val tv = rememberLoaded("tv") { Fireside.get<Tv>("tv") }.value
    val context = LocalContext.current
    val now by rememberNow()
    var q by rememberSaveable { mutableStateOf("") }
    var group by rememberSaveable { mutableStateOf("") }
    var adding by remember { mutableStateOf(false) }
    // A group can disappear with its list.
    LaunchedEffect(tv) { if (tv != null && (if (group == FAVORITES) tv.favorites == 0 else group.isNotEmpty() && group !in tv.groups)) group = "" }
    Column(Modifier.fillMaxSize()) {
        PageTitle("Live TV") {
            if ((tv?.total ?: 0) > 0) GlyphButton(R.drawable.ph_sliders_horizontal, "Choose channels") { go.to("channels") }
            GlyphButton(R.drawable.ph_plus, "Add channels") { adding = true }
        }
        when {
            tv == null -> {}
            tv.total == 0 -> Quiet(
                R.drawable.ph_television_simple, "Your channels go here",
                "Fireside comes with none. Add a channel list you have, as a .m3u or .m3u8 file or its web address, or one channel at a time.",
            ) { Pill("Add channels", icon = R.drawable.ph_plus, filled = true) { adding = true } }
            tv.on == 0 -> Quiet(R.drawable.ph_television_simple, "All channels are off", "Turn on the ones you'd like to see here.") { Pill("Choose channels", icon = R.drawable.ph_sliders_horizontal) { go.to("channels") } }
            else -> {
                SearchField(q, "Search ${channelCount(tv.on)}", Modifier.padding(horizontal = Edge), { q = it }) {}
                if (tv.groups.size > 1 || tv.favorites > 0) LazyRow(Modifier.padding(top = 4.dp), contentPadding = PaddingValues(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    item { Choice("All", group.isEmpty()) { group = "" } }
                    if (tv.favorites > 0) item { Choice("Favorites", group == FAVORITES, R.drawable.ph_heart) { group = FAVORITES } }
                    items(tv.groups.filter { it.isNotEmpty() }) { g -> Choice(g, group == g) { group = g } }
                }
                val page = rememberLoaded("channels:$q:$group") { Fireside.get<Channels>("channels", "q" to q, "group" to if (group == FAVORITES) "" else group, "favorites" to (group == FAVORITES)) }
                val list = page.value
                if (list != null && list.channels.isEmpty()) Quiet(R.drawable.ph_magnifying_glass, "No channel like that", "Try fewer letters, or another group.")
                LazyColumn(contentPadding = ListEnd) {
                    items(list?.channels.orEmpty(), key = { it.url }) { c ->
                        ChannelRow(c, now) { PlayerLink.play(context, if (group == FAVORITES) Lineup.FAVORITES else if (group.isNotEmpty()) Lineup.group(group) else Lineup.TV, c.url, video = true) }
                    }
                    if (list != null && list.found > list.channels.size) item { More(list) }
                }
            }
        }
    }
    if (adding) AddChannels { adding = false }
}

@Composable
private fun More(list: Channels) = Text(
    "Showing the first ${"%,d".format(list.channels.size)} of ${"%,d".format(list.found)}. Search or pick a group to find the rest.",
    Modifier.padding(horizontal = Edge, vertical = 16.dp), style = MaterialTheme.typography.bodySmall, color = sedge.muted,
)

@Composable
fun ChannelRow(c: Channel, now: Now, onClick: () -> Unit) {
    val current = now.loc == c.url
    Row(Modifier.fillMaxWidth().clickable(onClickLabel = "Watch", onClick = onClick).padding(start = Edge, end = 8.dp, top = 6.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Cover(CoverProvider.logo(c.logo, c.url, c.name), c.name, Modifier.size(56.dp, 46.dp), round = 10.dp, letter = 20, logo = true)
        Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
            Text(c.name, style = MaterialTheme.typography.titleSmall, color = if (current) sedge.accent else sedge.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (c.group.isNotEmpty()) Text(c.group, style = MaterialTheme.typography.bodySmall, color = sedge.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (current) Flicker(now.playing, Modifier.size(20.dp))
        GlyphButton(if (c.favorite) R.drawable.ph_heart_fill else R.drawable.ph_heart, if (c.favorite) "Remove from favorites" else "Add to favorites", size = 22.dp, tint = if (c.favorite) sedge.accent else sedge.muted) {
            doing { Fireside.act("tv_favorite", "url" to c.url, "on" to !c.favorite) }
        }
    }
}

@Composable
private fun AddChannels(onClose: () -> Unit) {
    val context = LocalContext.current
    var how by rememberSaveable { mutableStateOf("") }
    val file = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { from ->
        if (from != null) doing {
            val name = context.contentResolver.query(from, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "Channels.m3u"
            if (name.substringAfterLast('.').lowercase() !in listOf("m3u", "m3u8", "txt")) throw FiresideError("That isn't a channel list. It should be a .m3u or .m3u8 file.")
            val bytes = context.contentResolver.openInputStream(from)?.use { it.readAtMost(40 * 1024 * 1024) } ?: throw FiresideError("Couldn't open that file.")
            say(Fireside.get<Imported>("tv_file", "name" to name, "text" to bytes.decodeToString()).words)
            Fireside.changed()
        }
        onClose()
    }
    when (how) {
        "" -> Menu("Add channels", "Only add channels you have the right to watch.", onClose) {
            PickRow("A channel list file", false, R.drawable.ph_file_plus, "A .m3u or .m3u8 file on this phone") { file.launch(arrayOf("*/*")) }
            PickRow("A list's web address", false, R.drawable.ph_link_simple, "Fireside can update it later") { how = "web" }
            PickRow("One channel", false, R.drawable.ph_television_simple, "Its name and stream address") { how = "one" }
        }
        "web" -> Asking("Add a channel list", "https://", "Add", about = "The web address of a .m3u or .m3u8 list.", onClose = onClose) { url ->
            doing {
                say("Getting the list…")
                say(Fireside.get<Imported>("tv_web", "url" to url).words)
                Fireside.changed()
            }
        }
        "one" -> {
            var name by remember { mutableStateOf(TextFieldValue()) }
            var url by remember { mutableStateOf(TextFieldValue()) }
            val done = { if (name.text.isNotBlank() && url.text.isNotBlank()) { onClose(); doing { Fireside.act("tv_add", "name" to name.text.trim(), "url" to url.text.trim(), "group" to ""); say("“${name.text.trim()}” added") } } }
            AlertDialog(
                onDismissRequest = onClose, containerColor = sedge.popover,
                title = { Text("Add a channel", style = MaterialTheme.typography.titleLarge) },
                text = { Column(verticalArrangement = Arrangement.spacedBy(10.dp)) { Field(name, "Name", action = ImeAction.Next) { name = it }; Field(url, "Stream address", web = true, onDone = done) { url = it } } },
                confirmButton = { QuietButton("Add", onClick = done) },
                dismissButton = { QuietButton("Cancel", color = sedge.muted, onClick = onClose) },
            )
        }
    }
}

fun java.io.InputStream.readAtMost(limit: Int): ByteArray {
    val out = java.io.ByteArrayOutputStream()
    val buffer = ByteArray(64 * 1024)
    while (true) {
        val n = read(buffer)
        if (n < 0) return out.toByteArray()
        out.write(buffer, 0, n)
        if (out.size() > limit) throw FiresideError("That file is too big to be a channel list.")
    }
}

/** Lists that were added, and which of their channels show under Live TV. */
@Composable
fun ChannelsPage(go: Go) {
    val tv = rememberLoaded("tv") { Fireside.get<Tv>("tv") }.value ?: return
    var q by rememberSaveable { mutableStateOf("") }
    var group by rememberSaveable { mutableStateOf("") }
    var about by remember { mutableStateOf<TvList?>(null) }
    val list = rememberLoaded("every:$q:$group") { Fireside.get<Channels>("channels", "every" to true, "q" to q, "group" to group) }.value
    Column(Modifier.fillMaxSize()) {
        BackBar("Choose channels", go)
        if (tv.total == 0) return@Column Quiet(R.drawable.ph_television_simple, "No channels", "Add some under Live TV first.")
        LazyColumn(contentPadding = ListEnd) {
            item { Section("Your lists") }
            items(tv.lists, key = { "list:" + it.name }) { l ->
                Row(Modifier.fillMaxWidth().clickable { about = l }.padding(start = Edge, end = 8.dp, top = 6.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(l.name.ifEmpty { "Added one by one" }, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(if (l.on == l.count) channelCount(l.count) else "${"%,d".format(l.on)} of ${channelCount(l.count)} on", style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
                    }
                    GlyphButton(R.drawable.ph_dots_three_vertical, "More about ${l.name}", size = 20.dp, tint = sedge.muted) { about = l }
                }
            }
            item { Section("Channels") }
            item { SearchField(q, "Search ${channelCount(tv.total)}", Modifier.padding(horizontal = Edge), { q = it }) {} }
            if (tv.all_groups.size > 1) item {
                LazyRow(contentPadding = PaddingValues(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    item { Choice("All", group.isEmpty()) { group = "" } }
                    items(tv.all_groups) { g -> Choice(g.ifEmpty { "Other" }, group == g) { group = g } }
                }
            }
            if (q.isEmpty()) item {
                Row(Modifier.padding(horizontal = Edge - 12.dp)) {
                    val which = if (group.isEmpty()) emptyArray<Pair<String, Any?>>() else arrayOf("group" to group)
                    QuietButton("Turn ${group.ifEmpty { "all" }} on") { doing { Fireside.act("tv_on", "on" to true, *which) } }
                    QuietButton("Off") { doing { Fireside.act("tv_on", "on" to false, *which) } }
                }
            }
            items(list?.channels.orEmpty(), key = { it.url }) { c ->
                Row(Modifier.fillMaxWidth().toggleable(c.on, role = Role.Switch) { doing { Fireside.act("tv_on", "urls" to listOf(c.url), "on" to it) } }.padding(horizontal = Edge, vertical = 5.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f).padding(end = 14.dp)) {
                        Text(c.name, style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        if (c.group.isNotEmpty()) Text(c.group, style = MaterialTheme.typography.bodySmall, color = sedge.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    Switch(c.on, null)
                }
            }
            if (list != null && list.found > list.channels.size) item { More(list) }
        }
    }
    about?.let { l ->
        Menu(l.name.ifEmpty { "Added one by one" }, channelCount(l.count), { about = null }) {
            if (l.url.isNotEmpty()) PickRow("Update from the web", false, R.drawable.ph_arrows_clockwise) { about = null; doing { say("Getting the list…"); say(Fireside.get<Imported>("tv_web", "url" to l.url).words.ifEmpty { "Nothing new" }); Fireside.changed() } }
            PickRow("Turn all on", false, R.drawable.ph_check) { about = null; doing { Fireside.act("tv_on", "list" to l.name, "on" to true) } }
            PickRow("Turn all off", false, R.drawable.ph_x) { about = null; doing { Fireside.act("tv_on", "list" to l.name, "on" to false) } }
            PickRow("Remove this list", false, R.drawable.ph_trash, "Its channels leave Fireside", tint = MaterialTheme.colorScheme.error) { about = null; doing { Fireside.act("tv_remove", "list" to l.name); say("Removed") } }
        }
    }
}
