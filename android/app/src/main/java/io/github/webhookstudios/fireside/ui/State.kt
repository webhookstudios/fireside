package io.github.webhookstudios.fireside.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.FiresideError
import io.github.webhookstudios.fireside.core.Library
import io.github.webhookstudios.fireside.core.Settings
import io.github.webhookstudios.fireside.core.Shelf
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.launch

/** A short message at the bottom of the screen, with something to undo or do next. */
class Notice(val text: String, val action: String? = null, val run: (suspend () -> Unit)? = null)

val notices = Channel<Notice>(Channel.BUFFERED)

fun say(text: String, action: String? = null, run: (suspend () -> Unit)? = null) {
    notices.trySend(Notice(text, action, run))
}

/** Something a person asked for. If it goes wrong they're told, in the same words Fireside uses. */
fun doing(block: suspend () -> Unit) {
    Fireside.scope.launch {
        try {
            block()
        } catch (e: CancellationException) {
            throw e
        } catch (e: FiresideError) {
            say(e.message.orEmpty())
        } catch (e: Exception) {
            say("That didn't work. Try again.")
        }
    }
}

@Composable
fun rememberSettings(): Settings = Fireside.settings.collectAsStateWithLifecycle().value

@Composable
fun rememberShelf(): Shelf = Library.shelf.collectAsStateWithLifecycle().value

/** What a screen shows, and whether it's still coming or couldn't be had. */
@Stable
class Loaded<T : Any>(first: T?) {
    var value by mutableStateOf(first)
        internal set
    var problem by mutableStateOf<String?>(null)
        internal set
    var busy by mutableStateOf(false)
        internal set
    internal var tries by mutableIntStateOf(0)

    fun again() {
        tries++
    }
}

/** The last answer for each screen, so going back shows it at once and keeps the place in it. */
private val kept = object : LinkedHashMap<String, Any>(32, 0.75f, true) {
    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Any>?) = size > 40
}

/**
 * Loads something for a screen. With [watch] it's read again whenever the library changes;
 * without, only once, which suits answers from the internet.
 */
@Composable
fun <T : Any> rememberLoaded(key: String, watch: Boolean = true, fetch: suspend () -> T): Loaded<T> {
    @Suppress("UNCHECKED_CAST")
    val state = remember(key) { Loaded(kept[key] as T?) }
    val revision by Fireside.revision.collectAsStateWithLifecycle()
    LaunchedEffect(key, state.tries, if (watch) revision else 0) {
        if (!watch && state.value != null && state.tries == 0) return@LaunchedEffect
        state.busy = true
        try {
            val v = fetch()
            kept[key] = v
            state.value = v
            state.problem = null
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            state.problem = (e as? FiresideError)?.message ?: "Something went wrong."
        }
        state.busy = false
    }
    return state
}
