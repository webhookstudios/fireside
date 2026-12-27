package io.github.webhookstudios.fireside.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import io.github.webhookstudios.fireside.BuildConfig
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Fireside

private class Pick(val title: String, val options: List<Pair<Any, String>>, val chosen: Any, val run: suspend (Any) -> Unit)

@Composable
fun SettingsPage(go: Go) {
    val s = rememberSettings()
    var pick by remember { mutableStateOf<Pick?>(null) }
    var clearing by remember { mutableStateOf(false) }
    fun name(options: List<Pair<Any, String>>, id: Any) = options.firstOrNull { it.first == id }?.second ?: "$id"
    Column(Modifier.fillMaxSize()) {
        BackBar("Settings", go)
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 32.dp)) {
            Section("Look")
            Look()
            val behind = listOf("embers" to "Drifting embers", "cover" to "A warm glow", "plain" to "Plain")
            Row2("Behind music", name(behind, s.backdrop)) { pick = Pick("Behind music", behind, s.backdrop) { Fireside.set("backdrop" to it) } }

            Section("Home")
            Row2("Customize Home", "What shows there, with tiles for folders and playlists", R.drawable.ph_house) { go.to("home-settings") }

            Section("Folders")
            Row2("Video folders", hiding(s.hidden_videos.size, s.added_videos.size), R.drawable.ph_film_strip) { go.folders(video = true) }
            Row2("Music folders", hiding(s.hidden_music.size, s.added_music.size), R.drawable.ph_music_notes) { go.folders(video = false) }

            Section("Videos")
            val leaving = listOf("window" to "Shrink to a small window", "sound" to "Keep playing the sound", "pause" to "Pause")
            Row2("When you leave a video", name(leaving, s.leaving)) { pick = Pick("When you leave a video", leaving, s.leaving) { Fireside.set("leaving" to it) } }
            Toggle("Play the next one", "Go on to the next video when one ends", s.autoplay_next) { Fireside.set("autoplay_next" to it) }
            Toggle("Pick up where you left off", null, s.resume) { Fireside.set("resume" to it) }
            Toggle("Swipe for brightness and volume", "Up and down on the left and right side of a video", s.swipes) { Fireside.set("swipes" to it) }
            val seconds = listOf(5, 10, 15, 20, 30, 60).map { it to "$it seconds" }
            Row2("Skip length", "${s.skip} seconds") { pick = Pick("Skip length", seconds, s.skip) { Fireside.set("skip_seconds" to it) } }

            Section("Subtitles")
            Toggle("Show them when there are some", "Files beside a video with the same name are found too", s.sub_auto) { Fireside.set("sub_auto" to it) }
            val sizes = listOf(18 to "Small", 24 to "Medium", 32 to "Large", 42 to "Very large")
            Row2("Size", sizes.minBy { kotlin.math.abs(it.first - s.sub_size) }.second) { pick = Pick("Subtitle size", sizes, sizes.minBy { kotlin.math.abs(it.first - s.sub_size) }.first) { Fireside.set("sub_size" to it) } }

            Section("Sound")
            Row2("Equalizer", if (s.eq_on) "On" else "Off", R.drawable.ph_sliders_horizontal) { go.to("equalizer") }

            Section("Live TV")
            Toggle("Show Live TV", "Turn off to take it out of Fireside. Your channels are kept.", s.live_tv) { Fireside.set("live_tv" to it) }
            if (s.live_tv) Toggle("Channel logos", "Fetched from the addresses in your lists", s.channel_logos) { Fireside.set("channel_logos" to it) }

            Section("In the car")
            Row2("Set up Android Auto", "Your music on your car's screen", R.drawable.ph_car) { go.to("car") }

            Section("History")
            Row2("Clear history", "What you played and where you stopped") { clearing = true }

            // Quiet, but always in the same place.
            Row(Modifier.padding(start = Edge - 12.dp, top = 18.dp), verticalAlignment = Alignment.CenterVertically) {
                QuietButton("Legal & privacy", color = sedge.muted) { go.to("legal") }
                Text("Fireside ${BuildConfig.VERSION_NAME}, by webhookstudios", style = MaterialTheme.typography.bodySmall, color = sedge.muted)
            }
        }
    }
    pick?.let { p ->
        ModalBottomSheet({ pick = null }, containerColor = sedge.popover) {
            Column(Modifier.padding(bottom = 20.dp)) {
                Text(p.title, Modifier.fillMaxWidth().padding(bottom = 6.dp), style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
                p.options.forEach { (id, name) -> PickRow(name, id == p.chosen) { pick = null; doing { p.run(id) } } }
            }
        }
    }
    if (clearing) AlertDialog(
        onDismissRequest = { clearing = false }, containerColor = sedge.popover,
        title = { Text("Clear history?", style = MaterialTheme.typography.titleLarge) },
        text = { Text("Fireside forgets what you played and where you stopped. Your files, playlists and channels stay.", style = MaterialTheme.typography.bodyMedium) },
        confirmButton = { QuietButton("Clear") { clearing = false; doing { Fireside.act("clear_history"); Fireside.set("last" to ""); say("History cleared") } } },
        dismissButton = { QuietButton("Cancel", color = sedge.muted) { clearing = false } },
    )
}

