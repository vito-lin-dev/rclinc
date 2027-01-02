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

    /** What the first QR code in a picture says, if there is one. One byte is one dot. */
    external fun read(picture: ByteArray, width: Int, height: Int, stride: Int): String?

    /** The user has scanned this. */
    external fun scanned(text: String)

    /** The camera does not work, for this reason. */
    external fun notScanned(reason: String)

    /** The next window is for the self-test with this name. */
    external fun selfTest(name: String)
}
