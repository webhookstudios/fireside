package io.github.webhookstudios.fireside.core

/** Fireside's shared Rust code (rust/src/lib.rs): one door, JSON in and out. May block. */
object Native {
    init {
        System.loadLibrary("fireside_mobile")
    }

    @JvmStatic
    external fun call(method: String, args: String): String
}
