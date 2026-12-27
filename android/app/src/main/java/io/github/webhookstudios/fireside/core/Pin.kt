package io.github.webhookstudios.fireside.core

/** What can be kept on Home. Each kind has a list of its own there, and in the settings ([list]). */
enum class Kind(val list: String, val title: String) {
    Videos("starred", "Video folders"),
    Music("starred_music", "Music folders"),
    Playlists("home_playlists", "Playlists");

    fun on(s: Settings) = when (this) {
        Videos -> s.starred
        Music -> s.starred_music
        Playlists -> s.home_playlists
    }
}

/** A tile on Home: a folder by its path, or a playlist by its name. */
data class Pin(val kind: Kind, val id: String) {
    val name get() = if (kind == Kind.Playlists) id else folderName(id).ifEmpty { "Videos" }

    /** What its cover is kept under. A folder may hold both videos and music. */
    val key get() = when (kind) {
        Kind.Videos -> id
        Kind.Music -> "music:$id"
        Kind.Playlists -> "playlist:$id"
    }
}
