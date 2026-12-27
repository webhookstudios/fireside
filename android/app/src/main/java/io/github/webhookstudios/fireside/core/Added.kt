package io.github.webhookstudios.fireside.core

import android.content.Context
import android.media.MediaMetadataRetriever
import android.media.MediaMetadataRetriever.METADATA_KEY_ALBUM
import android.media.MediaMetadataRetriever.METADATA_KEY_ARTIST
import android.media.MediaMetadataRetriever.METADATA_KEY_CD_TRACK_NUMBER
import android.media.MediaMetadataRetriever.METADATA_KEY_DURATION
import android.media.MediaMetadataRetriever.METADATA_KEY_TITLE
import android.media.MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT
import android.media.MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION
import android.media.MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH
import android.media.MediaMetadataRetriever.METADATA_KEY_YEAR
import android.net.Uri
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import kotlinx.serialization.Serializable

/**
 * Folders a person showed Fireside themselves. Android's own library leaves some out, such as
 * hidden folders and most USB drives, so these are read file by file.
 */
object Added {
    private const val STORAGE = "com.android.externalstorage.documents"

    /** Deep enough for a tidy collection, without wandering through a whole drive forever. */
    private const val DEPTH = 8
    private const val MOST = 5000

    private val VIDEO = setOf("mp4", "m4v", "mkv", "webm", "mov", "avi", "ts", "m2ts", "mts", "mpg", "mpeg", "3gp", "3g2", "flv", "ogv", "wmv", "vob")
    private val SOUND = setOf("mp3", "m4a", "m4b", "aac", "flac", "ogg", "oga", "opus", "wav", "wma", "amr", "mka", "aif", "aiff")

    /** What a file says about itself. Reading it takes a moment, so it's kept. */
    @Serializable
    private data class Facts(
        val size: Long, val changed: Long, val title: String = "", val artist: String = "", val album: String = "",
        val duration: Long = 0, val width: Int = 0, val height: Int = 0, val number: Int = 0, val year: Int = 0,
    )

    private var facts: ConcurrentHashMap<String, Facts>? = null

    /** Where the picture of something with no number of Android's comes from. */
    val pictures = ConcurrentHashMap<Long, Uri>()

    /** A number of Fireside's own, always below zero so it's never one of Android's. */
    fun number(of: String): Long {
        var h = -0x340d631b7bdddcdbL
        for (b in of.toByteArray()) h = (h xor b.toLong()) * 0x100000001b3L
        return -(h and 0x3fffffffffffffffL) - 2
    }

    /** The path of something picked, as the rest of Fireside knows files. Null when it isn't on the phone, a card or a drive. */
    fun path(document: String): String? {
        val (volume, rest) = document.substringBefore(':', "") to document.substringAfter(':', "")
        val root = when (volume) {
            "" -> return null
            "primary" -> Environment.getExternalStorageDirectory().path
            "home" -> Environment.getExternalStorageDirectory().path + "/Documents"
            else -> "/storage/$volume"
        }
        return "$root/$rest".trimEnd('/')
    }

    fun path(tree: Uri): String? = if (tree.authority != STORAGE) null else path(DocumentsContract.getTreeDocumentId(tree))

    private class Entry(val id: String, val name: String, val folder: Boolean, val size: Long, val changed: Long)

