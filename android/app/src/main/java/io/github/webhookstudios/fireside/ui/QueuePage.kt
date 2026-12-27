package io.github.webhookstudios.fireside.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.webhookstudios.fireside.R

/** What's playing and what comes next. */
@Composable
fun QueuePage(go: Go) {
    val now by rememberNow()
    val turns by PlayerLink.turns.collectAsStateWithLifecycle()
    val list = remember { mutableStateListOf<Line>().apply { addAll(PlayerLink.lines()) } }
    val hold = rememberHold()
    val state = rememberLazyListState()
    LaunchedEffect(turns) { if (hold.key == null) { list.clear(); list.addAll(PlayerLink.lines()) } }
    Column(Modifier.fillMaxSize()) {
        BackBar("Queue", go) { if (list.size > 1) QuietButton("Clear") { PlayerLink.clearNext() } }
        if (list.isEmpty()) return@Column Quiet(R.drawable.ph_queue, "Nothing is lined up", "Play an album or playlist and its songs wait here. “Play next” and “Add to queue” are in each song's ⋮ menu.")
        LazyColumn(state = state, contentPadding = ListEnd) {
            itemsIndexed(list, key = { _, x -> x.key }) { i, x ->
                Column(if (i == 0) Modifier else hold.row(x.key, this)) {
                    if (i == 0) Text("Now playing", Modifier.padding(horizontal = Edge, vertical = 6.dp), style = MaterialTheme.typography.labelMedium, color = sedge.muted)
                    Row(Modifier.fillMaxWidth().clickable { if (i == 0) PlayerLink.toggle() else PlayerLink.jump(x.index) }.padding(start = Edge, end = 6.dp, top = 5.dp, bottom = 5.dp), verticalAlignment = Alignment.CenterVertically) {
                        Cover(x.art, x.title, Modifier.size(48.dp), round = 9.dp, letter = 20)
                        Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
                            Text(x.title, style = MaterialTheme.typography.titleSmall, color = if (i == 0) sedge.accent else sedge.ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(x.artist, style = MaterialTheme.typography.bodySmall, color = sedge.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        }
                        if (i == 0) Flicker(now.playing, Modifier.padding(end = 14.dp).size(20.dp)) else {
                            GlyphButton(R.drawable.ph_x, "Remove ${x.title}", size = 18.dp, tint = sedge.muted) { PlayerLink.remove(x.index) }
                            // A shuffled queue has no order of its own to change.
                            if (!now.shuffle) hold.Grip(x.key, state, { list.indexOfFirst { it.key == x.key } }, { list.size }, { a, b -> if (b > 0) list.add(b, list.removeAt(a)) }) {
                                val to = list.indexOfFirst { it.key == x.key }
                                PlayerLink.move(x.index, list[0].index + to)
                            }
                        }
                    }
                    if (i == 0 && list.size > 1) Text(if (now.shuffle) "Next, shuffled" else "Next", Modifier.padding(start = Edge, top = 14.dp, bottom = 4.dp), style = MaterialTheme.typography.labelMedium, color = sedge.muted)
                }
            }
        }
    }
}
