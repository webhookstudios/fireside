package io.github.webhookstudios.fireside

import android.graphics.BitmapFactory
import android.media.session.PlaybackState
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.play.CoverProvider
import io.github.webhookstudios.fireside.play.Lineup
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** A drive with the test songs from tools/test-media.sh on the phone. */
@RunWith(AndroidJUnit4::class)
class CarTest : CarSeat() {
    private val shelf by lazy { runBlocking { Library.ready() } }
    private val hearth get() = shelf.albums.first { it.title == "Hearth Songs" }

    @Test
    fun tabsListsAndPictures() {
        val tabs = children(browser.root)
        assertEquals(listOf("Home", "Albums", "Artists", "Playlists"), tabs.map { it.description.title })
        tabs.forEach { tab ->
            val icon = tab.description.iconUri!!
            assertTrue("$icon", context.resources.getIdentifier(icon.lastPathSegment, "drawable", icon.authority) != 0)
        }

        val home = children(tabs[0].mediaId!!)
        assertEquals("Shuffle all songs", home[0].description.title)
        assertTrue(home.any { it.description.title == "City Hours" })

        val albums = children(tabs[1].mediaId!!)
        assertTrue(albums.map { it.description.title }.containsAll(listOf("Below the Pier", "City Hours", "Hearth Songs")))
        val songs = children(albums.first { it.description.title == "Hearth Songs" }.mediaId!!)
        assertEquals(listOf("Shuffle", "Kindling", "First Spark", "Slow Burn", "Coals", "Ash and Cedar"), songs.map { it.description.title })

        // The album's own cover, and a drawn one for an album without.
        for (name in listOf("Hearth Songs", "The Long Porch")) {
            val picture = albums.first { it.description.title == name }.description.iconUri!!.let(CoverProvider::always)
            assertNotNull(name, context.contentResolver.openInputStream(picture)!!.use { BitmapFactory.decodeStream(it) })
        }

        // A driver never sees videos.
        val everything = tabs.flatMap { children(it.mediaId!!) }.map { it.description.title.toString() }
        assertFalse(everything.any { "Camp Night" in it || "River Walk" in it })
        assertTrue(children(tabs[2].mediaId!!).any { it.description.title == "The Embers" })
    }

    @Test
    fun playsAnAlbumInOrder() {
        car.transportControls.playFromMediaId(Lineup.id(Lineup.album(hearth.id)), null)
        until("the album from its start") { playing && title == "Kindling" }
        car.transportControls.playFromMediaId(Lineup.id(Lineup.album(hearth.id), hearth.songs[1].loc), null)
        until("the song") { playing && title == "First Spark" }
        until("the whole album is lined up") { car.queue?.size == 5 }
        car.transportControls.skipToNext()
        until("the next song") { playing && title == "Slow Burn" }
        car.transportControls.seekTo(20_000)
        until("seek") { at >= 20_000 }
        car.transportControls.skipToPrevious()
        until("back to its start") { title == "Slow Burn" && at < 5_000 }
        car.transportControls.skipToPrevious()
        until("the song before") { playing && title == "First Spark" }
        car.transportControls.pause()
        until("paused") { state == PlaybackState.STATE_PAUSED }
        car.transportControls.play()
        until("playing again") { playing }
    }

    @Test
    fun oneSongEndsAndTheNextBegins() {
        car.transportControls.playFromMediaId(Lineup.id(Lineup.album(hearth.id), hearth.songs[0].loc), null)
        until("playing") { playing && title == "Kindling" }
        car.transportControls.seekTo(26_000)
        until("the next one", 20) { playing && title == "First Spark" }
    }

    @Test
    fun shufflesEverything() {
        car.transportControls.playFromMediaId(Lineup.id(Lineup.SONGS, shuffle = true), null)
        until("something plays") { playing }
        until("every song is lined up") { car.queue?.size == shelf.songs.size }
    }

    /** Shuffle stays on from before: whatever song is chosen, all the others still follow it. */
    @Test
    fun shuffleNeverRunsOutEarly() {
        car.transportControls.playFromMediaId(Lineup.id(Lineup.album(hearth.id), shuffle = true), null)
        until("something plays") { playing }
        repeat(3) { n ->
            val pick = hearth.songs[n]
            // Quiet first, or the song already playing could be mistaken for the one just chosen.
            car.transportControls.pause()
            until("quiet") { state == PlaybackState.STATE_PAUSED }
            car.transportControls.playFromMediaId(Lineup.id(Lineup.album(hearth.id), pick.loc), null)
            until("the chosen song") { playing && title == pick.title }
            val heard = mutableSetOf(pick.title)
            repeat(4) {
                val before = title
                car.transportControls.skipToNext()
                until("song ${it + 2} of 5") { playing && title != before }
                heard += title!!
            }
            assertEquals(5, heard.size)
        }
    }

    @Test
    fun playlistsAndTheLastSong() {
        runBlocking { Fireside.act("playlist_add", "name" to "Road", "items" to listOf(hearth.songs[3].loc, shelf.videos.first().loc, hearth.songs[0].loc)) }
        val road = children("tab/playlists").first { it.description.title == "Road" }
        // The video in it is left out.
        assertEquals(listOf("Shuffle", "Coals", "Kindling"), children(road.mediaId!!).map { it.description.title })
        car.transportControls.playFromMediaId(children(road.mediaId!!)[1].mediaId, null)
        until("the playlist") { playing && title == "Coals" }
        car.transportControls.pause()
        until("paused") { state == PlaybackState.STATE_PAUSED }
        // "Play some music" with no name picks up the last thing.
        car.transportControls.playFromSearch("", null)
        until("the last thing") { playing && title == "Coals" }
        runBlocking { Fireside.act("playlist_delete", "name" to "Road") }
    }

    /** An artist's name can hold the signs Fireside uses between parts of an address. */
    @Test
    fun namesWithOddSigns() {
        val duo = children("tab/artists").first { it.description.title == "Fern | Moss 100%" }
        val songs = children(duo.mediaId!!)
        assertEquals(listOf("Shuffle", "Two Lanterns"), songs.map { it.description.title })
        car.transportControls.playFromMediaId(songs[1].mediaId, null)
        until("the duet") { playing && title == "Two Lanterns" }
    }

    @Test
    fun answersToVoice() {
        car.transportControls.playFromSearch("below the pier", null)
        until("an album") { playing && title == "Tide Pool" }
        car.transportControls.playFromSearch("night desk", null)
        until("an artist") { playing && title in listOf("Neon Rain", "Last Train") }
        car.transportControls.playFromSearch("slow burn", null)
        until("a song") { playing && title == "Slow Burn" }
    }
}
