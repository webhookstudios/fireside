package io.github.webhookstudios.fireside.play

import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.session.MediaConstants
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.History
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Playlist
import io.github.webhookstudios.fireside.core.Shelf
import io.github.webhookstudios.fireside.core.sorting

/**
 * What the car screen lists: music only, since a driver shouldn't be watching anything. Android
 * Auto shows up to four tabs.
 */
object CarLibrary {
    const val ROOT = "root"
    private const val RECENT = "root/recent"
    private const val HOME = "tab/home"
    private const val ALBUMS = "tab/albums"
    private const val ARTISTS = "tab/artists"
    private const val PLAYLISTS = "tab/playlists"
    val TABS = listOf(HOME, ALBUMS, ARTISTS, PLAYLISTS)

    private const val GRID = MediaConstants.EXTRAS_VALUE_CONTENT_STYLE_GRID_ITEM
    private const val LIST = MediaConstants.EXTRAS_VALUE_CONTENT_STYLE_LIST_ITEM

    /** More than this in one list and the car cuts it off, so it's split by letter instead. */
    private const val MOST = 200

    fun root(recent: Boolean): MediaItem = Items.folder(if (recent) RECENT else ROOT, "Fireside", browsable = LIST, playable = LIST)

    private fun tab(id: String): MediaItem = when (id) {
        HOME -> Items.folder(id, "Home", art = Items.drawable("ph_house_fill"), browsable = GRID, playable = LIST)
        ALBUMS -> Items.folder(id, "Albums", art = Items.drawable("ph_vinyl_record"), type = MediaMetadata.MEDIA_TYPE_FOLDER_ALBUMS, browsable = GRID)
        ARTISTS -> Items.folder(id, "Artists", art = Items.drawable("ph_user"), type = MediaMetadata.MEDIA_TYPE_FOLDER_ARTISTS, browsable = LIST)
        else -> Items.folder(id, "Playlists", art = Items.drawable("ph_playlist"), type = MediaMetadata.MEDIA_TYPE_FOLDER_PLAYLISTS, browsable = LIST)
    }

    suspend fun item(id: String): MediaItem? {
        val shelf = Library.ready()
        return when {
            id == ROOT || id == RECENT -> root(id == RECENT)
            id in TABS -> tab(id)
            '|' in id -> Lineup.track(id.substringAfter('|'), shelf)?.let { Items.track(it, id.substringBefore('|')) }
            id.startsWith("album/") -> shelf.album(id.substringAfter('/').toLongOrNull() ?: 0)?.let { Items.album(it) }
            id.startsWith("artist/") -> shelf.artist(Lineup.name(id))?.let { Items.artist(it) }
            else -> null
        }
    }

    suspend fun children(id: String): List<MediaItem>? {
        val shelf = Library.ready()
        val name = Lineup.name(id)
        return when {
            id == ROOT -> TABS.map(::tab)
            id == RECENT -> listOfNotNull(Fireside.settings.value.last.takeIf { it.isNotEmpty() }?.let { last ->
                Lineup.track(last.substringAfter('|'), shelf)?.takeIf { !it.video }?.let { Items.track(it, last.substringBefore('|')) }
            })
            id == HOME -> home(shelf)
            id == ALBUMS -> split(ALBUMS, shelf.albums, { it.title }) { Items.album(it) }
            id == ARTISTS -> split(ARTISTS, shelf.artists, { it.name }) { Items.artist(it) }
            id.startsWith("$ALBUMS/") -> shelf.albums.filter { letter(it.title) == id.substringAfterLast('/') }.map { Items.album(it) }
            id.startsWith("$ARTISTS/") -> shelf.artists.filter { letter(it.name) == id.substringAfterLast('/') }.map { Items.artist(it) }
            id == PLAYLISTS -> playlists(shelf).map { (p, songs) -> Items.folder(Lineup.playlist(p.name), p.name, songCount(songs), Items.drawable("ph_playlist"), MediaMetadata.MEDIA_TYPE_PLAYLIST, playable = LIST) }
            id == Lineup.SONGS || id.startsWith("album/") || id.startsWith("artist/") || id.startsWith("playlist/") -> {
                val all = when {
                    id == Lineup.SONGS -> shelf.songs
                    id.startsWith("album/") -> shelf.album(name.toLongOrNull() ?: 0)?.songs.orEmpty()
                    id.startsWith("artist/") -> shelf.artist(name)?.songs.orEmpty().sortedWith(compareBy({ -it.year }, { it.albumId }, { it.number }))
                    else -> Fireside.get<List<String>>("playlist", "name" to name).mapNotNull { shelf.find(it) }.filter { !it.video }
                }
                if (all.isEmpty()) emptyList()
                else listOf(Items.row(Lineup.id(id, shuffle = true), "Shuffle", "ph_shuffle")) +
                    all.take(MOST).map { Items.track(it, id, group = if (id.startsWith("artist/")) it.album else null) }
            }
            else -> null
        }
    }

    private suspend fun playlists(shelf: Shelf) = Fireside.get<List<Playlist>>("playlists")
        .map { p -> p to p.items.count { shelf.find(it)?.video == false } }.filter { it.second > 0 }

    private suspend fun home(shelf: Shelf): List<MediaItem> {
        if (shelf.songs.isEmpty()) return emptyList()
        val recent = Fireside.get<History>("history").recent.mapNotNull { shelf.find(it.location)?.albumId }.distinct().mapNotNull(shelf::album).take(6)
        val fresh = shelf.albums.sortedByDescending { it.added }.filter { a -> recent.none { it.id == a.id } }.take(8)
        return listOf(Items.row(Lineup.id(Lineup.SONGS, shuffle = true), "Shuffle all songs", "ph_shuffle")) +
            recent.map { Items.album(it, "Recently played") } + fresh.map { Items.album(it, "Recently added") }
    }

    private fun letter(name: String) = name.sorting().firstOrNull()?.takeIf { it.isLetter() }?.uppercase() ?: "#"

    private fun <T> split(tab: String, all: List<T>, name: (T) -> String, item: (T) -> MediaItem): List<MediaItem> =
        if (all.size <= MOST) all.map(item)
        else all.groupBy { letter(name(it)) }.toSortedMap().map { (l, some) -> Items.folder("$tab/$l", l, "${some.size}", browsable = if (tab == ALBUMS) GRID else LIST) }

    suspend fun search(q: String): List<MediaItem> {
        val found = Lineup.search(q, Library.ready())
        return found.artists.take(8).map { Items.artist(it, "Artists") } + found.albums.take(12).map { Items.album(it, "Albums") } +
            found.songs.take(30).map { Items.track(it, Lineup.album(it.albumId), "Songs") }
    }
}
