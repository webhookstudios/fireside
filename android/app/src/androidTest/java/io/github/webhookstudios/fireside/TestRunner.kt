package io.github.webhookstudios.fireside

import android.app.Application
import androidx.test.runner.AndroidJUnitRunner
import io.github.webhookstudios.fireside.core.Fireside
import java.io.File

/** Starts Fireside with its own empty folder, so tests never touch real settings or playlists. */
class TestRunner : AndroidJUnitRunner() {
    override fun callApplicationOnCreate(app: Application) {
        Fireside.folder = "fireside-test"
        File(app.filesDir, Fireside.folder).run { deleteRecursively(); mkdirs() }
        super.callApplicationOnCreate(app)
    }
}
