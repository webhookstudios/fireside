package io.github.webhookstudios.fireside.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Presets
import kotlin.math.roundToInt

private const val MOST = 12f

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun EqualizerPage(go: Go) {
    val s = rememberSettings()
    val all = rememberLoaded("presets", watch = false) { Fireside.get<Presets>("presets") }.value
    val bands = remember { mutableStateListOf<Float>().apply { addAll(s.eq_bands) } }
    var held by remember { mutableStateOf(false) }
    LaunchedEffect(s.eq_bands) { if (!held) s.eq_bands.forEachIndexed { i, x -> bands[i] = x } }
    val save = { doing { Fireside.set("eq_bands" to bands.toList(), "eq_preset" to "custom", "eq_on" to true) } }
    Column(Modifier.fillMaxSize()) {
        BackBar("Equalizer", go)
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 32.dp)) {
            Toggle("Shape the sound", "For music and videos alike", s.eq_on) { Fireside.set("eq_on" to it) }
            Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp).alpha(if (s.eq_on) 1f else 0.5f)) {
                val pitches = all?.frequencies ?: return@Row
                val (full, empty, mark) = Triple(sedge.accent, sedge.soft, sedge.line)
                pitches.forEachIndexed { i, hz ->
                    val name = if (hz >= 1000) "${hz / 1000}k" else "$hz"
                    Column(Modifier.weight(1f)) {
                        Text("%+d".format(bands[i].roundToInt()).replace("+0", "0"), Modifier.fillMaxWidth(), style = MaterialTheme.typography.labelSmall.steady, color = sedge.muted, textAlign = TextAlign.Center, maxLines = 1)
                        Canvas(
                            Modifier.fillMaxWidth().height(210.dp)
                                .semantics {
                                    contentDescription = "$hz hertz"
                                    stateDescription = "${bands[i].roundToInt()} decibels"
                                    progressBarRangeInfo = ProgressBarRangeInfo(bands[i], -MOST..MOST, 23)
                                    setProgress { bands[i] = it.coerceIn(-MOST, MOST); save(); true }
                                }
                                .pointerInput(i) {
                                    val room = 14.dp.toPx()
                                    awaitEachGesture {
                                        val down = awaitFirstDown()
                                        held = true
                                        fun to(y: Float) {
                                            val x = (1 - ((y - room) / (size.height - 2 * room)).coerceIn(0f, 1f)) * 2 * MOST - MOST
                                            // It rests at zero, so flat is easy to find again.
                                            bands[i] = if (kotlin.math.abs(x) < 0.7f) 0f else (x * 2).roundToInt() / 2f
                                        }
                                        to(down.position.y)
                                        down.consume()
                                        while (true) {
                                            val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                                            if (!change.pressed) break
                                            to(change.position.y)
                                            change.consume()
                                        }
                                        held = false
                                        save()
                                    }
                                },
                        ) {
                            val room = 14.dp.toPx()
                            val wide = 4.dp.toPx()
                            val x = size.width / 2
                            val middle = size.height / 2
                            val y = room + (1 - (bands[i] + MOST) / (2 * MOST)) * (size.height - 2 * room)
                            drawRoundRect(empty, Offset(x - wide / 2, room), Size(wide, size.height - 2 * room), CornerRadius(wide))
                            drawLine(mark, Offset(x - 7.dp.toPx(), middle), Offset(x + 7.dp.toPx(), middle), 1.5.dp.toPx())
                            drawLine(full, Offset(x, middle), Offset(x, y), wide, StrokeCap.Round)
                            drawCircle(full, 7.dp.toPx(), Offset(x, y))
                        }
                        Text(name, Modifier.fillMaxWidth(), style = MaterialTheme.typography.labelSmall, color = sedge.muted, textAlign = TextAlign.Center, maxLines = 1)
                    }
                }
            }
            FlowRow(Modifier.padding(horizontal = Edge, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                all?.presets?.forEach { p -> Choice(p.name, s.eq_preset == p.id) { doing { Fireside.preset(p.id) } } }
            }
            Text("Your phone may round these to the bands it has.", Modifier.padding(horizontal = Edge, vertical = 8.dp), style = MaterialTheme.typography.bodySmall, color = sedge.muted)
        }
    }
}
