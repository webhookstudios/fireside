package io.github.webhookstudios.fireside.ui

import android.app.SearchManager
import android.content.Intent
import android.graphics.Color as AndroidColor
import android.net.Uri
import android.os.Bundle
import android.provider.MediaStore
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.FiresideError
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Track
import io.github.webhookstudios.fireside.core.text
import io.github.webhookstudios.fireside.play.Lineup
import io.github.webhookstudios.fireside.play.Opened
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        val splash = installSplashScreen()
        super.onCreate(savedInstanceState)
        splash.setKeepOnScreenCondition { !Fireside.isReady }
        enableEdgeToEdge()
        // Not again when the phone is turned.
        if (savedInstanceState == null) take(intent)
        setContent {
            FiresideTheme(rememberSettings()) {
                val dark = sedge.dark
                LaunchedEffect(dark) {
                    val style = if (dark) SystemBarStyle.dark(AndroidColor.TRANSPARENT) else SystemBarStyle.light(AndroidColor.TRANSPARENT, AndroidColor.TRANSPARENT)
                    enableEdgeToEdge(style, style)
                }
                App()
            }
        }
    }

    override fun onStart() {
        super.onStart()
        PlayerLink.connect(applicationContext)
        // The permission may have been changed in Android's settings meanwhile.
        Library.read()
        // Android lets a paused player go while Fireside is out of sight, so this is for every return.
        Fireside.scope.launch { PlayerLink.offerLastWhenReady() }
    }

    override fun onStop() {
        PlayerLink.disconnect()
        super.onStop()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        take(intent)
    }

    private fun take(intent: Intent?) {
        if (intent?.getBooleanExtra(PLAYING, false) == true) requests.value = Request.Playing
        when (intent?.action) {
            MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH -> {
                requests.value = Request.Playing
                PlayerLink.search(intent.getStringExtra(SearchManager.QUERY).orEmpty())
            }
            // "Watch this: https://…" shared from a browser.
            Intent.ACTION_SEND -> doing {
                val said = intent.getStringExtra(Intent.EXTRA_TEXT).orEmpty()
                val url = Fireside.ask("address", "text" to (Regex("""https?://\S+""").find(said)?.value ?: said)).text
                main { PlayerLink.play(this, Lineup.ONE, url, video = true) }
            }
            Intent.ACTION_VIEW -> intent.data?.let { open(it, intent.type) }
        }
    }

    /** "Open with Fireside". */
    private fun open(uri: Uri, said: String?) = doing {
        if (uri.scheme != "content" && uri.scheme != "file") {
            val url = Fireside.ask("address", "text" to uri.toString()).text
            return@doing main { PlayerLink.play(this, Lineup.ONE, url, video = said?.startsWith("audio/") != true || "mpegurl" in said) }
        }
        val opened = withContext(Dispatchers.IO) {
            var name = uri.lastPathSegment.orEmpty().substringAfterLast('/')
            var size = 0L
            if (uri.scheme == "content") runCatching {
                contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { if (it.moveToFirst()) { name = it.getString(0) ?: name; size = it.getLong(1) } }
            }
            val type = said ?: contentResolver.getType(uri).orEmpty()
            if (name.substringAfterLast('.').lowercase() in listOf("m3u", "m3u8")) {
                val text = contentResolver.openInputStream(uri)?.use { it.readAtMost(40 * 1024 * 1024).decodeToString() } ?: throw FiresideError("Couldn't open that file.")
                requests.value = Request.Channels(name, text)
                return@withContext null
            }
            // The same file from the library remembers its place, and brings its neighbors.
            val shelf = Library.ready()
            (shelf.allVideos + shelf.allSongs).firstOrNull { it.uri == uri || (size > 0 && it.size == size && it.loc.endsWith("/$name")) }
                ?: Track(loc = uri.toString(), uri = uri, title = name.substringBeforeLast('.').ifEmpty { "Opened file" }, video = !type.startsWith("audio/") && name.substringAfterLast('.').lowercase() !in SOUNDS, size = size).also(Opened::remember)
        } ?: return@doing
        main {
            PlayerLink.play(this, if (opened.loc.startsWith("/")) (if (opened.video) Lineup.folder(opened.folder) else Lineup.album(opened.albumId)) else Lineup.ONE, opened)
            if (!opened.video) requests.value = Request.Playing
        }
    }

    companion object {
        const val PLAYING = "playing"
        private val SOUNDS = listOf("mp3", "m4a", "aac", "flac", "ogg", "oga", "opus", "wav", "wma", "mid", "amr")
        val requests = MutableStateFlow<Request?>(null)
    }
}

sealed interface Request {
    data object Playing : Request

    /** A channel list opened from another app. */
    class Channels(val name: String, val text: String) : Request
}
