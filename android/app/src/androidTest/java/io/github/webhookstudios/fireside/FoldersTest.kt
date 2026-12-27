package io.github.webhookstudios.fireside

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.test.platform.app.InstrumentationRegistry
import io.github.webhookstudios.fireside.core.Added
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.FolderCovers
import io.github.webhookstudios.fireside.core.Kind
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Pin
import io.github.webhookstudios.fireside.core.Rules
import io.github.webhookstudios.fireside.core.Shelf
import io.github.webhookstudios.fireside.core.Track
import io.github.webhookstudios.fireside.core.branches
import io.github.webhookstudios.fireside.play.CarLibrary
import io.github.webhookstudios.fireside.play.Items
import io.github.webhookstudios.fireside.play.Lineup
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Which folders show. Needs the files from tools/test-media.sh on the emulator. */
class FoldersTest {
    private val phone = "/storage/emulated/0"
    private fun file(path: String, added: Long = 0) = Track(loc = path, uri = Uri.parse("content://media/external/video/media/1"), title = path.substringAfterLast('/'), video = true, added = added)

    @After
    fun clear() = runBlocking {
        for (l in listOf("hidden_videos" to Fireside.settings.value.hidden_videos, "hidden_music" to Fireside.settings.value.hidden_music)) l.second.forEach { Fireside.folder(l.first, it, false) }
    }

    @Test
    fun theTreeSkipsFoldersThatSayNothing() {
        val tree = branches(
            listOf(
                "$phone/Android/media/com.chat/Chat/Media/Chat Video/a.mp4", "$phone/Android/media/com.chat/Chat/Media/Chat Video/Sent/b.mp4",
                "$phone/Movies/Shows/Season 1/a.mkv", "$phone/Movies/Shows/Season 2/a.mkv", "$phone/Movies/film.mkv", "$phone/loose.mp4", "/storage/12AB-34CD/Trips/a.mp4",
            ).map(::file),
        )
        assertEquals(listOf("Chat Video", "Movies", "Not in a folder", "Trips"), tree.map { it.name })
        assertEquals(listOf(2, 3, 1, 1), tree.map { it.count })
        assertEquals("Android/media/com.chat/Chat/Media", tree[0].place)
        assertEquals("Card or USB drive", tree[3].place)
        assertEquals(listOf("Shows"), tree[1].inside.map { it.name })
        assertEquals(listOf("Season 1", "Season 2"), tree[1].inside[0].inside.map { it.name })

        // Hiding the loose ones hides nothing else, and a folder's name isn't the start of another's.
        val loose = Rules(listOf(tree[2].path, "$phone/Movies/Shows"))
        assertFalse(loose.show(phone))
        assertTrue(loose.show("$phone/Movies"))
        assertTrue(loose.show("$phone/Movies/Shows 2"))
        assertFalse(loose.show("$phone/Movies/Shows/Season 1"))
        assertEquals("$phone/Movies/Shows", loose.above("$phone/Movies/Shows/Season 1"))
        assertEquals(1, loose.beneath("$phone/Movies").size)
        // One added by hand inside a hidden one shows.
        val both = Rules(listOf("$phone/Movies"), listOf("$phone/Movies/Shows"))
        assertTrue(both.show("$phone/Movies/Shows/Season 1"))
        assertFalse(both.show("$phone/Movies/Other"))
    }

    @Test
    fun aFolderOfFoldersPlaysInOrder() {
        val shelf = Shelf(listOf("Show/Season 10/Episode 1.mp4", "Show/Season 2/Episode 10.mp4", "Show/Season 2/Episode 9.mp4").map { file("$phone/$it") } + file("$phone/DCIM/Camera/1.mp4", 1) + file("$phone/DCIM/Camera/2.mp4", 2))
        assertEquals(listOf("Season 2/Episode 9.mp4", "Season 2/Episode 10.mp4", "Season 10/Episode 1.mp4"), shelf.inside("$phone/Show").map { it.loc.removePrefix("$phone/Show/") })
        assertEquals(listOf("2.mp4", "1.mp4"), shelf.inside("$phone/DCIM/Camera").map { it.title })
    }

    /** A folder shows the folders in it and only its own videos, never everything mixed together. */
    @Test
    fun foldersShowTheFoldersInThem() {
        val shelf = Shelf(listOf("Movies/Shows/Season 10/a.mp4", "Movies/Shows/Season 2/a.mp4", "Movies/Shows/Season 2/b.mp4", "Movies/Trips/2026/Lake/a.mp4", "Movies/film.mp4", "loose.mp4").map { file("$phone/$it") })
        assertEquals(listOf("Movies", "Not in a folder"), shelf.folders.map { it.name })
        assertEquals(listOf(5, 1), shelf.folders.map { it.tracks.size })
        assertEquals(listOf("film"), shelf.own("$phone/Movies").map { it.title.substringBefore('.') })
        // A folder that only holds one other folder is skipped.
        assertEquals(listOf("Lake" to 1, "Shows" to 3), shelf.beneath("$phone/Movies").map { it.name to it.tracks.size })
        assertEquals("$phone/Movies/Trips/2026/Lake", shelf.beneath("$phone/Movies")[0].path)
        // Only folders in it: none of their videos show.
        assertEquals(0, shelf.own("$phone/Movies/Shows").size)
        assertEquals(listOf("Season 2", "Season 10"), shelf.beneath("$phone/Movies/Shows").map { it.name })
        // Loose files stay by themselves.
        val loose = shelf.folders[1].path
        assertEquals(listOf(1, 0), listOf(shelf.own(loose).size, shelf.beneath(loose).size))
    }

