package io.github.webhookstudios.fireside.play

import android.content.ContentResolver
import android.net.Uri
import android.os.Bundle
import androidx.core.os.bundleOf
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import androidx.media3.session.MediaConstants
import io.github.webhookstudios.fireside.BuildConfig
import io.github.webhookstudios.fireside.core.Album
import io.github.webhookstudios.fireside.core.Artist
import io.github.webhookstudios.fireside.core.Track

/** Turns Fireside's records into the items Android's media system, the car and watches understand. */
object Items {
    const val VIDEO = "fireside.video"
    const val LIVE = "fireside.live"
    const val ALBUM = "fireside.album"
    /** How many times wider than tall a video is, when that's known before it opens. */
    const val SHAPE = "fireside.shape"

    fun drawable(name: String): Uri =
        Uri.Builder().scheme(ContentResolver.SCHEME_ANDROID_RESOURCE).authority(BuildConfig.APPLICATION_ID).appendPath("drawable").appendPath(name).build()

    private fun style(browsable: Int? = null, playable: Int? = null, group: String? = null) = Bundle().apply {
        browsable?.let { putInt(MediaConstants.EXTRAS_KEY_CONTENT_STYLE_BROWSABLE, it) }
        playable?.let { putInt(MediaConstants.EXTRAS_KEY_CONTENT_STYLE_PLAYABLE, it) }
        group?.let { putString(MediaConstants.EXTRAS_KEY_CONTENT_STYLE_GROUP_TITLE, it) }
    }

    fun folder(
        id: String, title: String, subtitle: String? = null, art: Uri? = null, type: Int = MediaMetadata.MEDIA_TYPE_FOLDER_MIXED,
        browsable: Int? = null, playable: Int? = null, group: String? = null, playableToo: Boolean = false,
    ): MediaItem = MediaItem.Builder().setMediaId(id).setMediaMetadata(
        MediaMetadata.Builder().setTitle(title).setSubtitle(subtitle).setArtworkUri(art).setMediaType(type)
            .setIsBrowsable(true).setIsPlayable(playableToo).setExtras(style(browsable, playable, group)).build(),
    ).build()

    fun album(x: Album, group: String? = null) = folder(
        Lineup.album(x.id), x.title, x.artist, CoverProvider.album(x.id, x.title), MediaMetadata.MEDIA_TYPE_ALBUM,
        playable = MediaConstants.EXTRAS_VALUE_CONTENT_STYLE_LIST_ITEM, group = group,
    )

    fun artist(x: Artist, group: String? = null) = folder(
        Lineup.artist(x.name), x.name, songCount(x.songs.size), CoverProvider.album(x.songs.first().albumId, x.name), MediaMetadata.MEDIA_TYPE_ARTIST,
        playable = MediaConstants.EXTRAS_VALUE_CONTENT_STYLE_LIST_ITEM, group = group,
    )

    /** A row that does something, such as "Shuffle". */
    fun row(id: String, title: String, icon: String, group: String? = null): MediaItem = MediaItem.Builder().setMediaId(id).setMediaMetadata(
        MediaMetadata.Builder().setTitle(title).setArtworkUri(drawable(icon)).setIsBrowsable(false).setIsPlayable(true).setExtras(style(group = group)).build(),
    ).build()

    fun art(t: Track): Uri = when {
        t.live -> CoverProvider.logo(t.logo, t.loc, t.title)
        t.video -> CoverProvider.video(t.art, t.title)
        t.albumId != 0L -> CoverProvider.album(t.albumId, t.album)
        else -> CoverProvider.tile(t.title)
    }

    /** One thing from the library, as listed ([group]) or as handed to the player with its real address. */
    fun track(t: Track, from: String, group: String? = null): MediaItem {
        val meta = MediaMetadata.Builder()
            .setTitle(t.title)
            .setArtist(t.artist.ifEmpty { null })
            .setSubtitle(t.artist.ifEmpty { null })
            .setArtworkUri(CoverProvider.always(art(t)))
            .setMediaType(if (t.live) MediaMetadata.MEDIA_TYPE_TV_CHANNEL else if (t.video) MediaMetadata.MEDIA_TYPE_VIDEO else MediaMetadata.MEDIA_TYPE_MUSIC)
            .setIsBrowsable(false)
            .setIsPlayable(true)
            .setExtras(style(group = group).apply { putAll(bundleOf(VIDEO to t.video, LIVE to t.live, ALBUM to t.albumId, SHAPE to t.shape)) })
        if (!t.video) meta.setAlbumTitle(t.album.ifEmpty { null })
        if (t.duration > 0) meta.setDurationMs(t.duration)
        return MediaItem.Builder().setMediaId(Lineup.id(from, t.loc)).setUri(t.uri)
            .setMimeType(if (t.stream && t.loc.substringBefore('?').endsWith(".m3u8", true)) MimeTypes.APPLICATION_M3U8 else null)
            .setMediaMetadata(meta.build()).build()
    }
}

val MediaItem.loc get() = mediaId.substringAfter('|', "")
val MediaItem.from get() = mediaId.removePrefix("~").substringBefore('|')
val MediaItem.isVideo get() = mediaMetadata.extras?.getBoolean(Items.VIDEO) == true
val MediaItem.isLive get() = mediaMetadata.extras?.getBoolean(Items.LIVE) == true
