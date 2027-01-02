package io.github.vito_lin_dev.rclinc

/** In dp. Android itself draws the line between phones and tablets there. */
private const val SMALLEST_TABLET = 600

/** Whether a device is a tablet whose shorter side has this width in dp. */
fun isTablet(smallestWidth: Int): Boolean = smallestWidth >= SMALLEST_TABLET

/** What to call this device: as the user calls it, or else after its model. */
fun deviceName(chosen: String?, model: String): String =
    chosen?.trim().orEmpty().ifEmpty { model }
