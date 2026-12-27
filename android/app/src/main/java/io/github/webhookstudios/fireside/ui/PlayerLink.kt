package io.github.webhookstudios.fireside.ui

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.core.os.bundleOf
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.session.MediaController
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionError
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.MoreExecutors
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Track
import io.github.webhookstudios.fireside.play.Items
import io.github.webhookstudios.fireside.play.Lineup
import io.github.webhookstudios.fireside.play.PlaybackService
import io.github.webhookstudios.fireside.play.Screen
import io.github.webhookstudios.fireside.play.from
import io.github.webhookstudios.fireside.play.isLive
import io.github.webhookstudios.fireside.play.isVideo
import io.github.webhookstudios.fireside.play.loc
import io.github.webhookstudios.fireside.play.trouble
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext

data class Now(
    val media: String = "",
    val loc: String = "",
    val from: String = "",
    val title: String = "",
    val artist: String = "",
    val album: String = "",
    val albumId: Long = 0,
    val art: Uri? = null,
    val video: Boolean = false,
    val live: Boolean = false,
    /** Width over height, once known. */
    val shape: Float = 0f,
    val wantsToPlay: Boolean = false,
    val playing: Boolean = false,
    val loading: Boolean = false,
    val ended: Boolean = false,
    val speed: Float = 1f,
    val duration: Long = 0,
    val problem: String? = null,
    val shuffle: Boolean = false,
    val repeat: Int = Player.REPEAT_MODE_OFF,
    val next: Boolean = false,
    val previous: Boolean = false,
    val sleepAt: Long = 0,
    val sleepEnd: Boolean = false,
    /** The TV or speaker it's playing on, or empty for this phone. */
    val tv: String = "",
    val tvId: String = "",
    /** How much later the subtitles come, in milliseconds. */
    val delay: Long = 0,
) {
    val active get() = media.isNotEmpty()
    val sleeping get() = sleepAt > 0 || sleepEnd
}

/** One place in the queue: [index] is where the player keeps it. */
class Line(val index: Int, val key: String, val title: String, val artist: String, val art: Uri?, val video: Boolean)

/** The screens' connection to the playback service. */
object PlayerLink {
    private val _now = MutableStateFlow(Now())
    val now: StateFlow<Now> = _now

    /** Goes up whenever the queue changes. */
    private val _turns = MutableStateFlow(0)
    val turns: StateFlow<Int> = _turns

    private val _player = MutableStateFlow<MediaController?>(null)
    val player: StateFlow<MediaController?> = _player

    private var users = 0
    private var future: ListenableFuture<MediaController>? = null
    /** What was asked for before the player was ready, in order. */
    private val waiting = mutableListOf<(MediaController) -> Unit>()

    /** The person closed the player, so it stays away until they play something. */
    @Volatile private var closed = false

    /** Both the main and the video screen hold on to it while they're showing. */
    fun connect(context: Context) {
        users++
        if (future != null) return
        val app = context.applicationContext
        val f = MediaController.Builder(app, SessionToken(app, ComponentName(app, PlaybackService::class.java)))
            .setListener(object : MediaController.Listener {
                override fun onExtrasChanged(controller: MediaController, extras: Bundle) = read(controller)
                override fun onError(controller: MediaController, error: SessionError) {
                    if (!error.extras.getBoolean(PlaybackService.AGAIN)) say(error.message)
                }

                // Android let the service go, so there's nothing to hold any more.
                override fun onDisconnected(controller: MediaController) {
                    if (_player.value === controller) {
                        future = null
                        _player.value = null
                        if (users > 0) {
                            users--
                            connect(app)
                        }
                    }
                }
            })
            .buildAsync()
        future = f
        f.addListener({
            val c = runCatching { f.get() }.getOrNull() ?: return@addListener
            _player.value = c
            c.addListener(object : Player.Listener {
                override fun onEvents(p: Player, events: Player.Events) {
                    read(c)
                    if (events.containsAny(Player.EVENT_TIMELINE_CHANGED, Player.EVENT_SHUFFLE_MODE_ENABLED_CHANGED, Player.EVENT_MEDIA_ITEM_TRANSITION)) _turns.value++
                }
            })
            // Coming back to something paused, keep showing it until it's loaded again.
            if (c.mediaItemCount > 0 || !_now.value.active) read(c)
            val asked = waiting.toList()
            waiting.clear()
            asked.forEach { it(c) }
        }, MoreExecutors.directExecutor())
    }

    fun disconnect() {
        if (--users > 0) return
        users = 0
        val f = future
        future = null
        _player.value = null
        f?.let(MediaController::releaseFuture)
    }

