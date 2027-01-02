package io.github.vito_lin_dev.rclinc

import android.content.Intent
import android.os.Bundle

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
        val parcel = parcel(
            text = text?.toString(),
            isPrivate = intent.clipData?.description?.isPrivate() == true,
            copied = null,
            hasOther = intent.hasExtra(Intent.EXTRA_STREAM),
        )
        // Turning the phone opens this window again, but the user has only shared once.
        if (savedInstanceState == null) {
            carryOut { Native.send(parcel.toString()) }
        } else {
            finish()
        }
    }
}
