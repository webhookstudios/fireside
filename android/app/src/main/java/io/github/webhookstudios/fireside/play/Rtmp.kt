package io.github.webhookstudios.fireside.play

import android.net.Uri
import android.os.SystemClock
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.datasource.BaseDataSource
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSourceException
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.EOFException
import java.io.IOException
import java.io.InputStream
import java.io.InterruptedIOException
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.net.SocketTimeoutException
import javax.net.ssl.SSLSocket
import javax.net.ssl.SSLSocketFactory
import kotlin.random.Random

/** Media3's own ways of reading files and addresses, plus rtmp and rtmps. */
class Sources(private val usual: DataSource.Factory) : DataSource.Factory {
    override fun createDataSource(): DataSource = Either(usual.createDataSource())

    private class Either(private val usual: DataSource) : DataSource {
        private val listeners = ArrayList<TransferListener>()
        private var now: DataSource? = null

        override fun addTransferListener(l: TransferListener) {
            listeners += l
            usual.addTransferListener(l)
        }

        override fun open(spec: DataSpec): Long {
            val s = if (spec.uri.scheme?.lowercase() in RtmpSource.SCHEMES) RtmpSource().also { r -> listeners.forEach(r::addTransferListener) } else usual
            now = s
            return s.open(spec)
        }

        override fun read(to: ByteArray, at: Int, most: Int) = now!!.read(to, at, most)
        override fun getUri(): Uri? = now?.uri
        override fun getResponseHeaders(): Map<String, List<String>> = now?.responseHeaders ?: emptyMap()
        override fun close() {
            now?.close()
            now = null
        }
    }
}

/**
 * An RTMP stream, handed on as the FLV file it really is inside. Written here because the usual
 * library doesn't run on phones with 16 KB memory pages.
 */
class RtmpSource : BaseDataSource(true) {
    private var uri: Uri? = null
    private var line: RtmpLine? = null
    private var begun = false
    private var ready = ByteArray(0)
    private var at = 0

    override fun open(spec: DataSpec): Long {
        transferInitializing(spec)
        uri = spec.uri
        ready = ByteArray(0)
        at = 0
        line = RtmpLine(spec.uri.toString())
        begun = true
        transferStarted(spec)
        return C.LENGTH_UNSET.toLong()
    }

    override fun read(to: ByteArray, offset: Int, most: Int): Int {
        if (most == 0) return 0
        while (at >= ready.size) {
            ready = line?.next() ?: return C.RESULT_END_OF_INPUT
            at = 0
        }
        val n = minOf(most, ready.size - at)
        ready.copyInto(to, offset, at, at + n)
        at += n
        bytesTransferred(n)
        return n
    }

    override fun getUri() = uri

    override fun close() {
        uri = null
        line?.close()
        line = null
        if (begun) {
            begun = false
            transferEnded()
        }
    }

    companion object {
        val SCHEMES = setOf("rtmp", "rtmps")
    }
}

/** What an address means to an RTMP server: which app to connect to and what to ask it for. */
class RtmpAddress(address: String) {
    val secure = address.startsWith("rtmps", true)
    val host: String
    val port: Int
    val app: String
    val stream: String
    val base: String

    init {
        val rest = address.substringAfter("://")
        val server = rest.substringBefore('/').substringAfterLast('@')
        val path = rest.substringAfter('/', "")
        val bracket = server.indexOf(']')
        host = if (bracket > 0) server.substring(1, bracket) else server.substringBefore(':')
        port = server.substring(maxOf(bracket, 0)).substringAfterLast(':', "").toIntOrNull() ?: if (secure) 443 else 1935
        if (host.isEmpty() || path.isEmpty()) throw IOException("Not an RTMP address")
        // Two parts are app/stream. With more, the first two are the app, unless the rest names its kind ("mp4:a/b").
        val plain = path.substringBefore('?')
        val first = plain.indexOf('/')
        val second = if (first < 0) -1 else plain.indexOf('/', first + 1)
        val kind = if (first < 0) -1 else plain.indexOf(':', first + 1)
        val cut = when {
            first < 0 -> path.length
            second < 0 || (kind in 0 until second) -> first
            else -> second
        }
        app = path.substring(0, cut).let { if (first < 0) it.substringBefore('?') else it }
        val asked = path.substring(minOf(cut + 1, path.length))
        val file = asked.substringBefore('?')
        stream = when {
            file.endsWith(".flv", true) -> file.dropLast(4) + asked.drop(file.length)
            (file.endsWith(".mp4", true) || file.endsWith(".f4v", true)) && ':' !in file -> "mp4:$asked"
            else -> asked
        }
        base = "${if (secure) "rtmps" else "rtmp"}://${if (':' in host) "[$host]" else host}:$port/$app"
    }
}

