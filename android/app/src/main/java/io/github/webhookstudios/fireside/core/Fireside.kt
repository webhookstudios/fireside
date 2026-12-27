package io.github.webhookstudios.fireside.core

import android.content.Context
import java.io.File
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** A problem worth telling the person about, in words they can use. */
class FiresideError(message: String) : Exception(message)

/**
 * The app's one way to its settings, history, playlists and channels. [revision] goes up whenever
 * something changed, so screens know to read again.
 */
object Fireside {
    val json = Json { ignoreUnknownKeys = true; coerceInputValues = true }
    val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private val _revision = MutableStateFlow(0L)
    val revision: StateFlow<Long> = _revision

    private val _settings = MutableStateFlow(Settings())
    val settings: StateFlow<Settings> = _settings

    private val ready = CompletableDeferred<Unit>()
    val isReady get() = ready.isCompleted
    private lateinit var looks: android.content.SharedPreferences

    /** The folder in Fireside's private storage. Tests use another, so they never touch a real library. */
    var folder = "fireside"

    fun begin(context: Context) {
        // The look is needed for the very first frame, before the library has been read.
        looks = context.getSharedPreferences("look", Context.MODE_PRIVATE)
        _settings.value = Settings(
            theme = looks.getString("theme", null) ?: "sedge",
            scheme = looks.getString("scheme", null) ?: "system",
            accent = looks.getString("accent", null) ?: "",
        )
        scope.launch(Dispatchers.IO) {
            raw("start", args("data" to File(context.filesDir, folder).path))
            _settings.value = json.decodeFromJsonElement(raw("settings", "{}"))
            ready.complete(Unit)
            changed()
        }
    }

    suspend fun awaitReady() = ready.await()

    fun changed() = _revision.update { it + 1 }

    private fun raw(method: String, args: String): JsonElement {
        val answer = json.parseToJsonElement(Native.call(method, args)).jsonObject
        answer["err"]?.let { throw FiresideError(plain(it.jsonPrimitive.contentOrNull ?: "Something went wrong.")) }
        return answer["ok"] ?: JsonNull
    }

    /** The desktop app shows the technical cause of a failed connection; a phone needs the likely one. */
    private fun plain(message: String) = when {
        "failed to lookup address" in message || "Network is unreachable" in message -> "There's no internet connection right now."
        "that server couldn't be found" in message -> "That server couldn't be found. Check the address and your connection."
        else -> message
    }

    private fun args(vararg pairs: Pair<String, Any?>): String = JsonObject(pairs.associate { (k, v) -> k to toJson(v) }).toString()

    private fun toJson(v: Any?): JsonElement = when (v) {
        null -> JsonNull
        is JsonElement -> v
        is Boolean -> JsonPrimitive(v)
        is Number -> JsonPrimitive(v)
        is Iterable<*> -> JsonArray(v.map(::toJson))
        else -> JsonPrimitive(v.toString())
    }

    /** Asks for something without changing anything. */
    suspend fun ask(method: String, vararg pairs: Pair<String, Any?>): JsonElement = withContext(Dispatchers.IO) {
        ready.await()
        raw(method, args(*pairs))
    }

    suspend inline fun <reified T> get(method: String, vararg pairs: Pair<String, Any?>): T = json.decodeFromJsonElement(ask(method, *pairs))

    /** Changes something, then lets the screens know. */
    suspend fun act(method: String, vararg pairs: Pair<String, Any?>): JsonElement = ask(method, *pairs).also { changed() }

    suspend fun set(vararg pairs: Pair<String, Any?>) = take(ask("set", *pairs))

    /** Puts a folder on one of the settings' lists, or takes it off. */
    suspend fun folder(list: String, folder: String, on: Boolean) = take(ask("folder", "list" to list, "folder" to folder, "on" to on))

    /** Sets a folder's cover, or takes it off when it's empty. */
    suspend fun cover(folder: String, cover: String) = take(ask("cover", "folder" to folder, "cover" to cover))
    suspend fun grid(kind: Kind, columns: Int, rows: Int) = take(ask("grid", "list" to kind.list, "columns" to columns, "rows" to rows))
    suspend fun pin(pin: Pin, on: Boolean) = folder(pin.kind.list, pin.id, on)

    /** Its tile on Home comes along. */
    suspend fun renamePlaylist(name: String, to: String) = take(ask("playlist_rename", "name" to name, "to" to to))

    suspend fun preset(id: String) = take(ask("choose_preset", "id" to id))

    /** Notes what's playing. Nothing on screen depends on it, so nothing is read again. */
    suspend fun note(last: String, at: Double) {
        ask("set", "last" to last, "last_at" to at)
        _settings.update { it.copy(last = last, last_at = at) }
    }

    private fun take(answer: JsonElement) {
        val new: Settings = json.decodeFromJsonElement(answer)
        _settings.value = new
        looks.edit().putString("theme", new.theme).putString("scheme", new.scheme).putString("accent", new.accent).apply()
        changed()
    }
}

val JsonElement.text: String get() = (this as? JsonPrimitive)?.contentOrNull ?: ""
