package io.github.webhookstudios.fireside.play

import android.media.audiofx.Equalizer
import io.github.webhookstudios.fireside.core.Fireside
import kotlin.math.ln
import kotlin.math.roundToInt

/**
 * The equalizer. Fireside's shapes have ten bands; phones usually have five of their own, so
 * each gets the value the shape has at its pitch.
 */
class Sound {
    private var eq: Equalizer? = null
    private var session = 0

    fun attach(session: Int) {
        if (session == this.session || session <= 0) return
        release()
        this.session = session
        apply()
    }

    fun apply() {
        val set = Fireside.settings.value
        if (!set.eq_on) {
            // Let go of it altogether: some phones color the sound even with every band at zero.
            eq?.let { runCatching { it.enabled = false; it.release() } }
            eq = null
            return
        }
        if (session <= 0) return
        runCatching {
            val e = eq ?: Equalizer(0, session).also { eq = it }
            val (low, high) = e.bandLevelRange.let { it[0] to it[1] }
            for (band in 0 until e.numberOfBands) {
                val hz = e.getCenterFreq(band.toShort()) / 1000f
                e.setBandLevel(band.toShort(), (at(hz, set.eq_bands) * 100).roundToInt().coerceIn(low.toInt(), high.toInt()).toShort())
            }
            e.enabled = true
        }.onFailure { release() }
    }

    fun release() {
        eq?.let { runCatching { it.release() } }
        eq = null
    }

    companion object {
        private val PITCHES = floatArrayOf(31f, 62f, 125f, 250f, 500f, 1000f, 2000f, 4000f, 8000f, 16000f)

        fun at(hz: Float, bands: List<Float>): Float {
            if (bands.size < PITCHES.size) return 0f
            if (hz <= PITCHES.first()) return bands.first()
            for (i in 1 until PITCHES.size) if (hz <= PITCHES[i]) {
                val t = ln(hz / PITCHES[i - 1]) / ln(PITCHES[i] / PITCHES[i - 1])
                return bands[i - 1] + (bands[i] - bands[i - 1]) * t
            }
            return bands.last()
        }
    }
}
