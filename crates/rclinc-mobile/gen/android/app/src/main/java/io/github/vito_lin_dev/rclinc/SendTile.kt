package io.github.vito_lin_dev.rclinc

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.util.Log

/** Sends the clipboard from the quick settings. Only the system can bind to this. */
class SendTile : TileService() {
    override fun onStartListening() {
        super.onStartListening()
        // It does something at once and has no state.
        qsTile?.apply {
            state = Tile.STATE_INACTIVE
            updateTile()
        }
    }

    override fun onClick() {
        super.onClick()
        Log.i(TAG, "the tile is pressed")
        // Nobody else gets the clipboard of a locked phone.
        if (isLocked) unlockAndRun(::open) else open()
    }

    private fun open() {
        val window = Intent(this, ClipActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startActivityAndCollapse(
                PendingIntent.getActivity(this, 0, window, PendingIntent.FLAG_IMMUTABLE),
            )
        } else {
            openBefore14(window)
        }
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    @Suppress("DEPRECATION")
    private fun openBefore14(window: Intent) = startActivityAndCollapse(window)
}
