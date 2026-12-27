package io.github.webhookstudios.fireside.core

import android.Manifest
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.database.ContentObserver
import android.database.Cursor
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import android.provider.MediaStore
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/**
 * Something to play. [loc] is how it's remembered in history and playlists: a file's path, as
 * on the desktop, or a stream's address.
 */
data class Track(
    val loc: String,
    val uri: Uri,
    val title: String,
    val video: Boolean,
    val artist: String = "",
    val album: String = "",
    val albumId: Long = 0,
    /** Milliseconds. */
    val duration: Long = 0,
    val size: Long = 0,
    /** Seconds since 1970. */
    val added: Long = 0,
    val width: Int = 0,
    val height: Int = 0,
    val number: Int = 0,
    val year: Int = 0,
    val live: Boolean = false,
    val logo: String = "",
) {
    /** The number Android knows a file by; 0 for a stream. */
    val id get() = if (uri.authority == MediaStore.AUTHORITY) uri.lastPathSegment?.toLongOrNull() ?: 0 else 0
    /** What its picture is kept under: Android's number, or one of Fireside's own for files Android doesn't list. */
    val art get() = if (id != 0L || uri.scheme != "content") id else Added.number(loc)
    val folder get() = loc.substringBeforeLast('/', "")
    val stream get() = "://" in loc
    val shape get() = if (width > 0 && height > 0) width.toFloat() / height else 0f
}

class Album(val id: Long, val songs: List<Track>) {
    val title = songs.first().album
    val artist = songs.groupingBy { it.artist }.eachCount().let { if (it.size > 2) "Various artists" else songs.first().artist }
    val year = songs.maxOf { it.year }
    val added = songs.maxOf { it.added }
}

class Artist(val name: String, val songs: List<Track>) {
    val albums = songs.distinctBy { it.albumId }.size
}

class Folder(val path: String, val tracks: List<Track>) {
    val name = folderName(path).ifEmpty { "Videos" }
}

/**
 * Everything on the phone, as one reading of Android's media library and the added folders found
 * it. What's in hidden folders can still be found by its path, so playlists and "Open with" keep
 * working, but it isn't listed anywhere.
 */
class Shelf(
    val allVideos: List<Track> = emptyList(),
    val allSongs: List<Track> = emptyList(),
    val read: Boolean = false,
    private val videoRules: Rules = Rules(),
    private val musicRules: Rules = Rules(),
    /** How much each added folder holds, by its address; -1 when it can't be reached now. */
    val added: Map<String, Int> = emptyMap(),
) {
    fun rules(video: Boolean) = if (video) videoRules else musicRules
    fun shows(t: Track) = rules(t.video).show(t.folder)
    val videos = allVideos.shown(videoRules)
    val songs = allSongs.shown(musicRules)
    private val byLoc by lazy { (allVideos + allSongs).associateBy { it.loc } }
    val albums by lazy {
        songs.groupBy { it.albumId }.map { (id, s) -> Album(id, s.sortedBy { it.number }) }.sortedBy { it.title.sorting() }
    }
    val artists by lazy { songs.groupBy { it.artist }.map { (name, s) -> Artist(name, s) }.sortedBy { it.name.sorting() } }
    /** The folders to start from. The rest are inside these. */
    val folders by lazy { branches(videos).map { b -> Folder(b.path, videos.under(b.path)) }.sortedWith(compareBy(naturally) { it.name }) }

    fun find(loc: String): Track? = byLoc[loc]

    /**
     * What plays from a folder: its own videos, or those further in when it only holds folders. In order of
     * name, as episodes should be and as they'll play; what the phone filmed itself, newest first.
     */
    fun inside(path: String, music: Boolean = false): List<Track> {
        val from = if (music) songs else videos
        return ordered(path, from.within(path).ifEmpty { from.under(path) }, music)
    }

    /** What's right in a folder, in the same order. What's further in shows as folders ([beneath]). */
    fun own(path: String, music: Boolean = false) = ordered(path, (if (music) songs else videos).within(path), music)

    private fun ordered(path: String, all: List<Track>, music: Boolean): List<Track> {
        return if (!music && "/DCIM/" in "$path/") all.sorted("newest") else all.sortedWith(compareBy(naturally) { it.loc.substringBeforeLast('.') })
    }

    /** The next folders down that have videos, or songs, somewhere in them. */
    fun beneath(path: String, music: Boolean = false): List<Folder> =
        (if (music) songs else videos).filter { it.folder.startsWith("$path/") }
            .groupBy { path + "/" + it.folder.removePrefix("$path/").substringBefore('/') }
            .map { (p, v) -> v.telling(p) }.sortedWith(compareBy(naturally) { it.name })

    /** The folder these are in, past the ones that only hold one other folder. */
    private fun List<Track>.telling(path: String): Folder {
        var at = path
        while (none { it.folder == at }) at = at + "/" + (map { it.folder.removePrefix("$at/").substringBefore('/') }.distinct().singleOrNull() ?: break)
        return Folder(at, this)
    }

    fun with(s: Settings) = Shelf(allVideos, allSongs, read, rulesOf(s, true), rulesOf(s, false), added)

    fun album(id: Long) = albums.firstOrNull { it.id == id }
    fun artist(name: String) = artists.firstOrNull { it.name == name }
}