/** One connection to an RTMP server, playing one stream. */
private class RtmpLine(address: String) {
    private class Message(val type: Int, val time: Int, val body: ByteArray)
    /** What came last on one of the server's channels; the next piece only says what's different. */
    private class Channel(var time: Int = 0, var step: Int = 0, var length: Int = 0, var type: Int = 0, var stream: Int = 0, var long: Boolean = false, var body: ByteArray? = null, var have: Int = 0)

    private val where = RtmpAddress(address)
    private val socket: Socket
    private val counted: Counted
    private val input: DataInputStream
    private val output: DataOutputStream
    private val channels = HashMap<Int, Channel>()
    private var pieceIn = 128
    private var window = 2_500_000L
    private var acknowledged = 0L
    private var over = false
    private var headed = false
    private val held = ArrayList<Message>()
    private var heldSince = 0L

    init {
        val plain = Socket()
        try {
            plain.connect(InetSocketAddress(where.host, where.port), 15_000)
            socket = if (!where.secure) plain else (SSLSocketFactory.getDefault() as SSLSocketFactory).createSocket(plain, where.host, where.port, true).also {
                (it as SSLSocket).sslParameters = it.sslParameters.apply { endpointIdentificationAlgorithm = "HTTPS" }
            }
            socket.tcpNoDelay = true
            socket.soTimeout = 500
            counted = Counted(Patient(socket.getInputStream()))
            input = DataInputStream(BufferedInputStream(counted, 32 * 1024))
            output = DataOutputStream(socket.getOutputStream().buffered(4096))
            shakeHands()
            begin()
        } catch (e: Throwable) {
            runCatching { plain.close() }
            throw e
        }
    }

    fun close() {
        runCatching { socket.close() }
    }

    /** A quiet server is waited for, but not forever, and not after the player has moved on. */
    private class Patient(private val from: InputStream) : InputStream() {
        private val one = ByteArray(1)
        override fun read() = if (read(one, 0, 1) < 0) -1 else one[0].toInt() and 255
        override fun read(b: ByteArray, off: Int, len: Int): Int {
            val until = SystemClock.elapsedRealtime() + 20_000
            while (true) {
                if (Thread.interrupted()) throw InterruptedIOException()
                try {
                    return from.read(b, off, len)
                } catch (e: SocketTimeoutException) {
                    if (SystemClock.elapsedRealtime() > until) throw e
                }
            }
        }
    }

    private class Counted(private val from: InputStream) : InputStream() {
        var total = 0L
        override fun read() = from.read().also { if (it >= 0) total++ }
        override fun read(b: ByteArray, off: Int, len: Int) = from.read(b, off, len).also { if (it > 0) total += it }
    }

    // ---- saying hello ------------------------------------------------------------------------

    private fun shakeHands() {
        val mine = ByteArray(1536)
        Random.nextBytes(mine, 8)
        mine.fill(0, 0, 8)
        output.write(3)
        output.write(mine)
        output.flush()
        if (input.readUnsignedByte() != 3) throw IOException("Not an RTMP server")
        val theirs = ByteArray(1536).also(input::readFully)
        output.write(theirs)
        output.flush()
        input.readFully(ByteArray(1536))
    }

    private fun begin() {
        send(3, 20, 0, Amf().text("connect").number(1.0).record(
            "app" to where.app, "flashVer" to "LNX 9,0,124,2", "tcUrl" to where.base, "fpad" to false,
            "capabilities" to 15.0, "audioCodecs" to 4071.0, "videoCodecs" to 252.0, "videoFunction" to 1.0,
        ))
        answer(1.0)
        send(2, 5, 0, int(window.toInt()))
        send(3, 20, 0, Amf().text("createStream").number(2.0).nothing())
        val stream = (answer(2.0).lastOrNull() as? Double)?.toInt() ?: 1
        send(8, 20, stream, Amf().text("play").number(0.0).nothing().text(where.stream).number(-2000.0))
        // How much to send ahead of time, in milliseconds.
        send(2, 4, 0, byteArrayOf(0, 3) + int(stream) + int(3000))
    }

    /** Reads until the server has answered request [number]. */
    private fun answer(number: Double): List<Any?> {
        while (true) {
            val m = message()
            if (m.type != 20 && m.type != 17) continue
            val said = command(m)
            if (said.getOrNull(1) != number) continue
            if (said[0] == "_result") return said
            if (said[0] == "_error") throw missing()
        }
    }

    private fun missing() = DataSourceException("The RTMP server said no", null, PlaybackException.ERROR_CODE_IO_FILE_NOT_FOUND)

    private fun command(m: Message) = Amf.read(if (m.type == 17) m.body.copyOfRange(1, m.body.size) else m.body)

