package io.github.webhookstudios.fireside.play

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.PowerManager
import android.os.SystemClock
import androidx.media3.common.MediaItem
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.text
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

/** A TV or speaker on the network. */
@Serializable
data class Screen(val id: String, val name: String, val about: String)

/** The TVs and speakers around, looked for only while someone is choosing one. */
object Screens {
    val found = MutableStateFlow<List<Screen>>(emptyList())
    val looking = MutableStateFlow(false)

    /** Takes a few seconds. */
    suspend fun look(context: Context) {
        if (!looking.compareAndSet(expect = false, update = true)) return
        // Phones ignore what's said to everyone on the Wi-Fi unless an app is listening for it.
        val ear = context.applicationContext.getSystemService(WifiManager::class.java)?.createMulticastLock("fireside:find")
        try {
            runCatching { ear?.acquire() }
            found.value = Fireside.get("cast_find")
        } finally {
            runCatching { ear?.release() }
            looking.value = false
        }
    }

    fun onWifi(context: Context): Boolean {
        val all = context.getSystemService(ConnectivityManager::class.java)
        return all.allNetworks.any { n -> all.getNetworkCapabilities(n)?.let { it.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || it.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET) } == true }
    }
}

/**
 * What's playing on a TV. The phone hands over the file and keeps track; the TV does the playing.
 * [FirePlayer] shows this in place of the phone's own playing, so the lock screen, the buttons
 * and every screen work as they always do.
 */
class Cast(context: Context, private val scope: CoroutineScope, val screen: Screen, private val told: Told) {
    interface Told {
        /** Anything the buttons and the seek bar show is different now. */
        fun onChange()
        fun onStarted()
        fun onFinished()
        /** It's over, for the reason given or because someone stopped it at the TV. */
        fun onOver(why: String?)
    }

    var wants = false
        private set
    var loading = false
        private set
    /** Played through, with nothing after it. */
    var ended = false
        private set
    var duration = 0L
        private set
    /** 0 to 100, or null when this TV can't say. */
    var volume: Int? = null
        private set
    val playing get() = wants && !loading && !ended

    private var at = 0L
    private var since = 0L
    private var live = false
    /** Until when the TV's reports may still be about the time before the last button. */
    private var settling = 0L
    private var over = false
    /** Stopped at the TV, though it may only be between two files. */
    private var still = false
    private var watch: Job? = null
    private var stopping: Job? = null
    private val say = Channel<suspend () -> Unit>(Channel.UNLIMITED)
    private val now get() = SystemClock.elapsedRealtime()