private fun List<Track>.shown(r: Rules): List<Track> {
    if (r.hidden.isEmpty()) return this
    val folders = HashMap<String, Boolean>()
    return filter { folders.getOrPut(it.folder) { r.show(it.folder) } }
}

private fun rulesOf(s: Settings, video: Boolean) = Rules(s.hidden(video), s.added(video).mapNotNull { Added.path(Uri.parse(it)) })

/** "The Embers" sorts under E. */
fun String.sorting() = lowercase().removePrefix("the ").trimStart { !it.isLetterOrDigit() }

fun List<Track>.sorted(by: String) = when (by) {
    "name" -> sortedWith(compareBy(naturally) { it.title })
    "longest" -> sortedByDescending { it.duration }
    else -> sortedByDescending { it.added }
}

/** "Episode 2" before "Episode 10". */
val naturally = Comparator<String> { a, b ->
    val (x, y) = PARTS.findAll(a.lowercase()).toList() to PARTS.findAll(b.lowercase()).toList()
    for (i in 0 until minOf(x.size, y.size)) {
        val (p, q) = x[i].value to y[i].value
        val (m, n) = p.toLongOrNull() to q.toLongOrNull()
        val c = if (m != null && n != null) m.compareTo(n) else p.compareTo(q)
        if (c != 0) return@Comparator c
    }
    x.size - y.size
}
private val PARTS = Regex("""\d{1,18}|\D+""")

const val UNKNOWN = "Unknown artist"

object Library {
    private val _shelf = MutableStateFlow(Shelf())
    val shelf: StateFlow<Shelf> = _shelf
    private lateinit var app: Context
    private var reading: Job? = null

    fun begin(context: Context) {
        app = context.applicationContext
        val watch = object : ContentObserver(Handler(Looper.getMainLooper())) {
            override fun onChange(self: Boolean) {
                read(after = 900)
            }
        }
        runCatching { app.contentResolver.registerContentObserver(videos, true, watch) }
        runCatching { app.contentResolver.registerContentObserver(songs, true, watch) }
        read()
        Fireside.scope.launch(Dispatchers.IO) {
            Fireside.awaitReady()
            letGo()
            // Hiding a folder shows at once; there's nothing to read again.
            Fireside.settings.map { listOf(it.hidden_videos, it.hidden_music, it.added_videos, it.added_music) }.distinctUntilChanged().drop(1).collect {
                _shelf.update { s -> s.with(Fireside.settings.value) }
            }
        }
    }

    /** Hands back Android's permission for folders that aren't in Fireside any more. */
    private fun letGo() {
        // Tests have settings of their own but share the app's permissions.
        if (Fireside.folder != "fireside") return
        val ours = Fireside.settings.value.run { added_videos + added_music }
        app.contentResolver.persistedUriPermissions.filter { DocumentsContract.isTreeUri(it.uri) && it.uri.toString() !in ours }
            .forEach { runCatching { app.contentResolver.releasePersistableUriPermission(it.uri, Intent.FLAG_GRANT_READ_URI_PERMISSION) } }
    }

