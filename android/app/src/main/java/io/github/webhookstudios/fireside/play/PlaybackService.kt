package io.github.webhookstudios.fireside.play

import android.app.PendingIntent
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.net.Uri
import android.os.Bundle
import android.os.Process
import android.os.SystemClock
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.source.ShuffleOrder.DefaultShuffleOrder
import androidx.media3.session.CommandButton
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaSession
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionError
import androidx.media3.session.SessionResult
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import io.github.webhookstudios.fireside.BuildConfig
import io.github.webhookstudios.fireside.R
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.FiresideError
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Track
import io.github.webhookstudios.fireside.core.text
import io.github.webhookstudios.fireside.ui.MainActivity
import io.github.webhookstudios.fireside.ui.VideoActivity
import java.util.Locale
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.guava.future
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/**
 * Plays videos, music and channels, whether or not Fireside is on screen, and answers everything
 * that can control it: the app, the lock screen, headphones, watches, voice and Android Auto.
 */
class PlaybackService : MediaLibraryService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private lateinit var exo: ExoPlayer
    private lateinit var player: FirePlayer
    private lateinit var session: MediaLibrarySession
    private val sound = Sound()

    /** What was last seen playing, by its id. */
    private var noted = ""
    private var length = 0L
    private var fresh = false
    private var spread = false
    private var skipped = 0
    private var retries = 0
    private var retry: Job? = null
    private var pausedAt = 0L
    private lateinit var network: ConnectivityManager
    private val online = MutableStateFlow(false)
    private val watchNetwork = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(n: Network) {
            online.value = true
        }

        override fun onLost(n: Network) {
            online.value = false
        }
    }
    private var sleep: Job? = null
    private var sleepAtEnd = false
    private var sleepUntil = 0L
    private lateinit var renderers: Renderers
    /** The TV or speaker that's playing in the phone's place, if any. */
    private var far: Cast? = null
    private val place get() = far?.position() ?: exo.currentPosition
    private val searches = mutableMapOf<String, List<MediaItem>>()

    override fun onCreate() {
        super.onCreate()
        network = getSystemService(ConnectivityManager::class.java)
        online.value = network.activeNetwork != null
        network.registerDefaultNetworkCallback(watchNetwork)
        val http = DefaultHttpDataSource.Factory()
            .setUserAgent(USER_AGENT)
            .setAllowCrossProtocolRedirects(true)
            .setConnectTimeoutMs(15_000)
            .setReadTimeoutMs(20_000)
        renderers = Renderers(this)
        exo = ExoPlayer.Builder(this, renderers)
            .setMediaSourceFactory(DefaultMediaSourceFactory(Sources(DefaultDataSource.Factory(this, http))))
            .setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(), true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
        exo.addListener(Watcher())
        player = FirePlayer(exo)
        player.onStop = { comeBack(play = false, quietly = true) }
        session = MediaLibrarySession.Builder(this, player, Answers()).setSessionActivity(opens(video = false)).build()
        setMediaNotificationProvider(DefaultMediaNotificationProvider(this).apply { setSmallIcon(R.drawable.ic_fireside) })
        buttons()
        subtitles()

        scope.launch {
            while (true) {
                delay(5000)
                if (player.isPlaying) keepPlace()
            }
        }
        scope.launch {
            Fireside.settings.drop(1).collect {
                player.refresh()
                sound.apply()
                subtitles()
                pauseAtEnd()
                buttons()
            }
        }
        scope.launch {
            Library.shelf.drop(1).collect {
                CarLibrary.TABS.forEach { tab -> session.connectedControllers.forEach { c -> session.notifyChildrenChanged(c, tab, Int.MAX_VALUE, null) } }
            }
        }
    }

    /** What tapping the notification opens. */
    private fun opens(video: Boolean): PendingIntent {
        val intent = if (video) Intent(this, VideoActivity::class.java) else Intent(this, MainActivity::class.java).putExtra(MainActivity.PLAYING, true)
        return PendingIntent.getActivity(this, if (video) 1 else 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session

    /** Swiped away from recent apps: keep playing if it is playing, otherwise go. */
    override fun onTaskRemoved(rootIntent: Intent?) {
        if (!player.playWhenReady || exo.mediaItemCount == 0) {
            keepPlace()
            stopSelf()
        }
    }

    override fun onDestroy() {
        network.unregisterNetworkCallback(watchNetwork)
        keepPlace()
        far?.end()
        scope.cancel()
        session.release()
        player.release()
        sound.release()
        super.onDestroy()
    }

    // ---- playing ---------------------------------------------------------------------------

    /** Songs start over each time; a video, or a recording longer than most songs, is picked up where it was left. */
    private fun worthKeeping(video: Boolean, duration: Long) = video || duration > LONG

    private suspend fun ready(id: String, resume: Boolean = false, picture: Boolean = true): MediaSession.MediaItemsWithStartPosition {
        val picked = Lineup.of(id)
        val first = picked.tracks[picked.index]
        val set = Fireside.settings.value
        val at = when {
            first.live -> C.TIME_UNSET
            resume && set.last.substringAfter('|') == first.loc && set.last_at > 0 -> (set.last_at * 1000).toLong()
            worthKeeping(first.video, first.duration) -> (Fireside.get<Double>("position", "loc" to first.loc) * 1000).toLong()
            else -> 0
        }
        val beside = if (set.sub_auto) withContext(Dispatchers.IO) { Subtitles.beside(this@PlaybackService, first) } else emptyList()
        keepPlace()
        fresh = true
        noted = ""
        spread = true
        if (picked.shuffle) exo.shuffleModeEnabled = true
        else if (first.video || id.endsWith("|")) exo.shuffleModeEnabled = false
        // Shuffle left on from before: the chosen song still comes first, with all the others after it.
        spread = exo.shuffleModeEnabled
        exo.repeatMode = if (first.video) Player.REPEAT_MODE_OFF else repeatMode(set.repeat)
        showPicture(picture)
        val items = picked.tracks.mapIndexed { i, t -> Items.track(t, picked.from).let { if (i == picked.index && beside.isNotEmpty()) it.buildUpon().setSubtitleConfigurations(beside).build() else it } }
        return MediaSession.MediaItemsWithStartPosition(items, picked.index, at)
    }

    private fun repeatMode(name: String) = when (name) {
        "one" -> Player.REPEAT_MODE_ONE
        "all" -> Player.REPEAT_MODE_ALL
        else -> Player.REPEAT_MODE_OFF
    }

    /** With the picture off, a video costs no more battery than a song. */
    private fun showPicture(on: Boolean) {
        exo.trackSelectionParameters = exo.trackSelectionParameters.buildUpon().setTrackTypeDisabled(C.TRACK_TYPE_VIDEO, !on).build()
    }

    /** Subtitles inside a video show by themselves when they're in the phone's language, unless that's turned off. */
    private fun subtitles() {
        val on = Fireside.settings.value.sub_auto
        val new = exo.trackSelectionParameters.buildUpon()
            .setPreferredTextLanguage(if (on) Locale.getDefault().language else null)
            .setIgnoredTextSelectionFlags(if (on) 0 else C.SELECTION_FLAG_DEFAULT or C.SELECTION_FLAG_AUTOSELECT)
            .build()
        if (new != exo.trackSelectionParameters) exo.trackSelectionParameters = new
    }

    /** The song in hand first, then the rest in any order, so shuffling never leaves some out. */
    private fun reshuffle() {
        val n = exo.mediaItemCount
        if (n < 2) return
        val now = exo.currentMediaItemIndex
        exo.setShuffleOrder(DefaultShuffleOrder((listOf(now) + (0 until n).filter { it != now }.shuffled()).toIntArray(), System.nanoTime()))
    }

    private fun pauseAtEnd() {
        exo.pauseAtEndOfMediaItems = sleepAtEnd || (exo.currentMediaItem?.isVideo == true && !Fireside.settings.value.autoplay_next)
    }

    private fun keepPlace(item: MediaItem? = exo.currentMediaItem, at: Long = place, of: Long = length) {
        if (item == null || item.isLive || noted != item.mediaId || (item == exo.currentMediaItem && exo.isCurrentMediaItemLive)) return
        val keep = worthKeeping(item.isVideo, of)
        Fireside.scope.launch {
            runCatching {
                if (keep && of > 0) Fireside.ask("place", "loc" to item.loc, "pos" to at / 1000.0, "dur" to of / 1000.0)
                Fireside.note(item.mediaId, at / 1000.0)
            }
        }
    }

    private inner class Watcher : Player.Listener {
        override fun onEvents(p: Player, events: Player.Events) {
            if (far == null && p.duration > 0) length = p.duration
        }

        override fun onAudioSessionIdChanged(id: Int) = sound.attach(id)

        override fun onTimelineChanged(timeline: Timeline, reason: Int) {
            if (reason == Player.TIMELINE_CHANGE_REASON_PLAYLIST_CHANGED && spread && !timeline.isEmpty) {
                spread = false
                reshuffle()
            }
        }

        override fun onShuffleModeEnabledChanged(on: Boolean) {
            if (on && !spread) reshuffle()
            buttons()
        }

        override fun onRepeatModeChanged(mode: Int) {
            buttons()
            // A video on repeat is for now; music on repeat is remembered.
            if (exo.currentMediaItem?.isVideo != false) return
            val name = when (mode) {
                Player.REPEAT_MODE_ONE -> "one"
                Player.REPEAT_MODE_ALL -> "all"
                else -> "off"
            }
            if (name != Fireside.settings.value.repeat) scope.launch { runCatching { Fireside.set("repeat" to name) } }
        }

        override fun onPositionDiscontinuity(old: Player.PositionInfo, new: Player.PositionInfo, reason: Int) {
            if (old.mediaItemIndex == new.mediaItemIndex && old.mediaItem?.mediaId == new.mediaItem?.mediaId) return
            val was = old.mediaItem ?: return
            keepPlace(was, if (reason == Player.DISCONTINUITY_REASON_AUTO_TRANSITION) length else old.positionMs, length)
            Fireside.changed()
        }

        override fun onMediaItemTransition(item: MediaItem?, reason: Int) {
            if (item == null) return comeBack(play = false, quietly = true)
            if (reason == Player.MEDIA_ITEM_TRANSITION_REASON_PLAYLIST_CHANGED && item.mediaId == noted) return
            shiftSubtitles(0)
            stopRetrying()
            length = 0
            pausedAt = 0
            exo.setPlaybackSpeed(if (item.isVideo && !item.isLive) Fireside.settings.value.speed else 1f)
            session.setSessionActivity(opens(item.isVideo))
            pauseAtEnd()
            buttons()
            if (far != null) sendOn(item, if (reason == Player.MEDIA_ITEM_TRANSITION_REASON_PLAYLIST_CHANGED) exo.currentPosition else null)
            else if (reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO || reason == Player.MEDIA_ITEM_TRANSITION_REASON_SEEK) onward(item)
        }

        override fun onIsPlayingChanged(isPlaying: Boolean) {
            if (isPlaying) {
                stopRetrying()
                skipped = 0
                begun(exo.currentMediaItem ?: return)
            } else {
                keepPlace()
                Fireside.changed()
            }
        }

        override fun onPlayWhenReadyChanged(play: Boolean, reason: Int) {
            if (reason == Player.PLAY_WHEN_READY_CHANGE_REASON_END_OF_MEDIA_ITEM) {
                if (sleepAtEnd) cancelSleep()
                keepPlace(at = length)
            }
            if (!play) {
                pausedAt = SystemClock.elapsedRealtime()
                stopRetrying()
            } else if (exo.currentMediaItem?.isLive == true && pausedAt > 0 && exo.playbackState != Player.STATE_IDLE && SystemClock.elapsedRealtime() - pausedAt > 10_000) {
                // The channel went on without us, so join it as it is now.
                exo.stop()
                exo.seekToDefaultPosition()
                exo.prepare()
            }
        }

        override fun onPlaybackStateChanged(state: Int) {
            if (state != Player.STATE_ENDED) return
            // A channel doesn't end: the line was closed, perhaps to restart.
            if (exo.currentMediaItem?.isLive == true && exo.playWhenReady) return tryAgain(noted == exo.currentMediaItem?.mediaId)
            if (sleepAtEnd) cancelSleep()
            keepPlace(at = length)
            Fireside.changed()
        }

        override fun onPlayerError(error: PlaybackException) = recover(error)
    }

    /** It's really playing now, so it goes into the history. */
    private fun begun(item: MediaItem) {
        if (noted == item.mediaId) return
        noted = item.mediaId
        // An album is one thing someone put on, not twelve.
        val tell = item.isVideo || fresh
        fresh = false
        keepPlace()
        if (tell) scope.launch { runCatching { Fireside.act("started", "loc" to item.loc, "title" to item.mediaMetadata.title) } }
    }

    /** The next in line has just come up: find its subtitles, and where it was left. */
    private fun onward(item: MediaItem) {
        if (!item.isVideo || item.isLive) return
        val index = exo.currentMediaItemIndex
        scope.launch {
            val track = runCatching { Lineup.track(item.loc) }.getOrNull() ?: return@launch
            val at = runCatching { Fireside.get<Double>("position", "loc" to item.loc) }.getOrDefault(0.0)
            val none = item.localConfiguration?.subtitleConfigurations.isNullOrEmpty()
            val beside = if (none && Fireside.settings.value.sub_auto) withContext(Dispatchers.IO) { Subtitles.beside(this@PlaybackService, track) } else emptyList()
            if (exo.currentMediaItem?.mediaId != item.mediaId || exo.currentMediaItemIndex != index) return@launch
            val here = maxOf((at * 1000).toLong(), exo.currentPosition)
            if (beside.isNotEmpty()) swap(item.buildUpon().setSubtitleConfigurations(beside).build(), here) else if (at > 0) exo.seekTo(here)
        }
    }

    /** Puts a changed version of what's playing in its place, without losing the spot. */
    private fun swap(item: MediaItem, at: Long) {
        val index = exo.currentMediaItemIndex
        noted = item.mediaId
        exo.replaceMediaItem(index, item)
        exo.seekTo(index, at)
        exo.prepare()
    }

    private fun stopRetrying() {
        retry?.cancel()
        retry = null
        retries = 0
        player.reconnecting = false
    }

    /**
     * Connections drop. What was already playing is tried again for ten minutes, and at once when
     * the phone is back online; something that never started gets one more try, so a dead channel
     * doesn't leave anyone waiting. A song that can't be played is passed over.
     */
    private fun recover(error: PlaybackException) {
        val item = exo.currentMediaItem ?: return
        val started = noted == item.mediaId
        val web = "://" in item.loc && !item.loc.startsWith("content") && !item.loc.startsWith("file")
        when {
            error.errorCode == PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW -> {
                exo.seekToDefaultPosition()
                exo.prepare()
            }
            // Plenty of channels don't say that they send a segmented stream.
            web && error.errorCode == PlaybackException.ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED && item.localConfiguration?.mimeType == null -> {
                val index = exo.currentMediaItemIndex
                exo.replaceMediaItem(index, item.buildUpon().setMimeType(MimeTypes.APPLICATION_M3U8).build())
                exo.seekToDefaultPosition(index)
                exo.prepare()
            }
            web && exo.playWhenReady && (error.errorCode in 2000..2002 || (item.isLive && started && error.errorCode in 2000..2999)) -> tryAgain(started)
            !web && !item.isVideo && exo.playWhenReady && exo.hasNextMediaItem() && skipped < 8 -> {
                skipped++
                tell("“${item.mediaMetadata.title}” couldn't be played, so it was skipped.")
                exo.seekToNextMediaItem()
                exo.prepare()
            }
            else -> stopRetrying()
        }
    }

    private fun tryAgain(started: Boolean) {
        if (if (started) retries >= 80 else retries >= 1 || !online.value) {
            stopRetrying()
            return
        }
        val id = exo.currentMediaItem?.mediaId
        retries++
        player.reconnecting = true
        retry?.cancel()
        retry = scope.launch {
            val wait = minOf(1500L * retries, 8000L)
            if (online.value) delay(wait) else withTimeoutOrNull(wait) { online.first { it } }
            if (exo.currentMediaItem?.mediaId != id) return@launch
            if (exo.playbackState == Player.STATE_ENDED || exo.currentMediaItem?.isLive == true) {
                exo.stop()
                exo.seekToDefaultPosition()
            }
            exo.prepare()
        }
    }

    // ---- sleep timer -----------------------------------------------------------------------

    private fun startSleep(minutes: Int) {
        cancelSleep()
        when {
            minutes == AT_END -> {
                sleepAtEnd = true
                pauseAtEnd()
                extras()
            }
            minutes > 0 -> {
                val until = SystemClock.elapsedRealtime() + minutes * 60_000L
                sleepUntil = until
                extras()
                sleep = scope.launch {
                    // Checked against the clock, because a phone asleep in a pocket stops counting.
                    while (SystemClock.elapsedRealtime() < until - FADE) delay(minOf(until - FADE - SystemClock.elapsedRealtime(), 5000).coerceAtLeast(1))
                    if (far != null) player.pause() else if (exo.isPlaying) {
                        for (i in 20 downTo 1) {
                            exo.volume = i / 20f
                            delay(FADE / 20)
                        }
                        exo.pause()
                    }
                    exo.volume = 1f
                    sleepUntil = 0
                    extras()
                }
            }
        }
    }

    private fun cancelSleep() {
        sleep?.cancel()
        sleep = null
        sleepAtEnd = false
        sleepUntil = 0
        exo.volume = 1f
        pauseAtEnd()
        extras()
    }

    /** What the screens want to know that a player doesn't usually tell. */
    private fun extras() = session.setSessionExtras(Bundle().apply {
        if (sleepAtEnd) putBoolean(SLEEP_END, true)
        if (sleepUntil > 0) putLong(SLEEP_AT, sleepUntil)
        if (renderers.subtitleDelay != 0L) putLong(DELAY, renderers.subtitleDelay)
        far?.let { putString(TV, it.screen.name); putString(TV_ID, it.screen.id) }
    })

    private fun shiftSubtitles(ms: Long) {
        if (renderers.subtitleDelay == ms) return
        renderers.shiftSubtitles(exo, ms.coerceIn(-600_000, 600_000))
        extras()
    }

    // ---- on a TV ---------------------------------------------------------------------------

    /** Moves what's playing to a TV or speaker, at the same spot. The phone keeps the list. */
    private fun castTo(screen: Screen) {
        val item = exo.currentMediaItem ?: return
        if (far?.screen?.id == screen.id) return
        Cast.refusal(item)?.let { return tell(it) }
        val at = if (player.playbackState == Player.STATE_ENDED) 0 else place
        keepPlace()
        stopRetrying()
        cancelFade()
        val before = far
        lateinit var cast: Cast
        cast = Cast(this, scope, screen, object : Cast.Told {
            override fun onChange() {
                if (far !== cast) return
                if (cast.duration > 0) length = cast.duration
                player.refresh()
            }

            override fun onStarted() {
                if (far === cast) exo.currentMediaItem?.let(::begun)
            }

            override fun onFinished() {
                if (far === cast) farEnded(cast)
            }

            override fun onOver(why: String?) {
                if (far === cast) comeBack(play = false, why ?: "Stopped on ${screen.name}.")
            }
        })
        cast.load(item, at)
        far = cast
        player.far = cast
        before?.end()
        // The phone falls silent, but the list and the place in it stay.
        exo.playWhenReady = false
        exo.stop()
        extras()
    }

    /** Something else came up while a TV is on: it goes there, too. */
    private fun sendOn(item: MediaItem, from: Long?) {
        val cast = far ?: return
        Cast.refusal(item)?.let { return comeBack(play = false, it) }
        cast.next(item)
        if (from != null) return cast.load(item, from)
        scope.launch {
            val again = !item.isLive && worthKeeping(item.isVideo, item.mediaMetadata.durationMs ?: 0)
            val at = if (again) runCatching { Fireside.get<Double>("position", "loc" to item.loc) }.getOrDefault(0.0) else 0.0
            if (far === cast && exo.currentMediaItem?.mediaId == item.mediaId) cast.load(item, (at * 1000).toLong())
        }
    }

    private fun farEnded(cast: Cast) {
        val item = exo.currentMediaItem ?: return
        keepPlace(at = length)
        Fireside.changed()
        when {
            exo.pauseAtEndOfMediaItems -> {
                if (sleepAtEnd) cancelSleep()
                cast.rest()
            }
            exo.repeatMode == Player.REPEAT_MODE_ONE -> cast.load(item, 0)
            exo.hasNextMediaItem() && exo.nextMediaItemIndex != exo.currentMediaItemIndex -> exo.seekToNextMediaItem()
            exo.repeatMode == Player.REPEAT_MODE_ALL -> cast.load(item, 0)
            else -> cast.rest()
        }
    }

    /** Back to the phone, at the spot the TV had reached. */
    private fun comeBack(play: Boolean, words: String? = null, quietly: Boolean = false) {
        val cast = far ?: return
        val at = cast.position()
        val over = cast.ended
        if (!over) keepPlace()
        far = null
        cast.end()
        if (!quietly) {
            if (exo.currentMediaItem?.isLive == true) exo.seekToDefaultPosition() else exo.seekTo(if (over) 0 else at)
            exo.prepare()
            exo.playWhenReady = play && !over
        }
        player.far = null
        extras()
        words?.let(::tell)
    }

    /** A sleep timer that was already turning the phone down shouldn't leave it quiet. */
    private fun cancelFade() {
        exo.volume = 1f
    }

    // ---- buttons on the lock screen and in the car ------------------------------------------

    private fun skipIcon(back: Boolean, seconds: Int) = when (seconds) {
        5 -> if (back) CommandButton.ICON_SKIP_BACK_5 else CommandButton.ICON_SKIP_FORWARD_5
        10 -> if (back) CommandButton.ICON_SKIP_BACK_10 else CommandButton.ICON_SKIP_FORWARD_10
        15 -> if (back) CommandButton.ICON_SKIP_BACK_15 else CommandButton.ICON_SKIP_FORWARD_15
        30 -> if (back) CommandButton.ICON_SKIP_BACK_30 else CommandButton.ICON_SKIP_FORWARD_30
        else -> if (back) CommandButton.ICON_SKIP_BACK else CommandButton.ICON_SKIP_FORWARD
    }

    private fun buttons() {
        val item = exo.currentMediaItem
        val skip = Fireside.settings.value.skip
        val list = when {
            // Channels go to the next and previous one, which is what the plain buttons do.
            item == null || item.isLive -> emptyList()
            item.isVideo -> listOf(
                CommandButton.Builder(skipIcon(true, skip)).setDisplayName("Back $skip seconds").setPlayerCommand(Player.COMMAND_SEEK_BACK).setSlots(CommandButton.SLOT_BACK).build(),
                CommandButton.Builder(skipIcon(false, skip)).setDisplayName("Forward $skip seconds").setPlayerCommand(Player.COMMAND_SEEK_FORWARD).setSlots(CommandButton.SLOT_FORWARD).build(),
            )
            else -> listOf(
                CommandButton.Builder(if (exo.shuffleModeEnabled) CommandButton.ICON_SHUFFLE_ON else CommandButton.ICON_SHUFFLE_OFF)
                    .setDisplayName(if (exo.shuffleModeEnabled) "Turn shuffle off" else "Shuffle").setSessionCommand(SessionCommand(SHUFFLE, Bundle.EMPTY)).setSlots(CommandButton.SLOT_OVERFLOW).build(),
                CommandButton.Builder(when (exo.repeatMode) { Player.REPEAT_MODE_ONE -> CommandButton.ICON_REPEAT_ONE; Player.REPEAT_MODE_ALL -> CommandButton.ICON_REPEAT_ALL; else -> CommandButton.ICON_REPEAT_OFF })
                    .setDisplayName(when (exo.repeatMode) { Player.REPEAT_MODE_ONE -> "Turn repeat off"; Player.REPEAT_MODE_ALL -> "Repeat this song"; else -> "Repeat all" })
                    .setSessionCommand(SessionCommand(REPEAT, Bundle.EMPTY)).setSlots(CommandButton.SLOT_OVERFLOW).build(),
            )
        }
        session.setMediaButtonPreferences(list)
    }

    private fun setSpeed(speed: Float) {
        exo.setPlaybackSpeed(speed)
        if (exo.currentMediaItem?.isVideo == true) scope.launch { runCatching { Fireside.set("speed" to speed) } }
    }

    private fun addSubtitles(uri: Uri) {
        val item = exo.currentMediaItem ?: return
        val at = exo.currentPosition
        scope.launch {
            val c = withContext(Dispatchers.IO) { runCatching { Subtitles.picked(this@PlaybackService, uri) }.getOrNull() }
                ?: return@launch tell("Fireside reads .srt, .vtt, .ass and .ttml subtitle files.")
            exo.trackSelectionParameters = exo.trackSelectionParameters.buildUpon().setTrackTypeDisabled(C.TRACK_TYPE_TEXT, false).clearOverridesOfType(C.TRACK_TYPE_TEXT).build()
            // Without the "first" mark, the others don't compete with the one just picked.
            val others = item.localConfiguration?.subtitleConfigurations.orEmpty().filter { it.id != c.id }.map { it.buildUpon().setSelectionFlags(0).build() }
            swap(item.buildUpon().setSubtitleConfigurations(listOf(c) + others).build(), at)
        }
    }

    /** A line for whoever is looking at the app. */
    private fun tell(words: String) = session.sendError(SessionError(SessionError.ERROR_UNKNOWN, words))

    // ---- answering the app, the car and the rest ----------------------------------------------

    private inner class Answers : MediaLibrarySession.Callback {
        /** Anyone may press play or pause, but only the phone's own parts and cars see the lists. */
        private fun mayBrowse(c: MediaSession.ControllerInfo) = c.isTrusted || c.uid == Process.myUid() || c.packageName in BROWSERS

        override fun onConnect(s: MediaSession, c: MediaSession.ControllerInfo): MediaSession.ConnectionResult {
            val commands = MediaSession.ConnectionResult.DEFAULT_SESSION_AND_LIBRARY_COMMANDS.buildUpon()
            (if (c.uid == Process.myUid()) OWN + PUBLIC else PUBLIC).forEach { commands.add(SessionCommand(it, Bundle.EMPTY)) }
            return MediaSession.ConnectionResult.AcceptedResultBuilder(s).setAvailableSessionCommands(commands.build()).build()
        }

        override fun onCustomCommand(s: MediaSession, c: MediaSession.ControllerInfo, command: SessionCommand, args: Bundle): ListenableFuture<SessionResult> {
            when (command.customAction) {
                SHUFFLE -> exo.shuffleModeEnabled = !exo.shuffleModeEnabled
                REPEAT -> exo.repeatMode = when (exo.repeatMode) {
                    Player.REPEAT_MODE_OFF -> Player.REPEAT_MODE_ALL
                    Player.REPEAT_MODE_ALL -> Player.REPEAT_MODE_ONE
                    else -> Player.REPEAT_MODE_OFF
                }
                SPEED -> setSpeed(args.getFloat(VALUE, 1f))
                SLEEP -> startSleep(args.getInt(VALUE))
                PICTURE -> showPicture(args.getBoolean(VALUE))
                SUBTITLES -> args.getString(VALUE)?.let { addSubtitles(Uri.parse(it)) }
                DELAY -> shiftSubtitles(args.getLong(VALUE))
                TV -> args.getString(TV_ID)?.let { castTo(Screen(it, args.getString(VALUE).orEmpty(), "")) } ?: comeBack(play = player.playWhenReady)
            }
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
        }

        private var telling: Job? = null

        /**
         * The library shows a car the words and takes them away again at once, and a busy phone can
         * miss them altogether. So they're repeated for the car; the app skips the repeats.
         */
        private fun insist(s: MediaSession, words: String) {
            s.sendError(SessionError(SessionError.ERROR_BAD_VALUE, words))
            telling = scope.launch {
                for (wait in longArrayOf(300, 700, 1500)) {
                    delay(wait)
                    s.sendError(SessionError(SessionError.ERROR_BAD_VALUE, words, Bundle().apply { putBoolean(AGAIN, true) }))
                }
            }
        }

        override fun onSetMediaItems(
            s: MediaSession, c: MediaSession.ControllerInfo, items: List<MediaItem>, index: Int, position: Long,
        ): ListenableFuture<MediaSession.MediaItemsWithStartPosition> = scope.future {
            telling?.cancel()
            val asked = items.getOrNull(index.coerceAtLeast(0)) ?: items.first()
            val words = asked.requestMetadata.searchQuery
            try {
                val spoken = words != null || asked.mediaId.isEmpty()
                val id = if (spoken) Lineup.voice(words.orEmpty()) else asked.mediaId
                ready(id, resume = (spoken && words.isNullOrBlank()) || asked.requestMetadata.extras?.getBoolean(RESUME) == true, picture = asked.requestMetadata.extras?.getBoolean(SOUND) != true)
            } catch (e: FiresideError) {
                // Say so on the car's screen or in the app, instead of silence.
                insist(s, e.message.orEmpty())
                throw e
            }
        }

        /** "Play next" and "Add to queue". */
        override fun onAddMediaItems(s: MediaSession, c: MediaSession.ControllerInfo, items: List<MediaItem>): ListenableFuture<List<MediaItem>> = scope.future {
            items.flatMap { asked ->
                val picked = Lineup.of(asked.mediaId)
                (if (asked.loc.isEmpty()) picked.tracks else listOf<Track>(picked.tracks[picked.index])).map { Items.track(it, picked.from) }
            }
        }

        override fun onPlaybackResumption(s: MediaSession, c: MediaSession.ControllerInfo, isForPlayback: Boolean) = scope.future {
            Fireside.awaitReady()
            ready(Fireside.settings.value.last.ifEmpty { throw FiresideError("There's nothing to pick up yet.") }, resume = true)
        }

        override fun onGetLibraryRoot(s: MediaLibrarySession, c: MediaSession.ControllerInfo, params: LibraryParams?): ListenableFuture<LibraryResult<MediaItem>> =
            scope.future {
                if (!mayBrowse(c)) return@future LibraryResult.ofError(SessionError.ERROR_PERMISSION_DENIED)
                LibraryResult.ofItem(CarLibrary.root(recent = params?.isRecent == true), params)
            }

        override fun onGetItem(s: MediaLibrarySession, c: MediaSession.ControllerInfo, id: String): ListenableFuture<LibraryResult<MediaItem>> = scope.future {
            val item = if (mayBrowse(c)) runCatching { CarLibrary.item(id) }.getOrNull() else null
            if (item == null) LibraryResult.ofError(SessionError.ERROR_BAD_VALUE) else LibraryResult.ofItem(item, null)
        }

        override fun onGetChildren(
            s: MediaLibrarySession, c: MediaSession.ControllerInfo, id: String, page: Int, size: Int, params: LibraryParams?,
        ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = scope.future {
            if (!mayBrowse(c)) return@future LibraryResult.ofError(SessionError.ERROR_PERMISSION_DENIED)
            val all = runCatching { CarLibrary.children(id) }.getOrElse { return@future LibraryResult.ofError(SessionError.ERROR_IO) }
                ?: return@future LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
            LibraryResult.ofItemList(paged(all, page, size), params)
        }

        override fun onSearch(
            s: MediaLibrarySession, c: MediaSession.ControllerInfo, query: String, params: LibraryParams?,
        ): ListenableFuture<LibraryResult<Void>> {
            if (mayBrowse(c)) {
                scope.launch {
                    val found = runCatching { CarLibrary.search(query) }.getOrDefault(emptyList())
                    if (searches.size > 10) searches.clear()
                    searches[query] = found
                    s.notifySearchResultChanged(c, query, found.size, params)
                }
            }
            return Futures.immediateFuture(LibraryResult.ofVoid())
        }

        override fun onGetSearchResult(
            s: MediaLibrarySession, c: MediaSession.ControllerInfo, query: String, page: Int, size: Int, params: LibraryParams?,
        ): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = scope.future {
            if (!mayBrowse(c)) return@future LibraryResult.ofError(SessionError.ERROR_PERMISSION_DENIED)
            val found = searches[query] ?: CarLibrary.search(query).also { searches[query] = it }
            LibraryResult.ofItemList(paged(found, page, size), params)
        }

        private fun paged(all: List<MediaItem>, page: Int, size: Int): List<MediaItem> {
            val from = page.toLong() * size
            return if (from >= all.size) emptyList() else all.subList(from.toInt(), minOf(from + size, all.size.toLong()).toInt())
        }
    }

    companion object {
        const val USER_AGENT = "Fireside/${BuildConfig.VERSION_NAME} (Android; +https://github.com/webhookstudios/fireside)"
        const val SHUFFLE = "fireside.shuffle"
        const val REPEAT = "fireside.repeat"
        const val SPEED = "fireside.speed"
        const val SLEEP = "fireside.sleep"
        const val PICTURE = "fireside.picture"
        const val SUBTITLES = "fireside.subtitles"
        const val DELAY = "fireside.delay"
        const val TV = "fireside.tv"
        const val TV_ID = "fireside.tv.id"
        const val RESUME = "resume"
        const val SOUND = "sound"
        const val VALUE = "value"
        const val AGAIN = "again"
        const val AT_END = -1
        const val SLEEP_AT = "sleep_at"
        const val SLEEP_END = "sleep_end"
        private const val FADE = 10_000L
        private const val LONG = 20 * 60_000L
        private val PUBLIC = listOf(SHUFFLE, REPEAT)
        private val OWN = listOf(SPEED, SLEEP, PICTURE, SUBTITLES, DELAY, TV)
        val SPEEDS = listOf(0.75f, 1f, 1.25f, 1.5f, 2f)

        fun speedName(x: Float) = (if (x % 1f == 0f) "%.0f" else "%.2f").format(x).let { if ('.' in it) it.trimEnd('0') else it } + "×"

        val BROWSERS = setOf(
            "com.google.android.projection.gearhead", // Android Auto
            "com.google.android.googlequicksearchbox", // the assistant
            "com.google.android.carassistant",
            "com.google.android.apps.bard",
            "com.google.android.wearable.app", "com.google.android.apps.wear.companion",
            "com.android.car.media", "com.android.car.carlauncher", // cars with Android built in
            "com.google.android.apps.automotive.templates.host",
            "com.android.bluetooth", "com.android.systemui",
        )
    }
}