    // The phone hands out the file, so it can't nod off with the screen.
    private val awake = context.getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "fireside:cast").apply { setReferenceCounted(false) }
    @Suppress("DEPRECATION") // Its replacement only works with the screen on.
    private val wifi = context.applicationContext.getSystemService(WifiManager::class.java)?.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "fireside:cast")?.apply { setReferenceCounted(false) }

    init {
        scope.launch {
            val number = runCatching { Fireside.ask("cast_start", "id" to screen.id).jsonPrimitive.longOrNull }.getOrElse { return@launch finish(it.message) }
            if (over) {
                Fireside.ask("cast_stop")
                return@launch
            }
            launch { for (one in say) runCatching { one() } }
            launch {
                volume = runCatching { Fireside.get<Int?>("cast_volume_now", "id" to screen.id) }.getOrNull()
                told.onChange()
            }
            while (!over) {
                val news = Fireside.ask("cast_wait", "number" to number)
                if (news is JsonNull) break
                Fireside.json.decodeFromJsonElement<List<News>>(news).forEach(::hear)
            }
        }
    }

    @Serializable
    private class News(val what: String, val at: Double = 0.0, val of: Double = 0.0, val why: String = "")

    fun position() = when {
        ended -> duration
        !playing || still -> at
        else -> (at + now - since).let { if (duration > 0) it.coerceAtMost(duration) else it }
    }

    private fun place(ms: Long) {
        still = false
        at = ms.coerceAtLeast(0)
        since = now
    }

    /** Shows [item] as on its way, before it's known where in it to begin. */
    fun next(item: MediaItem) {
        loading = true
        wants = true
        ended = false
        live = item.isLive
        duration = item.mediaMetadata.durationMs ?: 0
        place(0)
        stopping?.cancel()
        watch?.cancel()
        told.onChange()
    }

    fun load(item: MediaItem, from: Long) {
        next(item)
        place(from)
        settling = 0
        runCatching { awake.acquire(LONGEST) }
        runCatching { wifi?.acquire() }
        say.trySend { Fireside.ask("cast_load", "loc" to item.loc, "title" to item.mediaMetadata.title, "at" to from / 1000.0, "live" to item.isLive) }
        watch = scope.launch {
            delay(PATIENCE)
            finish("${screen.name} didn't start playing. It may not know this kind of file.")
        }
        told.onChange()
    }

    fun play(on: Boolean) {
        if (on == wants && !ended) return
        place(position())
        wants = on
        settling = now + SETTLE
        say.trySend { Fireside.ask(if (on) "cast_play" else "cast_pause") }
        told.onChange()
    }

    fun seek(to: Long) {
        place(if (duration > 0) to.coerceAtMost(duration) else to)
        settling = now + SETTLE
        say.trySend { Fireside.ask("cast_seek", "at" to to / 1000.0) }
        told.onChange()
    }

    fun loud(level: Int) {
        if (volume == null) return
        val to = level.coerceIn(0, 100)
        volume = to
        say.trySend { Fireside.ask("cast_volume", "level" to to / 100.0) }
        told.onChange()
    }

    fun end() {
        if (over) return
        over = true
        listOf(watch, stopping).forEach { it?.cancel() }
        say.close()
        runCatching { awake.release() }
        runCatching { wifi?.release() }
        Fireside.scope.launch { runCatching { Fireside.ask("cast_stop") } }
    }

    /** Nothing comes after this one, so it stays at its end. */
    fun rest() {
        ended = true
        wants = false
        runCatching { awake.release() }
        runCatching { wifi?.release() }
        told.onChange()
    }

    private fun finish(why: String?) {
        if (!over) told.onOver(why)
    }

    private fun hear(news: News) {
        if (over || ended) return
        when (news.what) {
            "failed" -> return finish(news.why)
            "finished" -> {
                stopping?.cancel()
                return told.onFinished()
            }
            "stopped" -> {
                // At the end of a file "finished" is right behind it; otherwise someone turned it off at the TV.
                if (stopping?.isActive != true) {
                    place(position())
                    still = true
                    stopping = scope.launch {
                        delay(3000)
                        finish(null)
                    }
                }
                return
            }
        }
        stopping?.cancel()
        if (still) place(position())
        if (news.of > 0 && !live) duration = (news.of * 1000).toLong()
        val settled = now > settling
        when (news.what) {
            "playing" -> {
                watch?.cancel()
                val first = loading
                loading = false
                if (first) told.onStarted()
                if (settled) wants = true
            }
            // Paused with the TV's own remote.
            "paused" -> if (settled && !loading) wants = false
        }
        // TVs tell the time in whole seconds, so small differences are only rounding.
        val there = (news.at * 1000).toLong()
        if (there > 0 && settled && kotlin.math.abs(there - position()) > 1500) place(there)
        told.onChange()
    }

    companion object {
        private const val SETTLE = 3500L
        private const val PATIENCE = 40_000L
        private const val LONGEST = 6 * 3_600_000L

        /** Why something can't be sent to a TV, or null when it can. */
        fun refusal(item: MediaItem): String? {
            val loc = item.loc
            return when {
                loc.startsWith("/") || loc.startsWith("http://", true) || loc.startsWith("https://", true) -> null
                "content://" in loc || "file://" in loc -> "Save this file on your phone first. Then Fireside can play it on a TV."
                else -> "This kind of stream can't be sent to a TV. Only http and https addresses can."
            }
        }
    }
}