    /**
     * Takes in a folder a person picked, or brings it back if it was hidden. Answers its path and
     * whether anything changed.
     */
    suspend fun add(tree: Uri, video: Boolean): Pair<String, Boolean> = withContext(Dispatchers.IO) {
        val path = Added.path(tree) ?: throw FiresideError("Fireside can only add folders on this phone, a card or a USB drive.")
        val name = path.substringAfterLast('/')
        runCatching { app.contentResolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
        val found = Added.list(app, tree, video) ?: throw FiresideError("“$name” couldn't be opened.")
        if (found.isEmpty()) throw FiresideError("There ${if (video) "are no videos" else "is no music"} in “$name”.")
        val before = ready()
        val rules = before.rules(video)
        val list = if (video) "hidden_videos" else "hidden_music"
        val hidden = (rules.beneath(path) + path).filter { it in rules.hidden }
        hidden.forEach { Fireside.folder(list, it, false) }
        val listed = (if (video) before.allVideos else before.allSongs).mapTo(HashSet()) { it.loc }
        // Only worth reading by hand when Android misses some of it, or a folder further up is hidden.
        val needed = found.any { it.loc !in listed } || !Fireside.settings.value.let { Rules(it.hidden(video)) }.show(path)
        if (needed) {
            Fireside.folder(if (video) "added_videos" else "added_music", tree.toString(), true)
            read().join()
        }
        path to (needed || hidden.isNotEmpty())
    }

    private val videos: Uri get() = if (Build.VERSION.SDK_INT >= 29) MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL) else MediaStore.Video.Media.EXTERNAL_CONTENT_URI
    private val songs: Uri get() = if (Build.VERSION.SDK_INT >= 29) MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL) else MediaStore.Audio.Media.EXTERNAL_CONTENT_URI

    val permissions
        get() = when {
            Build.VERSION.SDK_INT >= 34 -> arrayOf(Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_AUDIO, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED)
            Build.VERSION.SDK_INT >= 33 -> arrayOf(Manifest.permission.READ_MEDIA_VIDEO, Manifest.permission.READ_MEDIA_AUDIO)
            else -> arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
        }

    private fun may(permission: String) = app.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
    fun mayVideo() = if (Build.VERSION.SDK_INT >= 33) may(Manifest.permission.READ_MEDIA_VIDEO) || some() else may(Manifest.permission.READ_EXTERNAL_STORAGE)
    fun mayMusic() = may(if (Build.VERSION.SDK_INT >= 33) Manifest.permission.READ_MEDIA_AUDIO else Manifest.permission.READ_EXTERNAL_STORAGE)

    /** The person let Fireside see only the videos they picked. */
    fun some() = Build.VERSION.SDK_INT >= 34 && !may(Manifest.permission.READ_MEDIA_VIDEO) && may(Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED)

    /** Reads it all again. The job is done once everything is listed; what added files are called and how long they are may follow. */
    fun read(after: Long = 0): Job {
        reading?.cancel()
        val listed = Job()
        reading = Fireside.scope.launch(Dispatchers.IO) {
            delay(after)
            val v = if (mayVideo()) runCatching { readVideos() }.getOrDefault(emptyList()) else emptyList()
            val s = if (mayMusic()) runCatching { readSongs() }.getOrDefault(emptyList()) else emptyList()
            withTimeoutOrNull(5000) { Fireside.awaitReady() }
            val more = show(v, s)
            listed.complete()
            if (Added.learn(app, more) { ensureActive() }) show(v, s)
        }.also { it.invokeOnCompletion { listed.complete() } }
        return listed
    }

    /** Puts out what Android lists and what only the added folders have. Answers the latter. */
    private fun show(videos: List<Track>, songs: List<Track>): List<Track> {
        val set = Fireside.settings.value
        val sizes = HashMap<String, Int>()
        val (moreVideos, moreSongs) = listOf(true, false).map { video ->
            val seen = (if (video) videos else songs).mapTo(HashSet()) { it.loc }
            set.added(video).flatMap { tree ->
                val found = Added.list(app, Uri.parse(tree), video)
                sizes[tree] = found?.size ?: -1
                found.orEmpty().filter { seen.add(it.loc) }
            }
        }
        val all = Shelf(videos + moreVideos, if (moreSongs.isEmpty()) songs else (songs + moreSongs).sortedBy { it.title.sorting() }, read = true, added = sizes)
        _shelf.value = all.with(set)
        // A folder hidden in the meantime stays hidden.
        if (Fireside.settings.value != set) _shelf.update { it.with(Fireside.settings.value) }
        return moreVideos + moreSongs
    }

    /** The shelf once it's been read, for a car or voice that starts Fireside from nothing. */
    suspend fun ready(): Shelf = withTimeoutOrNull(8000) { shelf.first { it.read } } ?: shelf.value

    private fun Cursor.text(column: String): String = getColumnIndex(column).let { if (it < 0 || isNull(it)) "" else getString(it) }
    private fun Cursor.number(column: String): Long = getColumnIndex(column).let { if (it < 0 || isNull(it)) 0 else getLong(it) }

    private fun rows(from: Uri, columns: List<String>, where: String?, row: (Cursor) -> Track?): List<Track> {
        val out = ArrayList<Track>()
        app.contentResolver.query(from, columns.toTypedArray(), where, null, null)?.use { c -> while (c.moveToNext()) row(c)?.let(out::add) }
        return out
    }

    private val common = listOf(
        MediaStore.MediaColumns._ID, MediaStore.MediaColumns.DATA, MediaStore.MediaColumns.DISPLAY_NAME, MediaStore.MediaColumns.TITLE,
        MediaStore.MediaColumns.SIZE, MediaStore.MediaColumns.DATE_ADDED,
    )

    private fun readVideos() = rows(videos, common + listOfNotNull("duration", MediaStore.MediaColumns.WIDTH, MediaStore.MediaColumns.HEIGHT, if (Build.VERSION.SDK_INT >= 30) "orientation" else null), null) { c ->
        // Phones film sideways and note that it should be turned.
        val turned = c.number("orientation") % 180 != 0L
        val path = c.text(MediaStore.MediaColumns.DATA)
        val id = c.number(MediaStore.MediaColumns._ID)
        if (path.isEmpty()) null else Track(
            loc = path, uri = ContentUris.withAppendedId(videos, id), video = true,
            title = c.text(MediaStore.MediaColumns.DISPLAY_NAME).ifEmpty { File(path).name }.substringBeforeLast('.'),
            duration = c.number("duration"), size = c.number(MediaStore.MediaColumns.SIZE), added = c.number(MediaStore.MediaColumns.DATE_ADDED),
            width = c.number(if (turned) MediaStore.MediaColumns.HEIGHT else MediaStore.MediaColumns.WIDTH).toInt(),
            height = c.number(if (turned) MediaStore.MediaColumns.WIDTH else MediaStore.MediaColumns.HEIGHT).toInt(),
        )
    }

    private fun readSongs(): List<Track> {
        // Music, audiobooks and podcasts, but not ringtones or voice messages.
        val where = "is_music != 0 OR is_podcast != 0" + if (Build.VERSION.SDK_INT >= 29) " OR is_audiobook != 0" else ""
        return rows(songs, common + listOf("duration", "artist", "album", "album_id", "track", "year"), where) { c ->
            val path = c.text(MediaStore.MediaColumns.DATA)
            val id = c.number(MediaStore.MediaColumns._ID)
            if (path.isEmpty()) null else Track(
                loc = path, uri = ContentUris.withAppendedId(songs, id), video = false,
                title = c.text(MediaStore.MediaColumns.TITLE).ifEmpty { File(path).nameWithoutExtension },
                artist = c.text("artist").takeUnless { it.isEmpty() || it == MediaStore.UNKNOWN_STRING } ?: UNKNOWN,
                album = c.text("album").takeUnless { it.isEmpty() || it == MediaStore.UNKNOWN_STRING } ?: "Other songs",
                albumId = c.number("album_id"), duration = c.number("duration"), size = c.number(MediaStore.MediaColumns.SIZE),
                added = c.number(MediaStore.MediaColumns.DATE_ADDED), number = c.number("track").toInt(), year = c.number("year").toInt(),
            )
        }.sortedBy { it.title.sorting() }
    }
}