private fun hiding(hidden: Int, added: Int) = listOfNotNull(if (hidden > 0) "$hidden hidden" else null, if (added > 0) "$added added" else null).joinToString(", ").ifEmpty { "Add or hide folders" }

/** The same twelve themes and ten accents as the desktop apps. */
@Composable
private fun Look() {
    val s = rememberSettings()
    val fixed = Themes.all[s.theme]?.dark
    // Open the row at the theme in use, with the one before it peeking in.
    val step = with(LocalDensity.current) { 94.dp.roundToPx() }
    val row = rememberScrollState((Themes.all.keys.indexOf(s.theme) * step - step / 2).coerceAtLeast(0))
    Column {
        Row(Modifier.horizontalScroll(row).padding(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Themes.all.forEach { (id, def) ->
                val p = remember(id, sedge.dark) { palette(id, s.scheme, "", sedge0(def.dark)) }
                val on = s.theme == id
                Column(Modifier.clip(RoundedCornerShape(14.dp)).clickable(role = Role.RadioButton) { doing { Fireside.set("theme" to id) } }.semantics { selected = on }.padding(4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(Modifier.size(74.dp, 92.dp).clip(RoundedCornerShape(12.dp)).background(p.page).border(if (on) 2.5.dp else 1.dp, if (on) sedge.accent else sedge.line, RoundedCornerShape(12.dp))) {
                        // A tiny page: title, two lines, and the player bar.
                        Text("Aa", Modifier.padding(start = 10.dp, top = 8.dp), color = p.ink, style = MaterialTheme.typography.titleLarge)
                        Column(Modifier.padding(start = 10.dp, top = 40.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                            Box(Modifier.size(42.dp, 4.dp).clip(CircleShape).background(p.muted))
                            Box(Modifier.size(28.dp, 4.dp).clip(CircleShape).background(p.line))
                        }
                        Row(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(24.dp).background(p.bar).padding(horizontal = 9.dp), verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(12.dp).clip(CircleShape).background(p.accentBg))
                            Box(Modifier.padding(start = 6.dp).size(30.dp, 3.dp).clip(CircleShape).background(p.accent))
                        }
                    }
                    Text(def.label, Modifier.padding(top = 5.dp), style = MaterialTheme.typography.labelSmall, color = if (on) sedge.accent else sedge.muted)
                }
            }
        }
        if (fixed == null) {
            Row(Modifier.padding(start = Edge, top = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf("system" to "Match phone", "light" to "Light", "dark" to "Dark").forEach { (id, name) -> Choice(name, s.scheme == id) { doing { Fireside.set("scheme" to id) } } }
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = Edge - 6.dp, vertical = 4.dp)) {
            Themes.accents.forEach { a ->
                val on = s.accent == a.color
                val c = if (a.color.isEmpty()) palette(s.theme, s.scheme, "", sedge.dark).accentBg else Color(0xFF000000 or a.color.removePrefix("#").toLong(16))
                Box(
                    Modifier.size(48.dp).clip(CircleShape).clickable(role = Role.RadioButton) { doing { Fireside.set("accent" to a.color) } }.semantics { contentDescription = a.label; selected = on },
                    contentAlignment = Alignment.Center,
                ) {
                    Box(Modifier.size(if (on) 38.dp else 32.dp).clip(CircleShape).border(if (on) 2.5.dp else 0.dp, if (on) c else Color.Transparent, CircleShape).padding(if (on) 5.dp else 0.dp).clip(CircleShape).background(c), contentAlignment = Alignment.Center) {
                        if (a.color.isEmpty()) Glyph(R.drawable.ph_palette, null, size = 17.dp, tint = Color.White)
                    }
                }
            }
        }
    }
}

private fun sedge0(dark: Boolean?) = dark ?: false

@Composable
private fun Row2(title: String, value: String, icon: Int? = null, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth().clickable(onClick = onClick).heightIn(min = 60.dp).padding(horizontal = Edge, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) Glyph(icon, null, Modifier.padding(end = 16.dp), tint = sedge.accent)
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            Text(value, style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
        }
        Glyph(R.drawable.ph_caret_right, null, size = 18.dp, tint = sedge.muted)
    }
}

@Composable
fun Toggle(title: String, about: String?, on: Boolean, onChange: suspend (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().toggleable(on, role = Role.Switch) { doing { onChange(it) } }.heightIn(min = 60.dp).padding(horizontal = Edge, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f).padding(end = 16.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            if (about != null) Text(about, style = MaterialTheme.typography.bodyMedium, color = sedge.muted)
        }
        Switch(on, null)
    }
}

@Composable
fun CarPage(go: Go) {
    Column(Modifier.fillMaxSize()) {
        BackBar("Android Auto", go)
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = Edge).padding(bottom = 32.dp)) {
            Para("Fireside shows your music in Android Auto: what you played lately, albums, artists and playlists. Videos and channels stay on the phone.")
            Head("Show Fireside in your car")
            Para("Android Auto hides apps that didn't come from the Play Store until you allow them. You only do this once.")
            listOf(
                "On your phone, open Settings and search for Android Auto.",
                "Scroll to the bottom and tap Version, then tap the version details about ten times until it offers developer settings. Allow it.",
                "Open the ⋮ menu at the top, then Developer settings.",
                "Turn on Unknown sources.",
                "Connect to your car. If Fireside isn't there, look in Android Auto's settings under Customize launcher.",
            ).forEachIndexed { i, step ->
                Row(Modifier.padding(vertical = 6.dp)) {
                    Text("${i + 1}", Modifier.width(30.dp), style = MaterialTheme.typography.titleLarge, color = sedge.accent)
                    Text(step, Modifier.padding(top = 1.dp), style = MaterialTheme.typography.bodyLarge)
                }
            }
            Head("Ask for something")
            Para("Say “Play”, then an artist, album, playlist or song, then “on Fireside”. Say “Shuffle” to mix it up.")
            Head("On the steering wheel")
            Para("Next and previous change songs. Pressing previous a few seconds into a song starts it over.")
        }
    }
}

@Composable
fun Head(text: String) = Text(text, Modifier.padding(top = 20.dp, bottom = 4.dp), style = MaterialTheme.typography.titleLarge)

@Composable
fun Para(text: String) = Text(text, Modifier.padding(vertical = 5.dp), style = MaterialTheme.typography.bodyLarge)
