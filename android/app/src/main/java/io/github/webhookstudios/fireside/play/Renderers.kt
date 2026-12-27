package io.github.webhookstudios.fireside.play

import android.content.Context
import android.os.Handler
import android.os.Looper
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import androidx.media3.decoder.ffmpeg.FfmpegAudioRenderer
import androidx.media3.decoder.DecoderInputBuffer
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.FormatHolder
import androidx.media3.exoplayer.ForwardingRenderer
import androidx.media3.exoplayer.Renderer
import androidx.media3.exoplayer.RendererCapabilities
import androidx.media3.exoplayer.RendererConfiguration
import androidx.media3.exoplayer.audio.AudioRendererEventListener
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.SampleStream
import androidx.media3.exoplayer.text.TextOutput

/** Media3's own way of drawing and sounding things, plus subtitles that can come earlier or later. */
class Renderers(context: Context) : DefaultRenderersFactory(context) {
    /** How much later than written the subtitles come, in milliseconds; below zero is earlier. */
    @Volatile var subtitleDelay = 0L
        private set

    fun shiftSubtitles(player: ExoPlayer, ms: Long) {
        subtitleDelay = ms
        // An empty note makes a paused player draw once more, so the change shows at once.
        player.createMessage { _, _ -> }.send()
    }

    init {
        setEnableDecoderFallback(true)
        // The phone's own decoders first; the ones that come with Fireside for what those can't do.
        setExtensionRendererMode(EXTENSION_RENDERER_MODE_ON)
    }

    override fun buildTextRenderers(context: Context, output: TextOutput, looper: Looper, mode: Int, out: ArrayList<Renderer>) {
        val made = ArrayList<Renderer>()
        super.buildTextRenderers(context, output, looper, mode, made)
        made.mapTo(out) { Shifted(it) }
    }

    override fun buildAudioRenderers(
        context: Context, mode: Int, selector: MediaCodecSelector, fallback: Boolean, sink: AudioSink, handler: Handler,
        listener: AudioRendererEventListener, out: ArrayList<Renderer>,
    ) {
        val made = ArrayList<Renderer>()
        super.buildAudioRenderers(context, mode, selector, fallback, sink, handler, listener, made)
        made.mapTo(out) { if (it is FfmpegAudioRenderer) Careful(it) else it }
    }

    /**
     * Some films hold Apple Lossless sound without the note on how to read it, and the decoder
     * would stop the whole film over that. Then the picture alone is better.
     */
    private class Careful(inner: Renderer) : ForwardingRenderer(inner) {
        private val can = inner.capabilities
        private val careful = object : RendererCapabilities {
            override fun getName() = can.name
            override fun getTrackType() = can.trackType
            override fun supportsMixedMimeTypeAdaptation() = can.supportsMixedMimeTypeAdaptation()
            override fun setListener(l: RendererCapabilities.Listener) = can.setListener(l)
            override fun clearListener() = can.clearListener()
            override fun supportsFormat(f: Format) =
                if (f.sampleMimeType == MimeTypes.AUDIO_ALAC && f.initializationData.isEmpty()) RendererCapabilities.create(C.FORMAT_UNSUPPORTED_SUBTYPE) else can.supportsFormat(f)
        }

        override fun getCapabilities(): RendererCapabilities = careful
    }

    /**
     * Tells the subtitles a different time than it is, and gives them the lines around the new
     * spot again after a jump. Media3 goes on with the next line there, so one that should
     * already be showing would stay away.
     */
    private inner class Shifted(inner: Renderer) : ForwardingRenderer(inner) {
        private var real: SampleStream? = null
        private var lines: Lines? = null
        private var offset = 0L
        private var shift = 0L

        private fun remember(formats: Array<Format>, stream: SampleStream, offsetUs: Long): SampleStream {
            real = stream
            offset = offsetUs
            lines = if (formats.all { it.sampleMimeType == MimeTypes.APPLICATION_MEDIA3_CUES }) Lines(stream) else null
            return lines ?: stream
        }

        override fun enable(
            config: RendererConfiguration, formats: Array<Format>, stream: SampleStream, positionUs: Long, joining: Boolean,
            mayRenderStart: Boolean, startUs: Long, offsetUs: Long, id: MediaSource.MediaPeriodId,
        ) {
            shift = subtitleDelay * 1000
            super.enable(config, formats, remember(formats, stream, offsetUs), positionUs - shift, joining, mayRenderStart, startUs, offsetUs, id)
        }

        override fun replaceStream(formats: Array<Format>, stream: SampleStream, startUs: Long, offsetUs: Long, id: MediaSource.MediaPeriodId) =
            super.replaceStream(formats, remember(formats, stream, offsetUs), startUs, offsetUs, id)

        /** The player compares this with what it handed over. */
        override fun getStream() = super.getStream()?.let { real }

        override fun resetPosition(positionUs: Long, joining: Boolean) {
            shift = subtitleDelay * 1000
            super.resetPosition(positionUs - shift, joining)
            lines?.rewind(positionUs - shift - offset)
        }

        override fun render(positionUs: Long, elapsedRealtimeUs: Long) {
            if (shift != subtitleDelay * 1000 && lines != null) {
                val last = isCurrentStreamFinal
                resetPosition(positionUs, false)
                if (last) setCurrentStreamFinal()
            }
            shift = subtitleDelay * 1000
            val now = positionUs - shift
            // One line is read each time, so catch up first.
            var most = 500
            do super.render(now, elapsedRealtimeUs) while (lines?.behind(now - offset) == true && --most > 0)
        }

        /** A last line that's longer than the video, or was moved past its end, doesn't hold up the end. */
        override fun isEnded() = super.isEnded() || hasReadStreamToEnd()

        override fun disable() {
            super.disable()
            real = null
            lines = null
        }
    }