    private fun read(c: MediaController) {
        val item = c.currentMediaItem
        val m = c.mediaMetadata
        val extras = c.sessionExtras
        _now.value = Now(
            media = item?.mediaId.orEmpty(),
            loc = item?.loc.orEmpty(),
            from = item?.from.orEmpty(),
            title = m.title?.toString().orEmpty(),
            artist = m.artist?.toString().orEmpty(),
            album = m.albumTitle?.toString().orEmpty(),
            albumId = item?.mediaMetadata?.extras?.getLong(Items.ALBUM) ?: 0,
            art = item?.mediaMetadata?.artworkUri,
            video = item?.isVideo == true,
            // A pasted link can turn out to be live, too.
            live = item?.isLive == true || c.isCurrentMediaItemLive,
            shape = c.videoSize.let { if (it.height > 0) it.width * it.pixelWidthHeightRatio / it.height else item?.mediaMetadata?.extras?.getFloat(Items.SHAPE) ?: 0f },
            wantsToPlay = c.playWhenReady && c.playbackState != Player.STATE_IDLE && c.playbackState != Player.STATE_ENDED,
            playing = c.isPlaying,
            loading = c.playWhenReady && c.playbackState == Player.STATE_BUFFERING,
            ended = c.playbackState == Player.STATE_ENDED,
            speed = c.playbackParameters.speed,
            duration = c.duration.coerceAtLeast(0),
            problem = c.playerError?.let { trouble(it.errorCode) },
            shuffle = c.shuffleModeEnabled,
            repeat = c.repeatMode,
            next = c.hasNextMediaItem(),
            previous = c.hasPreviousMediaItem(),
            sleepAt = extras.getLong(PlaybackService.SLEEP_AT),
            sleepEnd = extras.getBoolean(PlaybackService.SLEEP_END),
            tv = extras.getString(PlaybackService.TV).orEmpty(),
            tvId = extras.getString(PlaybackService.TV_ID).orEmpty(),
            delay = extras.getLong(PlaybackService.DELAY),
        )
    }

    private fun use(block: (MediaController) -> Unit) {
        val c = _player.value
        if (c != null) block(c) else waiting += block
    }

    /** Goes up with everything opened by hand, so a video screen can tell it has been replaced. */
    var opened = 0
        private set

    /** Plays [loc] with what's around it in [from]; a video opens its own screen. */
    fun play(context: Context, from: String, loc: String = "", video: Boolean = false, shuffle: Boolean = false, soundOnly: Boolean = false) {
        val id = Lineup.id(from, loc, shuffle)
        opened++
        use {
            closed = false
            if (loc.isNotEmpty() && !soundOnly && it.currentMediaItem?.mediaId == id && it.playerError == null) {
                if (it.playbackState == Player.STATE_ENDED) it.seekTo(0)
                if (it.playbackState == Player.STATE_IDLE) it.prepare()
                it.play()
            } else {
                val how = MediaItem.RequestMetadata.Builder().setExtras(bundleOf(PlaybackService.SOUND to soundOnly)).build()
                it.setMediaItem(MediaItem.Builder().setMediaId(id).setRequestMetadata(how).build())
                it.prepare()
                it.play()
            }
        }
        if (video) openVideo(context)
    }

    fun play(context: Context, from: String, t: Track) = play(context, from, t.loc, t.video)

    fun openVideo(context: Context) = context.startActivity(Intent(context, VideoActivity::class.java))

    /** Plays what someone asked for in words. */
    fun search(words: String) = use {
        closed = false
        it.setMediaItem(MediaItem.Builder().setRequestMetadata(MediaItem.RequestMetadata.Builder().setSearchQuery(words).build()).build())
        it.prepare()
        it.play()
    }

    fun toggle() = use {
        when {
            it.playWhenReady && it.playbackState != Player.STATE_ENDED && it.playbackState != Player.STATE_IDLE && it.playerError == null -> it.pause()
            it.playbackState == Player.STATE_ENDED -> {
                it.seekTo(0)
                it.play()
            }
            else -> {
                if (it.playbackState == Player.STATE_IDLE) it.prepare()
                it.play()
            }
        }
    }

    fun pause() = _player.value?.pause()
    fun back() = use { it.seekBack() }
    fun forward() = use { it.seekForward() }
    fun next() = use { it.seekToNextMediaItem() }
    fun previous() = use { if (_now.value.live || _now.value.video) it.seekToPreviousMediaItem() else it.seekToPrevious() }
    fun seek(ms: Long) = use { it.seekTo(ms) }
    fun position() = _player.value?.currentPosition ?: 0L

