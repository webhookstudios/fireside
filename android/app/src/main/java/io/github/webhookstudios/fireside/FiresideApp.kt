package io.github.webhookstudios.fireside

import android.app.Application
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.request.crossfade
import io.github.webhookstudios.fireside.core.Fireside
import io.github.webhookstudios.fireside.core.Library

class FiresideApp : Application(), SingletonImageLoader.Factory {
    override fun onCreate() {
        super.onCreate()
        Fireside.begin(this)
        Library.begin(this)
    }

    // Covers are kept on disk by CoverProvider already.
    override fun newImageLoader(context: PlatformContext): ImageLoader = ImageLoader.Builder(context).diskCache(null).crossfade(160).build()
}
