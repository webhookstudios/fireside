package io.github.webhookstudios.fireside.ui

import android.content.Intent
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri

/** Change this whenever the wording below changes. */
private const val UPDATED = "December 26, 2026"
private const val SITE = "https://webhookstudioapps.netlify.app"
private const val SOURCE = "https://github.com/webhookstudios/fireside/tree/main/android"

private val PRIVACY = listOf(
    "The short version" to listOf("Fireside has no accounts, no ads, no analytics and no tracking. webhookstudios receives nothing from the app."),
    "What Fireside sees on your phone" to listOf(
        "With your permission, Fireside reads the list of videos, music and subtitle files that Android keeps, so it can show and play them. You can allow only some videos, or take the permission back in Android's settings.",
        "If you add a folder yourself, Fireside can also read the files in that folder. After you take it out again, Fireside gives that permission back the next time it starts.",
        "It deletes a file only when you ask it to, and Android asks you once more first.",
    ),
    "What stays on your phone" to listOf(
        "• Your settings and theme.",
        "• What you played recently and where you stopped.",
        "• Your playlists and Live TV channels.",
        "• Small pictures made from your videos and albums, and copies of channel logos.",
        "• Copies of pictures you choose as covers on Home.",
        "• Snapshots you take, saved in a Fireside folder in your Pictures, where your other apps can see them.",
        "None of it is sent to us. If you use Android's own backup, it may keep a copy of your settings, history, playlists and channels in your Google account, under Google's terms.",
    ),
    "When Fireside goes online" to listOf(
        "Only for these, and only because of something you added or asked for:",
        "• playing a web address you enter or open, or a Live TV channel,",
        "• downloading a channel list you add by its web address, and again when you update it,",
        "• downloading channel logos from the addresses your lists give. You can turn this off in Settings.",
        "The server you reach, and your network provider, can see your IP address and what you asked for. Some channels and streams use connections that aren't encrypted. Their own terms and privacy policies apply; webhookstudios doesn't control or receive any of it.",
    ),
    "Playing on a TV or speaker" to listOf(
        "Fireside looks for TVs and speakers on your Wi-Fi only while you have the “Play on” list open. That's what it asks to see the Wi-Fi connection for.",
        "While something plays on one, that device fetches the file straight from your phone, over your own network. Only the file that's playing is shared, at a long random address, and sharing stops when you stop playing there. A web address or channel is handed to the device, which then connects to it by itself.",
        "This is meant for networks you trust: what's sent across your Wi-Fi isn't always encrypted. Chromecast devices sign their own certificates, so Fireside can't confirm a device is what it says it is. The device's maker may keep its own record of what plays, under its own terms.",
    ),
    "Playing in the background" to listOf(
        "Fireside tells Android what's playing, including its title and cover, so the lock screen, notification, headphones, watches and Android Auto can show and control it. Lists of your music are only given to the phone's own parts and to cars.",
        "The notification permission is only used for the player's controls.",
    ),
    "Children" to listOf("Fireside collects no information from anyone, children included."),
    "Your choices" to listOf("You can clear your history in Settings, remove channels and playlists inside the app, and remove everything by uninstalling Fireside. Your videos and music stay."),
)

private val TERMS = listOf(
    "Free software" to listOf("Fireside's own code is released under the GNU General Public License, version 2 or later. This app also contains FFmpeg sound decoders under version 3, so the app as a whole comes to you under version 3 (GPL-3.0). You may use, study, share and change it under those terms."),
    "No warranty" to listOf(
        "Fireside is provided “as is”, without warranty of any kind, either express or implied, including merchantability and fitness for a particular purpose.",
        "To the extent the law allows, webhookstudios is not liable for any loss or damage from using it, including lost or damaged files.",
    ),
    "What you play is up to you" to listOf(
        "Fireside is a player. It comes with no videos, music or channels, and webhookstudios doesn't host, supply, review or endorse any.",
        "Only play, add and share things you have the right to. Channel lists come from other people: check that the channels in them may be watched where you live.",
    ),
    "While driving" to listOf("Keep your attention on the road. Set up what you want to hear before you leave, and follow the law where you drive. Never watch videos while driving."),
    "Trademarks and affiliation" to listOf("Android, Android Auto and Chromecast are trademarks of Google LLC. Dolby, Dolby Digital and TrueHD are trademarks of Dolby Laboratories. DTS is a trademark of DTS, Inc. Other names belong to their owners. webhookstudios is an independent project and isn't affiliated with or endorsed by any of them."),
)

private val CREDITS = listOf(
    "Fireside" to listOf("© webhookstudios. Its own code is licensed under GPL-2.0-or-later, and the app as a whole under GPL-3.0."),
    "Fonts and icons" to listOf(
        "• Young Serif, by Bastien Sozeau, under the SIL Open Font License 1.1.",
        "• Public Sans, by the U.S. Web Design System, under the SIL Open Font License 1.1.",
        "• Phosphor Icons, under the MIT License.",
    ),
    "Open-source libraries" to listOf(
        "Fireside is built with these projects, among others. Thank you to everyone who works on them.",
        "• AndroidX, including Jetpack Compose and Media3 (Apache-2.0).",
        "• FFmpeg (GPL-3.0 as built here), in the Jellyfin project's build for Media3 (GPL-3.0): DTS, Dolby and other sound.",
        "• Kotlin and its coroutines and serialization libraries (Apache-2.0).",
        "• Coil (Apache-2.0): pictures.",
        "• jni (MIT or Apache-2.0): joins the app to its shared Rust code.",
        "• ureq (MIT or Apache-2.0), rustls (Apache-2.0, ISC or MIT): web connections.",
        "• mdns-sd (MIT or Apache-2.0): finds TVs and speakers.",
        "• image, serde and serde_json (MIT or Apache-2.0), Lofty (MIT or Apache-2.0).",
    ),
)

@Composable
fun LegalPage(go: Go) {
    var tab by rememberSaveable { mutableIntStateOf(0) }
    val context = LocalContext.current
    // The license itself, which has to come with the app.
    val license = remember { context.assets.open("license.txt").bufferedReader().use { it.readText() }.split(Regex("\\n\\s*\\n")).map { it.trim().replace(Regex("\\s+"), " ") }.filter { it.isNotEmpty() } }
    val open = { link: String -> runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, link.toUri())) }.onFailure { say("No app on this phone opens that link.") }; Unit }
    Column(Modifier.fillMaxSize()) {
        BackBar("Legal & privacy", go)
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("Privacy", "Terms", "Credits", "License").forEachIndexed { i, name -> Choice(name, tab == i) { tab = i } }
        }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = Edge).padding(bottom = 32.dp)) {
            if (tab == 3) {
                license.forEach { Para(it) }
                return@Column
            }
            Text("Last updated $UPDATED", Modifier.padding(top = 8.dp), style = MaterialTheme.typography.bodySmall, color = sedge.muted)
            listOf(PRIVACY, TERMS, CREDITS)[tab].forEach { (title, body) ->
                Head(title)
                body.forEach { Para(it) }
            }
            Row(Modifier.padding(top = 16.dp)) {
                QuietButton("Website") { open(SITE) }
                QuietButton("Source code") { open(SOURCE) }
            }
        }
    }
}