    // ---- the stream as FLV ---------------------------------------------------------------------

    /** The next piece of the FLV file, or null at its end. */
    fun next(): ByteArray? {
        while (!over) {
            val m = try {
                message()
            } catch (e: EOFException) {
                break
            }
            when (m.type) {
                8, 9, 18 -> media(m)?.let { return it }
                22 -> several(m).let { if (it.isNotEmpty()) return it }
                20, 17 -> {
                    val said = command(m)
                    if (said.firstOrNull() != "onStatus") continue
                    val code = (said.lastOrNull() as? Map<*, *>)?.get("code").toString()
                    when {
                        "StreamNotFound" in code || "Play.Failed" in code || "Rejected" in code -> throw missing()
                        "Play.Stop" in code || "Play.Complete" in code || "UnpublishNotify" in code -> over = true
                    }
                }
            }
        }
        // A very short stream may end before its beginning was handed on.
        return if (!headed && held.isNotEmpty()) head() else null
    }

    /**
     * An FLV file says at its start whether it has sound and a picture, and the player waits for
     * whatever is promised. So the first moments are held back until both have come, or it's clear
     * that only one will.
     */
    private fun media(m: Message): ByteArray? {
        if (m.body.isEmpty()) return null
        if (headed) return tag(m)
        if (held.isEmpty()) heldSince = SystemClock.elapsedRealtime()
        held += m
        val both = held.any { it.type == 8 } && held.any { it.type == 9 }
        val waited = SystemClock.elapsedRealtime() - heldSince > 2500 || held.sumOf { it.body.size } > 4_000_000
        return if (both || (waited && held.any { it.type != 18 })) head() else null
    }

    private fun head(): ByteArray {
        headed = true
        val out = ByteArrayOutputStream()
        val has = (if (held.any { it.type == 8 }) 4 else 0) or (if (held.any { it.type == 9 }) 1 else 0)
        out.write(byteArrayOf('F'.code.toByte(), 'L'.code.toByte(), 'V'.code.toByte(), 1, has.toByte(), 0, 0, 0, 9, 0, 0, 0, 0))
        held.forEach { out.write(tag(it)) }
        held.clear()
        return out.toByteArray()
    }

    private fun tag(m: Message): ByteArray {
        val n = m.body.size
        val out = ByteArray(11 + n + 4)
        out[0] = m.type.toByte()
        three(out, 1, n)
        three(out, 4, m.time and 0xFFFFFF)
        out[7] = (m.time ushr 24).toByte()
        m.body.copyInto(out, 11)
        int(n + 11).copyInto(out, 11 + n)
        return out
    }

    /** Several FLV tags sent as one message. Their times are moved so that the first has the message's. */
    private fun several(m: Message): ByteArray {
        val out = ByteArrayOutputStream()
        var at = 0
        var first: Int? = null
        while (at + 11 <= m.body.size) {
            fun byte(i: Int) = m.body[at + i].toInt() and 255
            val size = (byte(1) shl 16) or (byte(2) shl 8) or byte(3)
            val time = (byte(7) shl 24) or (byte(4) shl 16) or (byte(5) shl 8) or byte(6)
            if (at + 11 + size > m.body.size) break
            val zero = first ?: time.also { first = it }
            media(Message(byte(0), m.time + time - zero, m.body.copyOfRange(at + 11, at + 11 + size)))?.let(out::write)
            at += 11 + size + 4
        }
        return out.toByteArray()
    }

    // ---- messages, which travel in pieces ------------------------------------------------------

    /** The next whole message. Those about the connection itself are dealt with here. */
    private fun message(): Message {
        while (true) {
            val m = piece() ?: continue
            if (counted.total - acknowledged >= window / 2) {
                acknowledged = counted.total
                send(2, 3, 0, int(counted.total.toInt()))
            }
            when (m.type) {
                1 -> pieceIn = number(m.body, 0).coerceIn(1, 16 * 1024 * 1024)
                2 -> channels[number(m.body, 0)]?.body = null
                5, 6 -> number(m.body, 0).let { if (it > 0) window = it.toLong() }
                // Answers "are you there?".
                4 -> if (m.body.size >= 6 && m.body[1].toInt() == 6) send(2, 4, 0, byteArrayOf(0, 7) + m.body.copyOfRange(2, 6))
                else -> return m
            }
        }
    }