    /** Double speed while a finger rests on the picture. It isn't remembered. */
    fun rush(on: Boolean) = use { it.setPlaybackSpeed(if (on) 2f else Fireside.settings.value.speed) }
    fun repeat(mode: Int) = use { it.repeatMode = mode }

    private fun send(what: String, args: Bundle = Bundle.EMPTY) = use { it.sendCustomCommand(SessionCommand(what, Bundle.EMPTY), args) }
    fun shuffle() = send(PlaybackService.SHUFFLE)
    fun repeat() = send(PlaybackService.REPEAT)
    fun speed(x: Float) = send(PlaybackService.SPEED, bundleOf(PlaybackService.VALUE to x))
    fun sleep(minutes: Int) = send(PlaybackService.SLEEP, bundleOf(PlaybackService.VALUE to minutes))
    fun picture(on: Boolean) = send(PlaybackService.PICTURE, bundleOf(PlaybackService.VALUE to on))
    fun subtitles(uri: Uri) = send(PlaybackService.SUBTITLES, bundleOf(PlaybackService.VALUE to uri.toString()))
    fun delay(ms: Long) = send(PlaybackService.DELAY, bundleOf(PlaybackService.VALUE to ms))
    /** Plays on a TV or speaker, or here again with null. */
    fun cast(to: Screen?) = send(PlaybackService.TV, if (to == null) Bundle.EMPTY else bundleOf(PlaybackService.TV_ID to to.id, PlaybackService.VALUE to to.name))
    fun stop() = use { closed = true; it.stop(); it.clearMediaItems() }

    // ---- the queue --------------------------------------------------------------------------

    /** Lines songs up after the current one, or at the end. With nothing on, they just play. */
    fun queue(context: Context, from: String, loc: String = "", next: Boolean, what: String) = use {
        val id = Lineup.id(from, loc)
        if (it.mediaItemCount == 0 || _now.value.video) return@use play(context, from, loc)
        val item = MediaItem.Builder().setMediaId(id).build()
        if (next) it.addMediaItem(it.currentMediaItemIndex + 1, item) else it.addMediaItem(item)
        say(if (next) "$what plays next" else "$what added to the queue")
    }

    /** What's playing and what comes after it, in the order it'll be heard. */
    fun lines(most: Int = 300): List<Line> {
        val c = _player.value ?: return emptyList()
        val t = c.currentTimeline
        if (t.isEmpty) return emptyList()
        val out = ArrayList<Line>()
        val seen = HashMap<String, Int>()
        val window = Timeline.Window()
        var i = c.currentMediaItemIndex
        while (i != C.INDEX_UNSET && out.size < most) {
            val m = t.getWindow(i, window).mediaItem
            val n = seen.merge(m.mediaId, 1, Int::plus)
            out += Line(i, "${m.mediaId}#$n", m.mediaMetadata.title?.toString().orEmpty(), m.mediaMetadata.artist?.toString().orEmpty(), m.mediaMetadata.artworkUri, m.isVideo)
            i = t.getNextWindowIndex(i, Player.REPEAT_MODE_OFF, c.shuffleModeEnabled)
        }
        return out
    }

    fun jump(index: Int) = use { it.seekToDefaultPosition(index); it.play() }
    fun move(from: Int, to: Int) = use { it.moveMediaItem(from, to) }
    fun remove(index: Int) = use { it.removeMediaItem(index) }
    fun clearNext() = use { it.removeMediaItems(it.currentMediaItemIndex + 1, it.mediaItemCount) }

    /** Picks up where things were left the last time, without starting to play. */
    suspend fun offerLastWhenReady() {
        Fireside.awaitReady()
        val last = Fireside.settings.value.last
        if (closed || last.isEmpty() || runCatching { Lineup.track(last.substringAfter('|'), io.github.webhookstudios.fireside.core.Library.ready()) }.getOrNull() == null) return
        val item = MediaItem.Builder().setMediaId(last).setRequestMetadata(MediaItem.RequestMetadata.Builder().setExtras(bundleOf(PlaybackService.RESUME to true)).build()).build()
        withContext(Dispatchers.Main) {
            // Something chosen in the meantime wins.
            use { if (it.mediaItemCount == 0) it.setMediaItem(item) }
        }
    }
}

@Composable
fun rememberNow(): State<Now> = PlayerLink.now.collectAsStateWithLifecycle()

/** Where playback is, in milliseconds, updated while it plays. */
@Composable
fun rememberPosition(): State<Long> {
    val now by rememberNow()
    val at = remember { mutableLongStateOf(PlayerLink.position()) }
    LaunchedEffect(now.media, now.playing, now.duration) {
        while (true) {
            at.longValue = PlayerLink.position()
            delay(250)
        }
    }
    return at
}