    private fun entries(context: Context, tree: Uri, id: String): List<Entry>? = runCatching {
        val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED)
        context.contentResolver.query(DocumentsContract.buildChildDocumentsUriUsingTree(tree, id), columns, null, null, null)?.use { c ->
            List(c.count) {
                c.moveToPosition(it)
                Entry(c.getString(0), c.getString(1).orEmpty(), c.getString(2) == Document.MIME_TYPE_DIR, c.getLong(3), c.getLong(4))
            }
        }
    }.getOrNull()

    /** The videos or songs in a folder and the folders beneath it. Null when it can't be reached, like a drive that's unplugged. */
    fun list(context: Context, tree: Uri, video: Boolean): List<Track>? {
        val kinds = if (video) VIDEO else SOUND
        val known = known(context)
        val out = ArrayList<Track>()
        val top = runCatching { DocumentsContract.getTreeDocumentId(tree) }.getOrNull() ?: return null
        val waiting = ArrayDeque(listOf(top to 0))
        while (waiting.isNotEmpty() && out.size < MOST) {
            val (id, deep) = waiting.removeFirst()
            val here = entries(context, tree, id) ?: if (id == top) return null else continue
            for (e in here) {
                if (e.folder) {
                    if (deep < DEPTH) waiting += e.id to deep + 1
                } else if (e.name.substringAfterLast('.', "").lowercase() in kinds) {
                    val path = path(e.id) ?: continue
                    out += track(path, DocumentsContract.buildDocumentUriUsingTree(tree, e.id), video, e.size, e.changed, known[path]?.takeIf { it.size == e.size && it.changed == e.changed })
                }
            }
        }
        return out
    }

    private fun track(path: String, uri: Uri, video: Boolean, size: Long, changed: Long, f: Facts?): Track {
        val name = File(path).nameWithoutExtension
        val folder = File(path).parentFile?.name.orEmpty()
        val album = if (video) "" else f?.album.orEmpty().ifEmpty { folder }
        return Track(
            loc = path, uri = uri, title = if (video) name else f?.title.orEmpty().ifEmpty { name }, video = video,
            artist = if (video) "" else f?.artist.orEmpty().ifEmpty { UNKNOWN }, album = album,
            albumId = if (video) 0 else number("$album/${File(path).parent}"), duration = f?.duration ?: 0, size = size, added = changed / 1000,
            width = f?.width ?: 0, height = f?.height ?: 0, number = f?.number ?: 0, year = f?.year ?: 0,
        ).also { pictures[if (video) it.art else it.albumId] = uri }
    }

    /** Asks the files that haven't been asked yet how long they are, who sings and so on. True when there was anything to learn. */
    fun learn(context: Context, tracks: List<Track>, tick: () -> Unit): Boolean {
        val known = known(context)
        val new = tracks.filter { t -> known[t.loc]?.let { it.size == t.size && it.changed / 1000 == t.added } != true }
        if (new.isEmpty()) return false
        try {
            for (t in new) {
                tick()
                known[t.loc] = ask(context, t)
            }
        } finally {
            runCatching { keep(context).writeText(Fireside.json.encodeToString(known.toMap())) }
        }
        return true
    }

    private fun ask(context: Context, t: Track): Facts {
        val changed = runCatching {
            context.contentResolver.query(t.uri, arrayOf(Document.COLUMN_LAST_MODIFIED), null, null, null)?.use { if (it.moveToFirst()) it.getLong(0) else 0 }
        }.getOrNull() ?: (t.added * 1000)
        val bare = Facts(t.size, changed)
        val r = MediaMetadataRetriever()
        return runCatching {
            r.setDataSource(context, t.uri)
            fun text(key: Int) = r.extractMetadata(key)?.trim().orEmpty()
            fun number(key: Int) = Regex("""\d+""").find(text(key))?.value?.toLongOrNull() ?: 0
            val turned = number(METADATA_KEY_VIDEO_ROTATION) % 180 != 0L
            val (w, h) = number(METADATA_KEY_VIDEO_WIDTH).toInt() to number(METADATA_KEY_VIDEO_HEIGHT).toInt()
            bare.copy(
                title = text(METADATA_KEY_TITLE), artist = text(METADATA_KEY_ARTIST), album = text(METADATA_KEY_ALBUM), duration = number(METADATA_KEY_DURATION),
                width = if (turned) h else w, height = if (turned) w else h, number = number(METADATA_KEY_CD_TRACK_NUMBER).toInt(), year = number(METADATA_KEY_YEAR).toInt(),
            )
        }.getOrDefault(bare).also { runCatching { r.release() } }
    }

    private fun keep(context: Context) = File(context.cacheDir, "${Fireside.folder}-added.json")

    @Synchronized
    private fun known(context: Context) = facts ?: ConcurrentHashMap(
        runCatching { Fireside.json.decodeFromString<Map<String, Facts>>(keep(context).readText()) }.getOrDefault(emptyMap()),
    ).also { facts = it }

    /** The files beside one in an added folder, by name. */
    fun beside(context: Context, uri: Uri): List<Pair<String, Uri>> {
        if (!DocumentsContract.isTreeUri(uri)) return emptyList()
        val id = DocumentsContract.getDocumentId(uri)
        val folder = if ('/' in id) id.substringBeforeLast('/') else id.substringBefore(':') + ":"
        return entries(context, uri, folder).orEmpty().filter { !it.folder }.map { it.name to DocumentsContract.buildDocumentUriUsingTree(uri, it.id) }
    }
}
