package io.github.webhookstudios.fireside.play

import android.net.Uri
import io.github.webhookstudios.fireside.core.Channel
import io.github.webhookstudios.fireside.core.Channels
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.FiresideError
import io.github.webhookstudios.fireside.core.History
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Shelf
import io.github.webhookstudios.fireside.core.Track
import io.github.webhookstudios.fireside.core.sorted
import io.github.webhookstudios.fireside.core.text
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.decodeFromJsonElement

/** What to play, in order, and where to begin. */
class Picked(val tracks: List<Track>, val index: Int, val shuffle: Boolean, val from: String)

/**
 * Everything is asked for by one short text: where it was picked from, then the item, such as
 * `album/12|/storage/…/song.mp3`. So a tap on a song brings its whole album, whether the tap
 * was on the phone or in the car. A `~` in front means shuffled; no item means from the start.
 */
object Lineup {
    const val SONGS = "songs"
    const val VIDEOS = "videos"
    const val ONE = "one"
    const val TV = "tv"
    fun album(id: Long) = "album/$id"
    fun artist(name: String) = "artist/${safe(name)}"
    fun playlist(name: String) = "playlist/${safe(name)}"
    fun folder(path: String) = "folder/${safe(path)}"
    fun songsIn(path: String) = "music/${safe(path)}"
    /** The channels of one group, or the favorites; plain [TV] is all of them. */
    fun group(name: String) = "$TV/group/${safe(name)}"
    const val FAVORITES = "$TV/favorites"

    /** A name may have the sign that ends it here, as "Artist | Friend" does. */
    private fun safe(name: String) = name.replace("%", "%25").replace("|", "%7C")
    /** The name in `artist/…`, `playlist/…` and the like. */
    fun name(from: String) = from.substringAfter('/', "").replace("%7C", "|").replace("%25", "%")
    fun id(from: String, loc: String = "", shuffle: Boolean = false) = (if (shuffle) "~" else "") + from + "|" + loc

    suspend fun of(id: String): Picked {
        val shuffle = id.startsWith("~")
        val from = id.removePrefix("~").substringBefore('|')
        val loc = id.substringAfter('|', "")
        val shelf = Library.ready()
        val name = name(from)
        val all: List<Track> = when (from.substringBefore('/')) {
            SONGS -> shelf.songs
            VIDEOS -> shelf.videos.sorted(Fireside.settings.value.video_sort)
            "album" -> shelf.album(name.toLongOrNull() ?: 0)?.songs.orEmpty()
            "artist" -> shelf.artist(name)?.songs.orEmpty().sortedWith(compareBy({ -it.year }, { it.albumId }, { it.number }))
            // A folder is often a series, so its videos go in order whatever the page is sorted by.
            "folder" -> shelf.inside(name)
            "music" -> shelf.inside(name, music = true)
            "playlist" -> Fireside.get<List<String>>("playlist", "name" to name).mapNotNull { track(it, shelf) }
            TV -> channels(from, loc)
            else -> listOfNotNull(track(loc, shelf))
        }
        // One from a hidden folder still plays when it's asked for by itself.
        if (all.isEmpty() && loc.isEmpty()) throw FiresideError("There's nothing to play here yet.")
        val at = all.indexOfFirst { it.loc == loc }
        return when {
            at >= 0 -> Picked(all, at, shuffle, from)
            loc.isNotEmpty() -> Picked(listOf(track(loc, shelf) ?: throw FiresideError("That file isn't on this phone any more.")), 0, false, ONE)
            else -> Picked(all, if (shuffle) all.indices.random() else 0, shuffle, from)
        }
    }

    /** One thing by its path or address, or null when the file is gone. */
    suspend fun track(loc: String, shelf: Shelf = Library.shelf.value): Track? = shelf.find(loc) ?: when {
        loc.startsWith("content://") || loc.startsWith("file://") -> Opened.known(loc)
        "://" in loc -> {
            val channel = Fireside.ask("channel", "url" to loc).takeIf { it !is JsonNull }?.let { Fireside.json.decodeFromJsonElement<Channel>(it) }
            channel?.let(::live) ?: stream(loc, recentTitle(loc) ?: Fireside.ask("title", "loc" to loc).text)
        }
        else -> null
    }

    private suspend fun recentTitle(loc: String) = Fireside.get<History>("history").recent.firstOrNull { it.location == loc }?.title

    fun live(c: Channel) = Track(loc = c.url, uri = Uri.parse(c.url), title = c.name, video = true, artist = c.group.ifEmpty { "Live TV" }, live = true, logo = c.logo)

    /** A web address might be anything; whether it has a picture is known once it plays. */
    fun stream(url: String, title: String) = Track(loc = url, uri = Uri.parse(url), title = title.ifEmpty { url }, video = !AUDIO.containsMatchIn(url.substringBefore('?')), artist = Uri.parse(url).host.orEmpty())
    private val AUDIO = Regex("""\.(mp3|aac|ogg|oga|opus|flac|m4a|wav)$""", RegexOption.IGNORE_CASE)

