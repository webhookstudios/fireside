package io.github.webhookstudios.fireside.ui

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import kotlin.math.PI
import kotlin.math.sin
import kotlin.random.Random

private const val MOST = 46

private class Spark(var x: Float, var y: Float, val rise: Float, val sway: Float, val phase: Float, val radius: Float, val span: Float) {
    var age = 0f
}

/** The same embers as on the desktop. All lengths are in dp and seconds. */
private class Embers {
    val sparks = ArrayList<Spark>()
    var time = 0f

    private fun between(low: Float, high: Float) = low + (high - low) * Random.nextFloat()

    fun advance(step: Float, wide: Float, tall: Float) {
        time += step
        if (sparks.size < MOST && Random.nextFloat() < step * 14) {
            val spread = (Random.nextFloat() + Random.nextFloat() + Random.nextFloat() - 1.5f) * wide * 0.24f
            sparks += Spark(wide / 2 + spread, tall + 6, between(26f, 70f), between(0.6f, 1.8f), between(0f, 2 * PI.toFloat()), between(1.2f, 3.2f), between(4f, 9f))
        }
        for (s in sparks) {
            s.age += step
            s.y -= s.rise * step
            s.x += sin(time * s.sway + s.phase) * 14 * step
        }
        sparks.removeAll { it.age >= it.span || it.y < -10 }
    }
}

/** What shows behind music: a slow warm glow with drifting embers. They drift only while it [burning]. */
@Composable
fun Hearth(burning: Boolean, modifier: Modifier = Modifier, embers: Boolean = true, accent: Color = sedge.accentBg, light: Color = sedge.accent) {
    val fire = remember { Embers() }
    var frame by remember { mutableLongStateOf(0L) }
    LaunchedEffect(burning && embers) {
        var last = 0L
        // Thirty times a second is plenty for something this slow, and easier on the battery.
        while (burning && embers) withFrameNanos { if (it - last > 30_000_000) { last = it; frame = it } }
    }
    val seen = remember { LongArray(1) }
    Canvas(modifier) {
        val now = frame
        if (seen[0] != 0L && now > seen[0]) fire.advance(((now - seen[0]) / 1e9f).coerceAtMost(0.1f), size.width / density, size.height / density)
        seen[0] = now
        val time = fire.time
        val breathe = 0.5f + 0.5f * sin(time * 0.7f)
        val reach = maxOf(size.width, size.height)
        glow(Offset(size.width * 0.5f, size.height * 1.05f), reach * (0.62f + 0.04f * breathe), accent, 0.55f)
        glow(Offset(size.width * (0.42f + 0.05f * sin(time * 0.31f)), size.height * 0.98f), reach * 0.38f, light, 0.22f + 0.08f * breathe)
        if (embers) for (s in fire.sparks) glow(Offset(s.x * density, s.y * density), s.radius * 3 * density, light, 0.9f * sin(PI.toFloat() * (s.age / s.span).coerceAtMost(1f)))
    }
}

private fun DrawScope.glow(center: Offset, radius: Float, color: Color, strength: Float) {
    if (radius <= 0) return
    drawRect(
        Brush.radialGradient(listOf(color.copy(alpha = strength.coerceIn(0f, 1f)), color.copy(alpha = 0f)), center, radius),
        Offset(center.x - radius, center.y - radius), Size(radius * 2, radius * 2),
    )
}
