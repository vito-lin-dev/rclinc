package io.github.vito_lin_dev.rclinc

import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.TextView
import androidx.activity.ComponentActivity
import java.util.concurrent.Executors
import org.json.JSONObject

/**
 * A small window over another app that does one thing, shows the result for a moment and goes. It
 * never shows what was copied, and gives nothing back to the app that has opened it (S35).
 */
abstract class ResultActivity : ComponentActivity() {
    private val worker = Executors.newSingleThreadExecutor()
    private val clock = Handler(Looper.getMainLooper())

    override fun onCreate(savedInstanceState: Bundle?) {
        // It only tells the result, but nothing of this app is in pictures of the screen (S33).
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        super.onCreate(savedInstanceState)
        setContentView(R.layout.result)
        setFinishOnTouchOutside(true)
    }

    override fun onDestroy() {
        clock.removeCallbacksAndMessages(null)
        worker.shutdown()
        super.onDestroy()
    }

    /** Lets the part in Rust do it. Its answer is a `Receipt` of `rclinc_ui_model`. */
    protected fun carryOut(work: () -> String) {
        worker.execute {
            val receipt = JSONObject(work())
            runOnUiThread { if (!isDestroyed) show(receipt) }
        }
    }

    private fun show(receipt: JSONObject) {
        findViewById<View>(R.id.busy).visibility = View.GONE
        show(R.id.title, receipt.getString("title"))
        show(R.id.body, receipt.getString("body"))
        val open = receipt.optString("open").takeUnless { receipt.isNull("open") }
        if (open == null) {
            clock.postDelayed({ finish() }, if (receipt.getString("body").isEmpty()) SHORT else LONG)
            return
        }
        show(R.id.open, open)
        findViewById<Button>(R.id.open).setOnClickListener {
            startActivity(
                Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
            finish()
        }
    }

    private fun show(id: Int, text: String) = findViewById<TextView>(id).let {
        it.text = text
        it.visibility = if (text.isEmpty()) View.GONE else View.VISIBLE
    }

    private companion object {
        /** In milliseconds: enough to read one sentence, and several. */
        const val SHORT = 2_000L
        const val LONG = 7_000L
    }
}