    /** The channels around one, in the list it was picked from. */
    private suspend fun channels(from: String, url: String): List<Track> {
        val here = Fireside.ask("channel", "url" to url).takeIf { it !is JsonNull }?.let { Fireside.json.decodeFromJsonElement<Channel>(it) } ?: return emptyList()
        var around = when {
            from == FAVORITES -> Fireside.get<Channels>("channels", "favorites" to true)
            from.startsWith("$TV/group/") -> Fireside.get("channels", "group" to name(from).substringAfter('/'))
            else -> Fireside.get("channels")
        }
        // Far down a very long list, or no longer a favorite: its own group will do.
        if (around.channels.none { it.url == url }) around = Fireside.get("channels", "group" to here.group)
        val at = around.channels.indexOfFirst { it.url == url }
        if (at < 0) return listOf(live(here))
        // Enough to flip through, without handing the player a list of thousands.
        return around.channels.subList(maxOf(0, at - 100), minOf(around.channels.size, at + 100)).map(::live)
    }

    /**
     * What someone asked for out loud: an artist, album, playlist or song by name. Every word has
     * to match, and the closest name wins. Nothing said means "play something".
     */
    suspend fun voice(words: String): String {
        val shelf = Library.ready()
        val asked = split(words)
        val last = Fireside.settings.value.last
        if (asked.isEmpty()) return if (words.isBlank() && last.isNotEmpty() && track(last.substringAfter('|'), shelf) != null) last else id(SONGS, shuffle = true)
        val playlists = Fireside.get<List<io.github.webhookstudios.fireside.core.Playlist>>("playlists")
        val shuffle = SHUFFLE.containsMatchIn(words)
        val found = sequence {
            shelf.artists.forEach { yield(fit(asked, it.name) + 0.03f to id(artist(it.name), shuffle = true)) }
            shelf.albums.forEach { yield(maxOf(fit(asked, it.title) + 0.02f, fit(asked, "${it.title} ${it.artist}")) to id(album(it.id), shuffle = shuffle)) }
            playlists.forEach { yield(fit(asked, it.name) + 0.04f to id(playlist(it.name), shuffle = shuffle)) }
            shelf.songs.forEach { yield(maxOf(fit(asked, it.title) + 0.01f, fit(asked, "${it.title} ${it.artist}")) to id(album(it.albumId), it.loc)) }
        }.filter { it.first >= 0.1f }.maxByOrNull { it.first }
        return found?.second ?: throw FiresideError("Fireside couldn't find “${words.trim()}”.")
    }

    private val SHUFFLE = Regex("""\bshuffle\b""", RegexOption.IGNORE_CASE)
    private val FILLER = setOf("the", "a", "an", "by", "play", "some", "my", "music", "song", "songs", "album", "artist", "playlist", "on", "in", "from", "fireside", "shuffle", "to", "listen")

    private fun split(text: String): List<String> {
        val all = text.lowercase().split(Regex("""[^\p{L}\p{N}]+""")).filter { it.isNotEmpty() }
        return all.filter { it !in FILLER }
    }

    /** 0 for no match, 1 for exactly that name. */
    private fun fit(asked: List<String>, name: String): Float {
        val has = split(name).ifEmpty { return 0f }
        if (!asked.all { w -> has.any { it == w || (w.length > 3 && it.startsWith(w)) } }) return 0f
        return asked.size.toFloat() / maxOf(has.size, asked.size)
    }

    fun search(q: String, shelf: Shelf): Found {
        val asked = q.lowercase().split(' ').filter { it.isNotBlank() }
        fun hit(vararg text: String) = asked.isNotEmpty() && asked.all { w -> text.any { w in it.lowercase() } }
        return Found(
            shelf.songs.filter { hit(it.title, it.artist, it.album) }.sortedByDescending { hit(it.title) },
            shelf.albums.filter { hit(it.title, it.artist) }.sortedByDescending { hit(it.title) },
            shelf.artists.filter { hit(it.name) },
            shelf.videos.filter { hit(it.title, it.folder.substringAfterLast('/')) },
        )
    }

    class Found(
        val songs: List<Track>,
        val albums: List<io.github.webhookstudios.fireside.core.Album>,
        val artists: List<io.github.webhookstudios.fireside.core.Artist>,
        val videos: List<Track>,
    )
}

/** Files handed over by other apps ("Open with"). They aren't in the library, so they're known by the address given. */
object Opened {
    private val seen = java.util.Collections.synchronizedMap(object : LinkedHashMap<String, Track>() {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Track>?) = size > 50
    })

    fun known(loc: String) = seen[loc]
    fun remember(t: Track) {
        seen[t.loc] = t
    }
}