    @Test
    fun picksAreKnownByTheirPath() {
        assertEquals("$phone/Movies/.quiet", Added.path(Uri.parse("content://com.android.externalstorage.documents/tree/primary%3AMovies%2F.quiet")))
        assertEquals("/storage/12AB-34CD", Added.path(Uri.parse("content://com.android.externalstorage.documents/tree/12AB-34CD%3A")))
        assertNull(Added.path(Uri.parse("content://com.somewhere.cloud/tree/abc")))
        assertTrue(Added.number("a") < -1 && Added.number("a") != Added.number("b"))
    }

    @Test
    fun hiddenFoldersAreLeftOutEverywhere() = runBlocking {
        val shows = "$phone/Movies/Shows"
        val episode = "$shows/Camp Night Episode 1.mp4"
        assertTrue(Library.ready().videos.any { it.loc == episode })
        Fireside.folder("hidden_videos", shows, true)
        wait("hidden") { Library.shelf.value.videos.none { it.folder == shows } }
        val shelf = Library.shelf.value
        assertTrue(shelf.videos.isNotEmpty() && shelf.folders.none { it.path == shows })
        assertTrue(Lineup.search("camp night", shelf).videos.isEmpty())
        // Still there for a playlist, or when another app opens it; it just plays by itself.
        assertNotNull(shelf.find(episode))
        val picked = Lineup.of(Lineup.id(Lineup.folder(shows), episode))
        assertEquals(listOf(episode), picked.tracks.map { it.loc })
        Fireside.folder("hidden_videos", shows, false)
        wait("back") { Library.shelf.value.videos.any { it.loc == episode } }

        Fireside.folder("hidden_music", "$phone/Music", true)
        wait("no music") { Library.shelf.value.songs.none { it.folder == "$phone/Music" } }
        assertTrue(CarLibrary.children("tab/albums").orEmpty().none { it.mediaMetadata.title == "Hearth Songs" })
        assertTrue(Library.shelf.value.videos.isNotEmpty())
        Fireside.folder("hidden_music", "$phone/Music", false)
        wait("music again") { Library.shelf.value.songs.any { it.folder == "$phone/Music" } }
        assertTrue(CarLibrary.children("tab/albums").orEmpty().any { it.mediaMetadata.title == "Hearth Songs" })
    }

    private suspend fun wait(what: String, check: () -> Boolean) {
        repeat(50) {
            if (check()) return
            delay(100)
        }
        throw AssertionError("$what never happened")
    }

    @Test
    fun aMusicFolderPlaysItsFilesInOrder() = runBlocking {
        val shelf = Library.ready()
        val inside = shelf.inside("$phone/Music", music = true)
        assertTrue(inside.size > 3 && inside.none { it.video })
        assertEquals(inside.map { it.loc }, Lineup.of(Lineup.id(Lineup.songsIn("$phone/Music"))).tracks.map { it.loc })
        val third = inside[2]
        assertEquals(2, Lineup.of(Lineup.id(Lineup.songsIn("$phone/Music"), third.loc)).index)
    }

    /** A chosen picture is copied and made smaller, and the one before it doesn't stay behind. */
    @Test
    fun coversForTilesOnHome() = runBlocking {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val pin = Pin(Kind.Music, "$phone/Music")
        val shelf = Library.ready()
        val art = { FolderCovers.art(context, pin.key, Fireside.settings.value, shelf) }
        assertNull(art())
        val big = File(context.cacheDir, "big.jpg")
        big.outputStream().use { Bitmap.createBitmap(3000, 2000, Bitmap.Config.ARGB_8888).compress(Bitmap.CompressFormat.JPEG, 80, it) }
        FolderCovers.picture(context, pin.key, Uri.fromFile(big))
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(art()!!.path, size)
        assertTrue("${size.outWidth} wide", size.outWidth in 300..1500)
        FolderCovers.picture(context, pin.key, Uri.fromFile(big.apply { setLastModified(1) }))
        assertEquals(1, FolderCovers.dir(context).list()!!.size)
        // The same folder's videos have a cover of their own.
        assertNull(FolderCovers.art(context, Pin(Kind.Videos, "$phone/Music").key, Fireside.settings.value, shelf))
        val song = shelf.inside("$phone/Music", music = true).first()
        FolderCovers.item(context, pin.key, song)
        assertEquals(Items.art(song), art())
        assertEquals(0, FolderCovers.dir(context).list()!!.size)
        FolderCovers.none(context, pin.key)
        assertNull(art())
        assertTrue(big.delete())
    }
}