    private fun piece(): Message? {
        val first = input.readUnsignedByte()
        val id = when (val low = first and 63) {
            0 -> input.readUnsignedByte() + 64
            1 -> input.readUnsignedByte() + 64 + input.readUnsignedByte() * 256
            else -> low
        }
        val c = channels.getOrPut(id) { Channel() }
        val shape = first ushr 6
        if (shape < 3) {
            val time = three()
            if (shape < 2) {
                c.length = three()
                c.type = input.readUnsignedByte()
                if (shape == 0) c.stream = Integer.reverseBytes(input.readInt())
            }
            c.long = time == 0xFFFFFF
            c.step = if (c.long) input.readInt() else time
            c.time = if (shape == 0) c.step else c.time + c.step
        } else {
            if (c.long) input.readInt()
            // A new message just like the last one.
            if (c.body == null) c.time += c.step
        }
        if (c.length > 32 * 1024 * 1024) throw IOException("An RTMP message that can't be right")
        val body = c.body ?: ByteArray(c.length).also { c.body = it; c.have = 0 }
        val n = minOf(pieceIn, body.size - c.have)
        input.readFully(body, c.have, n)
        c.have += n
        if (c.have < body.size) return null
        c.body = null
        return Message(c.type, c.time, body)
    }

    private fun three() = (input.readUnsignedByte() shl 16) or (input.readUnsignedByte() shl 8) or input.readUnsignedByte()

    private fun send(channel: Int, type: Int, stream: Int, body: Amf) = send(channel, type, stream, body.bytes())

    private fun send(channel: Int, type: Int, stream: Int, body: ByteArray) {
        val head = ByteArray(12)
        head[0] = channel.toByte()
        three(head, 4, body.size)
        head[7] = type.toByte()
        int(Integer.reverseBytes(stream)).copyInto(head, 8)
        output.write(head)
        for (at in body.indices step 128) {
            if (at > 0) output.write(0xC0 or channel)
            output.write(body, at, minOf(128, body.size - at))
        }
        output.flush()
    }

    private companion object {
        fun int(v: Int) = byteArrayOf((v ushr 24).toByte(), (v ushr 16).toByte(), (v ushr 8).toByte(), v.toByte())
        fun number(b: ByteArray, at: Int) = if (b.size < at + 4) 0 else b.copyOfRange(at, at + 4).fold(0) { n, x -> (n shl 8) or (x.toInt() and 255) }
        fun three(to: ByteArray, at: Int, v: Int) {
            to[at] = (v ushr 16).toByte()
            to[at + 1] = (v ushr 8).toByte()
            to[at + 2] = v.toByte()
        }
    }
}

/** The way RTMP writes down names, numbers and lists of them (AMF0). */
class Amf {
    private val all = ByteArrayOutputStream()
    private val out = DataOutputStream(all as OutputStream)

    fun bytes(): ByteArray = all.toByteArray()
    fun number(v: Double) = apply { out.writeByte(0); out.writeDouble(v) }
    fun nothing() = apply { out.writeByte(5) }
    fun text(v: String) = apply { out.writeByte(2); name(v) }
    private fun name(v: String) = v.toByteArray().let { out.writeShort(it.size); out.write(it) }
    fun record(vararg pairs: Pair<String, Any>) = apply {
        out.writeByte(3)
        for ((k, v) in pairs) {
            name(k)
            when (v) {
                is Boolean -> { out.writeByte(1); out.writeBoolean(v) }
                is Double -> number(v)
                else -> text(v.toString())
            }
        }
        out.writeShort(0)
        out.writeByte(9)
    }

    companion object {
        /** Everything in [bytes], in order. Whatever can't be read ends the list. */
        fun read(bytes: ByteArray): List<Any?> {
            val from = DataInputStream(bytes.inputStream())
            val out = ArrayList<Any?>()
            runCatching { while (from.available() > 0) out += one(from, 0) }
            return out
        }

        private class End : IOException()

        private fun name(from: DataInputStream) = String(ByteArray(from.readUnsignedShort()).also(from::readFully))

        private fun one(from: DataInputStream, deep: Int): Any? {
            if (deep > 16) throw IOException("Too deep")
            return when (from.readUnsignedByte()) {
                0 -> from.readDouble()
                1 -> from.readBoolean()
                2 -> name(from)
                3 -> record(from, deep)
                5, 6 -> null
                8 -> { from.readInt(); record(from, deep) }
                9 -> throw End()
                10 -> List(from.readInt().coerceIn(0, 10_000)) { one(from, deep + 1) }
                11 -> from.readDouble().also { from.readShort() }
                12 -> String(ByteArray(from.readInt().coerceIn(0, from.available())).also(from::readFully))
                else -> throw IOException("Not known")
            }
        }

        private fun record(from: DataInputStream, deep: Int): Map<String, Any?> {
            val out = HashMap<String, Any?>()
            try {
                while (true) {
                    val key = name(from)
                    out[key] = one(from, deep + 1)
                }
            } catch (e: End) {
                return out
            }
        }
    }
}
