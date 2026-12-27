package io.github.webhookstudios.fireside

import android.net.Uri
import android.os.Environment
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.webhookstudios.fireside.play.Renderers
import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** The right line shows after jumps and with the timing changed, on a paused video from tools/test-media.sh. */
@RunWith(AndroidJUnit4::class)
class SubtitleTest {
    private val on = InstrumentationRegistry.getInstrumentation()
    private val renderers = Renderers(on.targetContext)
    private val exo by lazy { ExoPlayer.Builder(on.targetContext, renderers).build() }
    @Suppress("DEPRECATION")
    private val movies = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MOVIES)

    private fun <T> main(block: () -> T): T {
        var out: Result<T>? = null
        on.runOnMainSync { out = runCatching(block) }
        return out!!.getOrThrow()
    }

    private fun shows(line: String, what: String) {
        val now = { main { exo.currentCues.cues.joinToString("|") { it.text.toString() } } }
        val until = System.currentTimeMillis() + 5000
        while (System.currentTimeMillis() < until && (now() != line || main { exo.playbackState != Player.STATE_READY })) Thread.sleep(50)
        // Long enough that a wrong one would have come up after it.
        Thread.sleep(300)
        assertEquals(what, line, now())
    }

    private fun open(item: MediaItem) = main {
        exo.trackSelectionParameters = exo.trackSelectionParameters.buildUpon().setPreferredTextLanguage("en").build()
        exo.setMediaItem(item)
        exo.prepare()
    }

    private fun jump(seconds: Double) = main { exo.seekTo((seconds * 1000).toLong()) }
    private fun shift(seconds: Int) = main { renderers.shiftSubtitles(exo, seconds * 1000L) }

    @After
    fun close() = main { exo.release() }

    @Test
    fun aFileBesideTheVideo() {
        val shows = File(movies, "Shows")
        val words = MediaItem.SubtitleConfiguration.Builder(Uri.fromFile(File(shows, "Camp Night Episode 2.en.srt")))
            .setMimeType(MimeTypes.APPLICATION_SUBRIP).setLanguage("en").setSelectionFlags(C.SELECTION_FLAG_DEFAULT).build()
        open(MediaItem.Builder().setUri(Uri.fromFile(File(shows, "Camp Night Episode 2.mp4"))).setSubtitleConfigurations(listOf(words)).build())
        shows("", "at the start")
        jump(2.7); shows("From two to five.", "after a jump into it")
        shift(3); shows("", "three seconds later, it hasn't begun")
        shift(0); shows("From two to five.", "as written again")
        shift(-8); shows("From ten to thirteen.", "eight seconds earlier")
        jump(12.0); shows("", "a jump keeps the timing")
        shift(8); shows("From two to five.", "eight seconds later")
        shift(0); shows("From ten to thirteen.", "and as written")
        jump(36.0); shows("Longer than the video.", "a jump into the last line")
        jump(20.0); shows("", "back between two lines")
        jump(36.0); shows("Longer than the video.", "and into it once more")
        // The last line doesn't keep the video from ending.
        main { exo.seekTo(39_000); exo.play() }
        val until = System.currentTimeMillis() + 8000
        while (System.currentTimeMillis() < until && main { exo.playbackState != Player.STATE_ENDED }) Thread.sleep(50)
        assertEquals("ended", Player.STATE_ENDED, main { exo.playbackState })
    }

    @Test
    fun insideTheVideo() {
        open(MediaItem.fromUri(Uri.fromFile(File(movies, "Nature/Two Languages.mkv"))))
        shows("", "at the start")
        jump(10.0); shows("Welcome to camp.", "after a jump into it")
        jump(20.0); shows("Welcome to camp.", "a jump within it")
        jump(40.0); shows("Put another log on the fire,\nwould you?", "and into the next")
        jump(45.0); shows("Put another log on the fire,\nwould you?", "a jump within that")
        shift(20); shows("Welcome to camp.", "twenty seconds later")
        shift(0); shows("Put another log on the fire,\nwould you?", "as written")
    }
}
