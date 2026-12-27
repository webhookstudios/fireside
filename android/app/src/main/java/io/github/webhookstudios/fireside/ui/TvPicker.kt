package io.github.webhookstudios.fireside.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.play.Screen
import io.github.webhookstudios.fireside.play.Screens

/** Where to play: this phone, or a TV or speaker nearby. Looking begins when it opens. */
@Composable
fun TvPicker(now: Now, onClose: () -> Unit) {
    val context = LocalContext.current
    val found by Screens.found.collectAsStateWithLifecycle()
    val looking by Screens.looking.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { doing { Screens.look(context) } }
    Column(Modifier.fillMaxWidth().padding(bottom = 20.dp)) {
        Row(Modifier.fillMaxWidth().padding(start = 24.dp, end = 12.dp).heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Play on", Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
            if (looking) Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator(Modifier.size(20.dp), color = sedge.accent, strokeWidth = 2.dp) }
            else GlyphButton(R.drawable.ph_arrows_clockwise, "Search again", size = 22.dp) { doing { Screens.look(context) } }
        }
        PickRow("This phone", now.tv.isEmpty(), R.drawable.ph_device_mobile) { if (now.tv.isNotEmpty()) PlayerLink.cast(null); onClose() }
        // The one that's playing is always listed, whether or not it answered this time.
        val all = if (now.tv.isNotEmpty() && found.none { it.id == now.tvId }) found + Screen(now.tvId, now.tv, "") else found
        all.forEach { s -> PickRow(s.name, s.id == now.tvId, R.drawable.ph_television_simple, s.about.ifEmpty { null }) { if (s.id != now.tvId) PlayerLink.cast(s); onClose() } }
        val hint = when {
            looking && all.isEmpty() -> "Looking for TVs and speakers on your Wi-Fi…"
            all.isEmpty() && !Screens.onWifi(context) -> "Connect this phone to the same Wi-Fi as your TV."
            all.isEmpty() -> "Nothing found. Make sure the TV is on and on the same Wi-Fi as this phone."
            now.video && !now.live -> "Subtitles and speed changes stay on the phone."
            else -> null
        }
        if (hint != null) Text(hint, Modifier.padding(horizontal = 24.dp, vertical = 10.dp), style = MaterialTheme.typography.bodySmall, color = sedge.muted)
    }
}
