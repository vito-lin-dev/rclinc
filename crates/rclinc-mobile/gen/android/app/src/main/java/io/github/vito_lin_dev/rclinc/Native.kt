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
        phone: Any,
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

    /**
     * Sends what [parcel] has made, and returns what to tell the user. Takes up to some seconds,
     * so this must not be called from the main thread.
     */
    external fun send(parcel: String): String

    /** Sends a PNG file that [fits]. [copied] is 0 if it is not from the clipboard. */
    external fun sendImage(png: ByteArray, copied: Long): String

    /** Whether rclinc can share this PNG file as it is. */
    external fun fits(png: ByteArray): Boolean

    /** Why nothing can be sent now, or null. Like [send], this can take some seconds. */
    external fun refusal(isPrivate: Boolean): String?

    /** What to do with images that are too large: "ask", "shrink" or "refuse". */
    external fun largeImages(): String

    /** What to ask about one: a `Question` of `rclinc_ui_model`. */
    external fun aboutLargeImage(): String

    /** The user does not want to be asked again. */
    external fun rememberLargeImages(shrink: Boolean)

    /** Puts what has arrived in the background into the clipboard. Returns what to tell. */
    external fun copyArrived(): String

    /** The user does not want the phone to stay connected any more. */
    external fun letGo()

    /** The next window is for the self-test with this name. */
    external fun selfTest(name: String)
}