    /** All the lines read so far, handed on from wherever the video is. */
    private class Lines(private val from: SampleStream) : SampleStream {
        private class Line(val at: Long, val bytes: ByteArray)

        private val known = ArrayList<Line>()
        /** Which of them comes next. */
        private var next = 0
        /** Found only after later ones were handed on. */
        private val late = ArrayDeque<Line>()
        private var ended = false
        private var size = 0
        private val holder = FormatHolder()
        private val spare = DecoderInputBuffer(DecoderInputBuffer.BUFFER_REPLACEMENT_MODE_NORMAL)

        /** Goes to [at]: the lines that may be showing then, and those after it, come once more. */
        fun rewind(at: Long) {
            late.clear()
            ended = false
            next = maxOf(0, after(at) - BEFORE)
        }

        fun behind(at: Long) = upcoming()?.let { it.at <= at } == true

        private fun after(at: Long) = known.indexOfFirst { it.at > at }.let { if (it < 0) known.size else it }
        private fun upcoming() = late.firstOrNull() ?: known.getOrNull(next)

        private fun pull() {
            while (!ended) {
                spare.clear()
                val result = from.readData(holder, spare, 0)
                if (result == C.RESULT_NOTHING_READ) return
                if (result != C.RESULT_BUFFER_READ) continue
                if (spare.isEndOfStream) ended = true else spare.data?.let { data ->
                    data.flip()
                    keep(Line(spare.timeUs, ByteArray(data.remaining()).also(data::get)))
                }
            }
        }

        private fun keep(line: Line) {
            val place = after(line.at)
            // After a jump the same lines come from the file again.
            var i = place - 1
            while (i >= 0 && known[i].at == line.at) if (known[i--].bytes.contentEquals(line.bytes)) return
            known.add(place, line)
            if (place < next) {
                next++
                late.addLast(line)
            }
            size += line.bytes.size
            while (size > MOST && next > 0) {
                size -= known.removeAt(0).bytes.size
                next--
            }
        }

        override fun isReady() = upcoming() != null || from.isReady
        override fun maybeThrowError() = from.maybeThrowError()
        override fun skipData(positionUs: Long) = from.skipData(positionUs)

        override fun readData(holder: FormatHolder, buffer: DecoderInputBuffer, flags: Int): Int {
            if (flags and SampleStream.FLAG_REQUIRE_FORMAT != 0) return from.readData(holder, buffer, flags)
            pull()
            val line = upcoming()
            if (line == null) {
                if (!ended) return C.RESULT_NOTHING_READ
                buffer.setFlags(C.BUFFER_FLAG_END_OF_STREAM)
                return C.RESULT_BUFFER_READ
            }
            if (flags and SampleStream.FLAG_OMIT_SAMPLE_DATA == 0) {
                buffer.ensureSpaceForWrite(line.bytes.size)
                buffer.data!!.put(line.bytes)
            }
            buffer.timeUs = line.at
            buffer.setFlags(C.BUFFER_FLAG_KEY_FRAME)
            if (flags and SampleStream.FLAG_PEEK == 0 && late.removeFirstOrNull() == null) next++
            return C.RESULT_BUFFER_READ
        }

        private companion object {
            const val BEFORE = 60
            /** Picture subtitles are large; plain ones never come near this. */
            const val MOST = 12 * 1024 * 1024
        }
    }
}
