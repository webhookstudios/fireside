package io.github.webhookstudios.fireside

import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.webhookstudios.fireside.play.Amf
import io.github.webhookstudios.fireside.play.RtmpAddress
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** How addresses are read. Playing a real stream needs a server; see the README. */
@RunWith(AndroidJUnit4::class)
class RtmpTest {
    private fun parts(address: String) = RtmpAddress(address).run { listOf(host, port, app, stream) }

    @Test
    fun addresses() {
        assertEquals(listOf("tv.example", 1935, "live", "news"), parts("rtmp://tv.example/live/news"))
        assertEquals(listOf("tv.example", 1936, "live", "news?key=a/b"), parts("rtmp://tv.example:1936/live/news?key=a/b"))
        assertEquals(listOf("tv.example", 443, "live/east", "news/hd"), parts("rtmps://tv.example/live/east/news/hd"))
        assertEquals(listOf("tv.example", 1935, "vod", "mp4:films/camp.mp4"), parts("rtmp://tv.example/vod/mp4:films/camp.mp4"))
        assertEquals(listOf("tv.example", 1935, "vod", "mp4:camp.mp4"), parts("rtmp://tv.example/vod/camp.mp4"))
        assertEquals(listOf("tv.example", 1935, "vod", "camp"), parts("rtmp://tv.example/vod/camp.flv"))
        assertEquals(listOf("::1", 1935, "live", "news"), parts("rtmp://[::1]/live/news"))
        assertEquals("rtmp://tv.example:1935/live", RtmpAddress("rtmp://tv.example/live/news").base)
    }

    @Test
    fun writesWhatItReads() {
        val said = Amf().text("onStatus").number(4.0).nothing().record("code" to "NetStream.Play.Start", "ok" to true, "n" to 2.5).bytes()
        assertEquals(listOf("onStatus", 4.0, null, mapOf("code" to "NetStream.Play.Start", "ok" to true, "n" to 2.5)), Amf.read(said))
        assertEquals(listOf("cut"), Amf.read(Amf().text("cut").text("short").bytes().dropLast(2).toByteArray()))
    }
}
