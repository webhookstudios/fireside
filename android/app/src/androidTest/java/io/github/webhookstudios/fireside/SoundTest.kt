package io.github.webhookstudios.fireside

import android.net.Uri
import android.os.Environment
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.exoplayer.ExoPlayer
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.webhookstudios.fireside.play.Renderers
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Every kind of sound tools/test-media.sh makes really comes out, whatever the phone itself knows. */
@RunWith(AndroidJUnit4::class)
class SoundTest {
    private val on = InstrumentationRegistry.getInstrumentation()

    private fun <T> main(block: () -> T): T {
        var out: Result<T>? = null
        on.runOnMainSync { out = runCatching(block) }
        return out!!.getOrThrow()
    }

    @Test
    fun everyKindPlays() {
        @Suppress("DEPRECATION")
        val files = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MOVIES), "Sounds").listFiles().orEmpty().sorted()
        assertEquals("the sounds from tools/test-media.sh", 6, files.size)
        val exo = main { ExoPlayer.Builder(on.targetContext, Renderers(on.targetContext)).build() }
        try {
            for (f in files) {
                main { exo.setMediaItem(MediaItem.fromUri(Uri.fromFile(f))); exo.prepare(); exo.play() }
                val until = System.currentTimeMillis() + 15_000
                while (System.currentTimeMillis() < until && main { exo.currentPosition < 1500 && exo.playerError == null }) Thread.sleep(100)
                main {
                    assertEquals(f.name, null, exo.playerError)
                    assertTrue("${f.name} moves", exo.currentPosition >= 1500)
                    // Its sound can't be read, but the picture still plays.
                    if (f.name.startsWith("Silent")) return@main
                    assertTrue("${f.name} has a sound this phone plays", exo.currentTracks.groups.any { it.type == C.TRACK_TYPE_AUDIO && it.isSelected && it.isSupported })
                    val c = exo.audioDecoderCounters!!.apply { ensureUpdated() }
                    val told = "${f.name}: ${c.queuedInputBufferCount} in, ${c.renderedOutputBufferCount} heard, ${c.skippedOutputBufferCount} skipped at ${exo.currentPosition}, ${exo.audioFormat}"
                    android.util.Log.i("SoundTest", told)
                    assertTrue(told, c.renderedOutputBufferCount > 10)
                }
            }
        } finally {
            main { exo.release() }
        }
    }
}
