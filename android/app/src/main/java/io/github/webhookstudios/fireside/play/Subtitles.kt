package io.github.webhookstudios.fireside.play

import android.content.ContentUris
import android.content.Context
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.provider.OpenableColumns
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import io.github.webhookstudios.fireside.core.Added
import io.github.webhookstudios.fireside.core.Track
import java.io.File
import java.util.Locale

/** Subtitle files, found beside a video or picked by hand. */
object Subtitles {
    private fun type(name: String) = when (name.substringAfterLast('.').lowercase()) {
        "srt" -> MimeTypes.APPLICATION_SUBRIP
        "vtt" -> MimeTypes.TEXT_VTT
        "ass", "ssa" -> MimeTypes.TEXT_SSA
        "ttml", "dfxp", "xml" -> MimeTypes.APPLICATION_TTML
        else -> null
    }

    /** "Camp Night.srt" and "Camp Night.en.srt" both belong to "Camp Night.mkv". */
    fun beside(context: Context, t: Track): List<MediaItem.SubtitleConfiguration> {
        if (!t.video || t.stream) return emptyList()
        val base = File(t.loc).nameWithoutExtension
        return (files(context, t.folder) + Added.beside(context, t.uri)).distinctBy { it.first }.filter { (name, _) -> type(name) != null && (name.substringBeforeLast('.') == base || name.startsWith("$base.")) }
            .sortedBy { it.first.length }
            .mapIndexed { i, (name, uri) ->
                val said = name.substringBeforeLast('.').removePrefix(base).trim('.')
                config(uri, name, said.ifEmpty { "Subtitles" }, first = i == 0)
            }
    }

    private fun config(uri: Uri, name: String, label: String, first: Boolean): MediaItem.SubtitleConfiguration {
        val language = label.takeIf { it.length in 2..3 }?.let { Locale.forLanguageTag(it) }?.takeIf { it.displayLanguage != label }
        return MediaItem.SubtitleConfiguration.Builder(uri)
            .setMimeType(type(name))
            .setId(name)
            .setLanguage(language?.language)
            .setLabel(language?.displayLanguage?.replaceFirstChar { it.uppercase() } ?: label)
            .setSelectionFlags(if (first) C.SELECTION_FLAG_DEFAULT else 0)
            .build()
    }

    /** One picked by hand, whatever it's called. Null when it isn't a kind Fireside reads. */
    fun picked(context: Context, uri: Uri): MediaItem.SubtitleConfiguration? {
        val name = context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null } ?: uri.lastPathSegment.orEmpty()
        return if (type(name) == null) null else config(uri, name, name.substringBeforeLast('.'), first = true)
    }

    private fun files(context: Context, folder: String): List<Pair<String, Uri>> {
        if (Build.VERSION.SDK_INT < 30) return File(folder).listFiles().orEmpty().map { it.name to Uri.fromFile(it) }
        val from = MediaStore.Files.getContentUri(MediaStore.VOLUME_EXTERNAL)
        val out = ArrayList<Pair<String, Uri>>()
        runCatching {
            context.contentResolver.query(
                from, arrayOf(MediaStore.MediaColumns._ID, MediaStore.MediaColumns.DATA),
                "${MediaStore.Files.FileColumns.MEDIA_TYPE} = ${MediaStore.Files.FileColumns.MEDIA_TYPE_SUBTITLE}", null, null,
            )?.use { c -> while (c.moveToNext()) File(c.getString(1)).let { if (it.parent == folder) out += it.name to ContentUris.withAppendedId(from, c.getLong(0)) } }
        }
        return out
    }
}
