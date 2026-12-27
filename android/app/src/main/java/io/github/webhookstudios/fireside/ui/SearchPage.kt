package io.github.webhookstudios.fireside.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Channels
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Track
import io.github.webhookstudios.fireside.play.Lineup

/** One search over everything: videos, music and channels. */
@Composable
fun SearchPage(go: Go) {
    val shelf = rememberShelf()
    val now by rememberNow()
    val context = LocalContext.current
    val tv = rememberSettings().live_tv
    var q by rememberSaveable { mutableStateOf("") }
    var about by remember { mutableStateOf<Track?>(null) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (q.isEmpty()) focus.requestFocus() }
    val found = remember(q, shelf) { Lineup.search(q, shelf) }
    val channels = if (tv && q.isNotBlank()) rememberLoaded("search:$q") { Fireside.get<Channels>("channels", "q" to q) }.value?.channels.orEmpty().take(30) else emptyList()
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.padding(start = 6.dp, end = Edge, top = 8.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            GlyphButton(R.drawable.ph_arrow_left, "Back") { go.back() }
            SearchField(q, "Videos, music and channels", Modifier.weight(1f).focusRequester(focus), { q = it }) {}
        }
        if (q.isNotBlank() && found.songs.isEmpty() && found.albums.isEmpty() && found.artists.isEmpty() && found.videos.isEmpty() && channels.isEmpty()) return@Column Quiet(R.drawable.ph_magnifying_glass, "Nothing called that", "Try fewer letters, or part of the name.")
        LazyColumn(contentPadding = ListEnd) {
            if (found.videos.isNotEmpty()) {
                item { Section("Videos") }
                item {
                    LazyRow(contentPadding = PaddingValues(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        items(found.videos.take(40), key = { it.loc }) { t -> VideoCard(t, Modifier.width(176.dp), onLong = { about = t }) { PlayerLink.play(context, Lineup.folder(t.folder), t) } }
                    }
                }
            }
            if (found.artists.isNotEmpty()) {
                item { Section("Artists") }
                item {
                    LazyRow(contentPadding = PaddingValues(horizontal = Edge), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(found.artists.take(30), key = { it.name }) { a -> Pill(a.name, icon = R.drawable.ph_user) { go.artist(a.name) } }
                    }
                }
            }
            if (found.albums.isNotEmpty()) {
                item { Section("Albums") }
                item { AlbumRow(found.albums.take(40), go) }
            }
            if (channels.isNotEmpty()) {
                item { Section("Channels") }
                items(channels, key = { "tv:" + it.url }) { c -> ChannelRow(c, now) { PlayerLink.play(context, Lineup.TV, c.url, video = true) } }
            }
            if (found.songs.isNotEmpty()) {
                item { Section("Songs") }
                items(found.songs.take(200), key = { it.loc }) { t -> SongRow(t, Lineup.album(t.albumId), now) { about = t } }
            }
        }
    }
    about?.let { t -> TrackMenu(t, go) { about = null } }
}
