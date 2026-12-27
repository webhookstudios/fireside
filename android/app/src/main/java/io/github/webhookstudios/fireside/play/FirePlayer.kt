package io.github.webhookstudios.fireside.play

import androidx.media3.common.C
import androidx.media3.common.DeviceInfo
import androidx.media3.common.ForwardingSimpleBasePlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.Timeline
import androidx.media3.common.Tracks
import androidx.media3.exoplayer.source.ForwardingTimeline
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import io.github.webhookstudios.fireside.core.Fireside

/**
 * The player as the rest of the phone and the car see it, with skip lengths from Settings. While
 * something plays on a TV, the phone's own player keeps the list and stays silent, and the
 * playing, pausing and seeking here are the TV's.
 */
class FirePlayer(private val inner: Player) : ForwardingSimpleBasePlayer(inner) {
    /** The connection dropped and it's being tried again. Everything outside sees it as loading. */
    var reconnecting = false
        set(value) {
            if (field == value) return
            field = value
            invalidateState()
        }

    /** The TV that's playing, if any. */
    var far: Cast? = null
        set(value) {
            field = value
            invalidateState()
        }

    /** Someone closed the player while a TV was on. */
    var onStop: () -> Unit = {}

    /** Settings or the TV changed: tell listeners. */
    fun refresh() = invalidateState()

    override fun getState(): State {
        val s = super.getState()
        val skip = Fireside.settings.value.skip * 1000L
        val out = s.buildUpon().setSeekBackIncrementMs(skip).setSeekForwardIncrementMs(skip)
        far?.let { if (!s.timeline.isEmpty) return elsewhere(s, out, it) }
        if (reconnecting) out.setPlayerError(null).setPlaybackState(Player.STATE_BUFFERING)
        else s.playerError?.let { error ->
            // Paused after trouble: pressing play tries again, so there's nothing to report.
            if (!s.playWhenReady) out.setPlayerError(null)
            else out.setPlayerError(PlaybackException(trouble(error.errorCode), error, error.errorCode))
        }
        return out.build()
    }

    private fun elsewhere(s: State, out: State.Builder, tv: Cast): State {
        val item = inner.currentMediaItem
        val live = item?.isLive == true
        val on = "on ${tv.screen.name}"
        val by = s.currentMetadata?.artist?.takeIf { item?.isVideo != true && it.isNotEmpty() }
        val about = (s.currentMetadata ?: inner.mediaMetadata).buildUpon().setArtist(if (by == null) on.replaceFirstChar { it.uppercase() } else "$by, $on").build()
        val may = s.availableCommands.buildUpon().remove(Player.COMMAND_SET_SPEED_AND_PITCH)
        for (c in intArrayOf(Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM, Player.COMMAND_SEEK_BACK, Player.COMMAND_SEEK_FORWARD)) if (live) may.remove(c) else may.add(c)
        tv.volume?.let {
            may.addAll(Player.COMMAND_GET_DEVICE_VOLUME, Player.COMMAND_SET_DEVICE_VOLUME_WITH_FLAGS, Player.COMMAND_ADJUST_DEVICE_VOLUME_WITH_FLAGS)
            out.setDeviceInfo(DeviceInfo.Builder(DeviceInfo.PLAYBACK_TYPE_REMOTE).setMaxVolume(100).build()).setDeviceVolume(it).setIsDeviceMuted(it == 0)
        }
        val place = tv.position()
        return out
            .setAvailableCommands(may.build())
            .setPlaylist(Lasting(s.timeline, inner.currentMediaItemIndex, tv.duration), Tracks.EMPTY, about)
            .setPlayerError(null)
            .setPlaybackState(if (tv.ended) Player.STATE_ENDED else if (tv.loading) Player.STATE_BUFFERING else Player.STATE_READY)
            .setPlayWhenReady(tv.wants, Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
            .setPlaybackSuppressionReason(Player.PLAYBACK_SUPPRESSION_REASON_NONE)
            .setPlaybackParameters(PlaybackParameters.DEFAULT)
            .setIsLoading(false)
            .setContentPositionMs(if (tv.playing) PositionSupplier.getExtrapolating(place, 1f) else PositionSupplier.getConstant(place))
            .setContentBufferedPositionMs(PositionSupplier.getConstant(place))
            .setTotalBufferedDurationMs(PositionSupplier.ZERO)
            .build()
    }

    /** The list, with the length the TV found for what it's playing. */
    private class Lasting(list: Timeline, private val index: Int, private val ms: Long) : ForwardingTimeline(list) {
        override fun getWindow(i: Int, window: Window, projection: Long): Window = super.getWindow(i, window, projection).also {
            if (i == index && ms > 0) {
                it.durationUs = ms * 1000
                it.isSeekable = true
            }
        }
    }

    private val done: ListenableFuture<*> get() = Futures.immediateVoidFuture()

    override fun handleSetPlayWhenReady(play: Boolean): ListenableFuture<*> {
        val tv = far ?: return super.handleSetPlayWhenReady(play)
        if (play && tv.ended) inner.currentMediaItem?.let { tv.load(it, 0) } else tv.play(play)
        return done
    }

    override fun handlePrepare(): ListenableFuture<*> = if (far != null) done else super.handlePrepare()

    override fun handleStop(): ListenableFuture<*> {
        if (far != null) onStop()
        return super.handleStop()
    }

    override fun handleSeek(index: Int, position: Long, command: Int): ListenableFuture<*> {
        val tv = far
        if (tv == null || (index != C.INDEX_UNSET && index != inner.currentMediaItemIndex)) return super.handleSeek(index, position, command)
        val to = if (position == C.TIME_UNSET) 0 else position
        val item: MediaItem? = inner.currentMediaItem
        if (tv.ended && item != null) tv.load(item, to) else if (item?.isLive != true) tv.seek(to)
        return done
    }

    override fun handleSetPlaybackParameters(p: PlaybackParameters): ListenableFuture<*> = if (far != null) done else super.handleSetPlaybackParameters(p)

    override fun handleSetDeviceVolume(volume: Int, flags: Int): ListenableFuture<*> = far?.let { it.loud(volume); done } ?: super.handleSetDeviceVolume(volume, flags)
    override fun handleIncreaseDeviceVolume(flags: Int): ListenableFuture<*> = far?.let { it.loud((it.volume ?: 0) + STEP); done } ?: super.handleIncreaseDeviceVolume(flags)
    override fun handleDecreaseDeviceVolume(flags: Int): ListenableFuture<*> = far?.let { it.loud((it.volume ?: 0) - STEP); done } ?: super.handleDecreaseDeviceVolume(flags)
    override fun handleSetDeviceMuted(muted: Boolean, flags: Int): ListenableFuture<*> = far?.let { it.loud(if (muted) 0 else STEP); done } ?: super.handleSetDeviceMuted(muted, flags)

    private companion object {
        const val STEP = 4
    }
}
