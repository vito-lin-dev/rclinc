package io.github.vito_lin_dev.rclinc

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.core.content.IntentCompat

/**
 * Sends what another app shares, or a text that the user has selected there. Any app can open this,
 * so it only takes the content and passes it on (S35). It does not look into the clipboard.
 */
class SendActivity : ResultActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val text = when (intent.action) {
            Intent.ACTION_SEND -> intent.getCharSequenceExtra(Intent.EXTRA_TEXT)
            Intent.ACTION_PROCESS_TEXT -> intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT)
            else -> null
        }
        val isPrivate = intent.clipData?.description?.isPrivate() == true
        val stream = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java)
        // Some apps add a text to the image that they share.
        val image = stream?.takeIf { intent.type?.startsWith("image/") == true }
        val parcel = parcel(text?.toString(), isPrivate, other = stream?.let { "other" })
        // Turning the phone opens this window again, but the user has only shared once.
        if (savedInstanceState == null) {
            carryOut {
                image?.let { sendImage(it, isPrivate, null) } ?: Native.send(parcel.toString())
            }
        } else {
            finish()
        }
    }
}
