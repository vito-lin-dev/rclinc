package io.github.vito_lin_dev.rclinc

/** Our messages in the log of the system. They never contain anything that was copied (S34). */
const val TAG = "rclinc"

/** The part in Rust: `src/android.rs`. */
object Native {
    init {
        System.loadLibrary("rclinc_mobile_lib")
    }

    /** Starts the node and everything that belongs to it. Returns what has gone wrong. */
    external fun start(
        phone: Phone,
        directory: String,
        device: String,
        locale: String,
        tablet: Boolean,
    ): String?

    /** The network, the permissions or something else may be different now. */
    external fun changed()

    /** The next window is for the self-test with this name. */
    external fun selfTest(name: String)
}
