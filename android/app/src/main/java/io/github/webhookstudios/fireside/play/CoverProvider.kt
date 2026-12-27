package io.github.webhookstudios.fireside.play

import android.content.ContentProvider
import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Binder
import android.os.Build
import android.os.ParcelFileDescriptor
import android.os.Process
import android.provider.MediaStore
import android.util.Size
import androidx.core.content.res.ResourcesCompat
import androidx.core.graphics.ColorUtils
import androidx.core.graphics.createBitmap
import io.github.webhookstudios.fireside.BuildConfig
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Added
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.text
import java.io.File
import java.io.FileNotFoundException
import java.security.MessageDigest
import java.util.concurrent.Semaphore
import kotlinx.coroutines.runBlocking

/**
 * Album covers, video pictures and channel logos, as content:// addresses, kept once made. The
 * app's own screens and the car use the same ones. Someone's videos are their own business, so
 * only Fireside, the phone's own parts and cars get an answer.
 */
class CoverProvider : ContentProvider() {
    override fun onCreate() = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") throw FileNotFoundException("Read only.")
        val context = context ?: throw FileNotFoundException()
        val caller = Binder.getCallingUid()
        val own = caller == Process.myUid()
        if (!own && caller != Process.SYSTEM_UID && callingPackage !in PlaybackService.BROWSERS) throw SecurityException("Fireside's covers are private.")
        val dir = File(context.cacheDir, "covers").apply { mkdirs() }
        val kind = uri.pathSegments.getOrNull(0).orEmpty()
        val id = uri.pathSegments.getOrNull(1)?.toLongOrNull() ?: 0
        val name = uri.getQueryParameter("n").orEmpty().take(60)
        // What's read here is Fireside's to read, whoever is looking at it.
        val token = Binder.clearCallingIdentity()
        try {
            val picture = when (kind) {
                "logo" -> logo(uri)
                "album", "video" -> File(dir, "$kind-$id").takeIf { id != 0L && (it.made() || make(context, kind, id, it)) }
                else -> null
            }
            // The app draws its own tiles, in the size and theme at hand.
            if (picture == null && own && uri.getQueryParameter("tile") == null) throw FileNotFoundException()
            val file = picture ?: File(dir, "tile-${sha1(name)}").also { if (!it.made()) save(tile(context, name), it) }
            return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
        } finally {
            Binder.restoreCallingIdentity(token)
        }
    }

    private fun logo(uri: Uri): File? {
        val from = uri.getQueryParameter("u").orEmpty()
        if (from.isEmpty()) return null
        val path = runCatching { runBlocking { Fireside.ask("logo", "logo" to from, "url" to uri.getQueryParameter("s").orEmpty()) }.text }.getOrDefault("")
        return File(path).takeIf { path.isNotEmpty() && it.exists() }
    }

    private fun make(context: Context, kind: String, id: Long, to: File): Boolean {
        val key = to.name
        if (System.currentTimeMillis() - (misses[key] ?: 0) < 5 * 60_000) return false
        turns.acquire()
        try {
            if (to.made()) return true
            val made = runCatching { if (id < 0) added(context, kind, id) else if (kind == "album") cover(context, id) else frame(context, id) }.getOrNull()
            if (made == null) misses[key] = System.currentTimeMillis() else save(if (kind == "album") square(made) else made, to)
            return made != null
        } finally {
            turns.release()
        }
    }

    private fun cover(context: Context, album: Long): Bitmap? =
        if (Build.VERSION.SDK_INT >= 29) context.contentResolver.loadThumbnail(ContentUris.withAppendedId(MediaStore.Audio.Albums.EXTERNAL_CONTENT_URI, album), Size(SIZE, SIZE), null)
        else context.contentResolver.openInputStream(ContentUris.withAppendedId(Uri.parse("content://media/external/audio/albumart"), album))?.use(BitmapFactory::decodeStream)

    @Suppress("DEPRECATION")
    private fun frame(context: Context, id: Long): Bitmap? =
        if (Build.VERSION.SDK_INT >= 29) context.contentResolver.loadThumbnail(ContentUris.withAppendedId(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, id), Size(640, 640), null)
        else MediaStore.Video.Thumbnails.getThumbnail(context.contentResolver, id, MediaStore.Video.Thumbnails.MINI_KIND, null)

    /** From a file in an added folder, which Android has made no picture of. */
    private fun added(context: Context, kind: String, id: Long): Bitmap? {
        val from = Added.pictures[id] ?: return null
        val r = MediaMetadataRetriever()
        try {
            r.setDataSource(context, from)
            if (kind == "album") return r.embeddedPicture?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }
            val at = minOf((r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0) / 4, 20_000) * 1000
            return if (Build.VERSION.SDK_INT >= 27) r.getScaledFrameAtTime(at, MediaMetadataRetriever.OPTION_CLOSEST_SYNC, 640, 640) else r.getFrameAtTime(at)
        } finally {
            r.release()
        }
    }

    /** Covers come in every shape; they're fitted onto a square so nothing is cut off. */
    private fun square(b: Bitmap): Bitmap {
        if (b.width == b.height) return b
        val scale = SIZE.toFloat() / maxOf(b.width, b.height)
        val out = createBitmap(SIZE, SIZE)
        val canvas = Canvas(out)
        canvas.drawColor(0xFF101614.toInt())
        val (w, h) = b.width * scale to b.height * scale
        val soft = b.copy(Bitmap.Config.ARGB_8888, false) ?: b
        canvas.drawBitmap(soft, null, RectF((SIZE - w) / 2, (SIZE - h) / 2, (SIZE + w) / 2, (SIZE + h) / 2), Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG))
        return out
    }

    private fun save(b: Bitmap, to: File) {
        val part = File(to.path + ".part${Thread.currentThread().id}")
        part.outputStream().use {
            b.compress(Bitmap.CompressFormat.JPEG, 88, it)
            it.fd.sync()
        }
        part.renameTo(to)
    }

    /** A phone that lost power while saving can leave an empty file behind, which has to be made again. */
    private fun File.made() = length() > 0

    override fun getType(uri: Uri) = "image/jpeg"
    override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?): Cursor? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun update(uri: Uri, values: ContentValues?, s: String?, a: Array<out String>?) = 0
    override fun delete(uri: Uri, s: String?, a: Array<out String>?) = 0

    companion object {
        private const val SIZE = 512

        /** A few at a time: a page of videos asks for dozens at once. */
        private val turns = Semaphore(4)
        private val misses = java.util.concurrent.ConcurrentHashMap<String, Long>()

        private fun sha1(s: String) = MessageDigest.getInstance("SHA-1").digest(s.toByteArray()).joinToString("") { "%02x".format(it) }

        private fun at(kind: String, id: Long, name: String, more: Uri.Builder.() -> Unit = {}): Uri = Uri.Builder().scheme("content")
            .authority("${BuildConfig.APPLICATION_ID}.covers").appendPath(kind).appendPath("$id").appendQueryParameter("n", name).apply(more).build()

        fun album(id: Long, name: String) = at("album", id, name)
        fun video(id: Long, name: String) = at("video", id, name)
        fun tile(name: String) = at("tile", 0, name)
        fun logo(url: String, stream: String, name: String) = if (url.isEmpty()) tile(name) else at("logo", 0, name) { appendQueryParameter("u", url).appendQueryParameter("s", stream) }

        /** The same picture for the lock screen and notification, which need a tile when there's none. */
        fun always(uri: Uri): Uri = uri.buildUpon().appendQueryParameter("tile", "1").build()

        /** The tile colors: muted Sedge tones, picked by name so an album always gets the same one. */
        val TONES = intArrayOf(0xFF247268.toInt(), 0xFF8A5A2B.toInt(), 0xFF4F6F8F.toInt(), 0xFF617F28.toInt(), 0xFF8C4A63.toInt(), 0xFF5B6770.toInt())

        fun tone(name: String) = TONES[(name.lowercase().hashCode() and 0x7FFFFFFF) % TONES.size]

        fun initial(name: String) = name.firstOrNull { it.isLetterOrDigit() }?.uppercase() ?: "♪"

        private fun tile(context: Context, name: String): Bitmap {
            val out = createBitmap(SIZE, SIZE)
            val canvas = Canvas(out)
            val tone = tone(name)
            canvas.drawColor(tone)
            val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = ColorUtils.blendARGB(tone, 0xFFF8F9F5.toInt(), 0.9f)
                typeface = ResourcesCompat.getFont(context, R.font.young_serif)
                textSize = SIZE * 0.52f
                textAlign = Paint.Align.CENTER
            }
            val letter = initial(name)
            val box = Rect().also { paint.getTextBounds(letter, 0, letter.length, it) }
            canvas.drawText(letter, SIZE / 2f, SIZE / 2f - box.exactCenterY(), paint)
            return out
        }
    }
}
