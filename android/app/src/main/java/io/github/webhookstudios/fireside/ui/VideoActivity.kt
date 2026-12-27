package io.github.webhookstudios.fireside.ui

import android.app.PictureInPictureParams
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.util.Rational
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.lifecycleScope
import io.github.webhookstudios.fireside.core.Fireside
import kotlinx.coroutines.launch

/** Videos and channels: black, edge to edge, and able to shrink to a small window. */
class VideoActivity : ComponentActivity() {
    private var small by mutableStateOf(false)

    /** The person asked for the sound alone, or to rotate, on this screen. */
    private var soundOnly = false
    private var turned = false
    private var oriented = ""

    /** What this screen was opened for, going by [PlayerLink.opened]. */
    private var mine = 0
    private var where = Rect()

    private val canShrink by lazy { packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE) }
    private val leaving get() = Fireside.settings.value.leaving

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val dark = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
        enableEdgeToEdge(dark, dark)
        if (Build.VERSION.SDK_INT >= 28) window.attributes = window.attributes.apply {
            layoutInDisplayCutoutMode = if (Build.VERSION.SDK_INT >= 30) WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS else WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
        hideBars()
        lifecycleScope.launch { PlayerLink.now.collect(::follow) }
        setContent {
            val settings = rememberSettings()
            // Always dark: the screen around a video shouldn't glow.
            val theme = remember(settings) { if (Themes.all[settings.theme]?.dark == false) settings.copy(theme = "sedge", scheme = "dark") else settings.copy(scheme = "dark") }
            FiresideTheme(theme) {
                VideoScreen(
                    small = small,
                    canShrink = canShrink,
                    onBack = ::leave,
                    onShrink = ::shrink,
                    onRotate = ::rotate,
                    onSound = { soundOnly = true; say("Listening. Tap the notification or the player to watch again."); leave() },
                    onPlaced = { if (it != where) { where = it; tellSize() } },
                )
            }
            val now by rememberNow()
            LaunchedEffect(now.playing, now.shape, now.tv, settings.leaving) { tellSize() }
        }
    }

    private fun hideBars() = WindowCompat.getInsetsController(window, window.decorView).run {
        systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        hide(WindowInsetsCompat.Type.systemBars())
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideBars()
    }

    override fun onStart() {
        super.onStart()
        soundOnly = false
        mine = PlayerLink.opened
        PlayerLink.connect(applicationContext)
        PlayerLink.picture(true)
    }

    override fun onStop() {
        val now = PlayerLink.now.value
        // Something opened since, or a song, isn't this screen's to pause.
        val still = mine == PlayerLink.opened && (now.video || !now.active)
        if (!isChangingConfigurations && now.tv.isEmpty() && still) if (soundOnly || leaving == "sound") PlayerLink.picture(false) else PlayerLink.pause()
        PlayerLink.disconnect()
        super.onStop()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        soundOnly = false
        mine = PlayerLink.opened
        turned = false
    }

    private var played = false

    /** Turns the phone to suit the video, and closes when there's no video to show any more. */
    private fun follow(now: Now) {
        if (now.active && now.video) {
            played = true
            window.decorView.keepScreenOn = now.wantsToPlay && now.tv.isEmpty()
            // Channels are wide, so there's no need to wait and see.
            if ((now.shape > 0 || now.live) && oriented != now.media) {
                oriented = now.media
                if (!turned && resources.configuration.smallestScreenWidthDp < 600) turn(now.shape >= 1f || now.shape <= 0)
            }
        } else if (played && (now.active || PlayerLink.player.value != null)) finish()
    }

    private fun turn(sideways: Boolean) {
        requestedOrientation = if (sideways) ActivityInfo.SCREEN_ORIENTATION_USER_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_USER_PORTRAIT
    }

    private fun rotate() {
        turned = true
        turn(resources.configuration.orientation != Configuration.ORIENTATION_LANDSCAPE)
    }

    private fun leave() {
        // Opened from the notification there may be nothing of Fireside underneath.
        if (isTaskRoot) startActivity(Intent(this, MainActivity::class.java))
        finish()
    }

    // ---- the small window -------------------------------------------------------------------

    private fun size(): PictureInPictureParams {
        val now = PlayerLink.now.value
        val shape = (if (now.shape > 0) now.shape else 16 / 9f).coerceIn(0.42f, 2.38f)
        val p = PictureInPictureParams.Builder().setAspectRatio(Rational((shape * 1000).toInt(), 1000))
        if (!where.isEmpty) p.setSourceRectHint(where)
        if (Build.VERSION.SDK_INT >= 31) p.setAutoEnterEnabled(now.wantsToPlay && leaving == "window" && now.tv.isEmpty())
        return p.build()
    }

    private fun tellSize() {
        if (canShrink) runCatching { setPictureInPictureParams(size()) }
    }

    private fun shrink() {
        if (canShrink) runCatching { enterPictureInPictureMode(size()) }
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        // Newer phones do this by themselves, more smoothly.
        if (Build.VERSION.SDK_INT < 31 && leaving == "window" && !soundOnly && !isFinishing && PlayerLink.now.value.let { it.wantsToPlay && it.tv.isEmpty() }) shrink()
    }

    override fun onPictureInPictureModeChanged(now: Boolean, config: Configuration) {
        super.onPictureInPictureModeChanged(now, config)
        small = now
    }
}
