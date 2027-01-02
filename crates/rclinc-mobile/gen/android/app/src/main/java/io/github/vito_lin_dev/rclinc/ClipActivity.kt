package io.github.vito_lin_dev.rclinc

import android.os.Bundle

/**
 * Android only lets the app in front use the clipboard, so this is there for a moment: to send what
 * is in it, or to put into it what has arrived. No other app can open this (S35).
 */
class ClipActivity : ResultActivity() {
    private val phone get() = (application as RclincApp).phone
    private var isDone = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        isDone = savedInstanceState != null
        if (isDone) {
            finish()
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus || isDone) {
            return
        }
        isDone = true
        when (intent.action) {
            COPY -> carryOut {
                phone.borrowFocus { Native.copyArrived() }
            }
            else -> {
                val copied = phone.clipboard.read()
                carryOut {
                    copied.image?.let { sendImage(it, false, copied.time) }
                        ?: Native.send(copied.parcel().toString())
                }
            }
        }
    }

    internal companion object {
        const val COPY = "copy"
    }
}
