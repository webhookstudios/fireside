package io.github.webhookstudios.fireside.core

import kotlinx.serialization.Serializable

/** Names match the desktop app's settings where the meaning does (rust/src/api.rs). */
@Serializable
data class Settings(
    val theme: String = "sedge",
    val scheme: String = "system",
    val accent: String = "",
    val speed: Float = 1f,
    val resume: Boolean = true,
    val autoplay_next: Boolean = true,
    /** "off", "all" or "one". */
    val repeat: String = "off",
    val skip_seconds: Float = 10f,
    val live_tv: Boolean = true,
    val channel_logos: Boolean = true,
    val eq_on: Boolean = false,
    val eq_preset: String = "flat",
    val eq_bands: List<Float> = List(10) { 0f },
    /** "embers", "cover" or "plain". */
    val backdrop: String = "embers",
    /** "contain", "cover" or "fill". */
    val fit: String = "contain",
    val sub_auto: Boolean = true,
    val sub_size: Float = 24f,
    /** "window", "sound" or "pause". */
    val leaving: String = "window",
    /** "newest", "name" or "longest". */
    val video_sort: String = "newest",
    val swipes: Boolean = true,
    val last: String = "",
    val last_at: Double = 0.0,
    val new_videos: Boolean = true,
    val new_music: Boolean = true,
    val home_going: Boolean = true,
    val home_played: Boolean = true,
    val home_channels: Boolean = true,
    /** Folders on Home show as "folders" to open, or with their "videos" in a grid each. */
    val home_folders: String = "folders",
    /** The size of each list of tiles there, across and down ([grid]). */
    val home_grids: Map<String, List<Int>> = emptyMap(),
    /** Folders of videos kept on Home. */
    val starred: List<String> = emptyList(),
    /** Folders of music, and playlists by name, kept there too ([Pin]). */
    val starred_music: List<String> = emptyList(),
    val home_playlists: List<String> = emptyList(),
    /** Pictures chosen for them ([FolderCovers]). */
    val folder_covers: Map<String, String> = emptyMap(),
    val hidden_videos: List<String> = emptyList(),
    val hidden_music: List<String> = emptyList(),
    /** Folders added by hand, by the address Android gave them ([Added]). */
    val added_videos: List<String> = emptyList(),
    val added_music: List<String> = emptyList(),
) {
    val skip get() = skip_seconds.toInt()
    /** Columns and rows of one kind of tiles on Home. */
    fun grid(kind: Kind) = home_grids[kind.list].let { (it?.getOrNull(0) ?: 2) to (it?.getOrNull(1) ?: 2) }
    fun hidden(video: Boolean) = if (video) hidden_videos else hidden_music
    fun added(video: Boolean) = if (video) added_videos else added_music
}

@Serializable
data class Resume(val location: String, val position: Double, val duration: Double) {
    val fraction get() = if (duration > 0) (position / duration).toFloat().coerceIn(0f, 1f) else 0f
    val left get() = (duration - position).toLong().coerceAtLeast(0)
}

@Serializable
data class Recent(val location: String, val title: String)

@Serializable
data class History(val resume: List<Resume> = emptyList(), val recent: List<Recent> = emptyList())

@Serializable
data class Playlist(val name: String, val items: List<String> = emptyList())

@Serializable
data class Channel(
    val name: String,
    val url: String,
    val group: String = "",
    val logo: String = "",
    val favorite: Boolean = false,
    val list: String = "",
    val on: Boolean = true,
)

@Serializable
data class Channels(val found: Int = 0, val channels: List<Channel> = emptyList())

@Serializable
data class TvList(val name: String, val url: String = "", val count: Int = 0, val on: Int = 0)

@Serializable
data class Tv(
    val total: Int = 0,
    val on: Int = 0,
    val favorites: Int = 0,
    val groups: List<String> = emptyList(),
    val all_groups: List<String> = emptyList(),
    val lists: List<TvList> = emptyList(),
)

@Serializable
data class Imported(val added: Int = 0, val known: Int = 0, val removed: Int = 0) {
    val words
        get() = listOfNotNull(
            if (added == 1) "1 channel added" else if (added > 0 || known + removed == 0) "$added channels added" else null,
            if (known > 0) "$known already here" else null,
            if (removed > 0) "$removed gone from the list" else null,
        ).joinToString(", ")
}

@Serializable
data class Preset(val id: String, val name: String, val gains: List<Float>)

@Serializable
data class Presets(val frequencies: List<Int>, val presets: List<Preset>)
