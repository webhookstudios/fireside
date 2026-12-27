package io.github.webhookstudios.fireside.ui

import android.content.ContentValues
import android.content.Context
import android.graphics.Bitmap
import android.media.MediaScannerConnection
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.view.PixelCopy
import android.view.SurfaceView
import androidx.media3.common.VideoSize
import io.github.webhookstudios.fireside.core.FiresideError
import java.io.File
import java.io.OutputStream
import kotlin.coroutines.resume
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

/** Saves the picture a video is showing, in the video's own size, to Pictures/Fireside. */
object Snapshot {
    const val FOLDER = "Fireside"

    suspend fun take(context: Context, view: SurfaceView, size: VideoSize, name: String) {
        val wide = if (size.width > 0) (size.width * size.pixelWidthHeightRatio).roundToInt() else view.width
        val high = if (size.height > 0) size.height else view.height
        if (wide <= 0 || high <= 0 || !view.holder.surface.isValid) throw FiresideError("There's no picture to save yet.")
        val picture = Bitmap.createBitmap(wide, high, Bitmap.Config.ARGB_8888)
        val result = withContext(Dispatchers.Main) {
            suspendCancellableCoroutine { done -> PixelCopy.request(view, picture, { done.resume(it) }, Handler(Looper.getMainLooper())) }
        }
        if (result != PixelCopy.SUCCESS) throw FiresideError("This picture couldn't be saved. Try again in a moment.")
        withContext(Dispatchers.IO) { save(context, picture, fileName(name)) }
        picture.recycle()
    }

    fun fileName(name: String) = name.map { if (it.isISOControl() || it in "\\/:*?\"<>|") ' ' else it }.joinToString("").trim().trimStart('.').take(120).ifEmpty { "Snapshot" } + ".jpg"

    private fun write(picture: Bitmap, to: OutputStream?) {
        if (to == null || !to.use { picture.compress(Bitmap.CompressFormat.JPEG, 95, it) }) throw FiresideError("There may not be enough space left to save the picture.")
    }

    private fun save(context: Context, picture: Bitmap, name: String) {
        if (Build.VERSION.SDK_INT < 29) {
            @Suppress("DEPRECATION")
            val folder = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES), FOLDER).apply { mkdirs() }
            var file = File(folder, name)
            var n = 1
            while (file.exists()) file = File(folder, "${name.removeSuffix(".jpg")} (${n++}).jpg")
            write(picture, file.outputStream())
            MediaScannerConnection.scanFile(context, arrayOf(file.path), null, null)
            return
        }
        val about = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, name)
            put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
            put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/$FOLDER")
            put(MediaStore.Images.Media.IS_PENDING, 1)
        }
        val all = context.contentResolver
        val uri = all.insert(MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY), about) ?: throw FiresideError("The picture couldn't be saved.")
        try {
            write(picture, all.openOutputStream(uri))
            all.update(uri, ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }, null, null)
        } catch (e: Exception) {
            all.delete(uri, null, null)
            throw e
        }
    }
}
