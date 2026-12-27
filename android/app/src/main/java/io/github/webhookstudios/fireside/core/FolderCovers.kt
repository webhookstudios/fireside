package io.github.webhookstudios.fireside.core

import android.content.Context
import android.graphics.Bitmap
import android.net.Uri
import coil3.SingletonImageLoader
import coil3.request.CachePolicy
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.toBitmap
import io.github.webhookstudios.fireside.play.Items
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

/**
 * The pictures people choose for the folders and playlists they keep on Home. A picture from the phone is
 * copied, so it stays when the original is moved or deleted. Without one there's an icon.
 */
object FolderCovers {
    private const val ITEM = "item:"
    private const val FILE = "file:"
    fun dir(context: Context) = File(context.filesDir, "${Fireside.folder}/folder-covers")

    /** What to show, or null for the icon. */
    fun art(context: Context, key: String, set: Settings, shelf: Shelf): Uri? {
        val cover = set.folder_covers[key] ?: return null
        if (cover.startsWith(ITEM)) return shelf.find(cover.removePrefix(ITEM))?.let(Items::art)
        return File(dir(context), cover.removePrefix(FILE)).takeIf { it.isFile }?.let(Uri::fromFile)
    }

    fun isItem(key: String, set: Settings, t: Track) = set.folder_covers[key] == ITEM + t.loc
    fun isPicture(key: String, set: Settings) = set.folder_covers[key]?.startsWith(FILE) == true

    suspend fun item(context: Context, key: String, t: Track) = put(context, key, ITEM + t.loc)
    suspend fun none(context: Context, key: String) = put(context, key, "")

    suspend fun picture(context: Context, key: String, from: Uri) = withContext(Dispatchers.IO) {
        val ask = ImageRequest.Builder(context).data(from).size(900).allowHardware(false).memoryCachePolicy(CachePolicy.DISABLED).diskCachePolicy(CachePolicy.DISABLED).build()
        val b = (SingletonImageLoader.get(context).execute(ask) as? SuccessResult)?.image?.toBitmap() ?: throw FiresideError("That picture couldn't be opened.")
        // A new name each time, or the old picture would still be on screen.
        val file = File(dir(context).apply { mkdirs() }, "${System.currentTimeMillis()}.${if (b.hasAlpha()) "png" else "jpg"}")
        file.outputStream().use {
            b.compress(if (b.hasAlpha()) Bitmap.CompressFormat.PNG else Bitmap.CompressFormat.JPEG, 90, it)
            it.fd.sync()
        }
        put(context, key, FILE + file.name)
    }

    private suspend fun put(context: Context, key: String, cover: String) {
        val before = Fireside.settings.value.folder_covers[key]
        Fireside.cover(key, cover)
        if (before != null && before != cover && before.startsWith(FILE)) withContext(Dispatchers.IO) { File(dir(context), before.removePrefix(FILE)).delete() }
    }
}
