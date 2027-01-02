package io.github.vito_lin_dev.rclinc

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.CheckBox
import android.widget.TextView
import androidx.activity.ComponentActivity
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import org.json.JSONObject

/**
 * A small window over another app that does one thing, shows the result for a moment and goes. It
 * never shows what was copied, and gives nothing back to the app that has opened it (S35).
 */
abstract class ResultActivity : ComponentActivity() {
    private val worker = Executors.newSingleThreadExecutor()
    private val answers = LinkedBlockingQueue<Boolean>()
    private val clock = Handler(Looper.getMainLooper())

    override fun onCreate(savedInstanceState: Bundle?) {
        // It only tells the result, but nothing of this app is in pictures of the screen (S33).
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        super.onCreate(savedInstanceState)
        setContentView(R.layout.result)
        setFinishOnTouchOutside(true)
    }

    override fun onDestroy() {
        answers.offer(false)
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

    /** Sends the image at this address, after asking if it is too large. Takes its time. */
    protected fun sendImage(address: Uri, isPrivate: Boolean, copied: Long?): String {
        Native.refusal(isPrivate)?.let { return it }
        val pictures = Pictures(contentResolver)
        var image = pictures.load(address, false)
        if (image == Loaded.TooLarge) {
            when (Native.largeImages()) {
                "refuse" -> return explain("too_large")
                "ask" -> if (!askToShrink()) return explain("canceled")
            }
            image = pictures.load(address, true)
        }
        return when (image) {
            is Loaded.Png -> Native.sendImage(image.bytes, copied ?: 0)
            Loaded.TooLarge -> explain("too_large")
            Loaded.Unreadable -> explain("other")
        }
    }

    private fun explain(problem: String) =
        Native.send(parcel(text = null, other = problem).toString())

    /** Waits for the answer. Leaving the window means no. */
    private fun askToShrink(): Boolean {
        val question = JSONObject(Native.aboutLargeImage())
        runOnUiThread { if (isDestroyed) answers.offer(false) else ask(question) }
        return answers.take()
    }

    private fun ask(question: JSONObject) {
        findViewById<View>(R.id.busy).visibility = View.GONE
        show(R.id.title, question.getString("title"))
        show(R.id.body, question.getString("body"))
        show(R.id.remember, question.getString("remember"))
        for ((id, name, shrink) in listOf(
            Triple(R.id.yes, "yes", true),
            Triple(R.id.no, "no", false),
        )) {
            show(id, question.getString(name))
            findViewById<Button>(id).setOnClickListener {
                if (findViewById<CheckBox>(R.id.remember).isChecked) {
                    Native.rememberLargeImages(shrink)
                }
                for (part in listOf(R.id.title, R.id.body, R.id.remember, R.id.yes, R.id.no)) {
                    findViewById<View>(part).visibility = View.GONE
                }
                findViewById<View>(R.id.busy).visibility = View.VISIBLE
                answers.offer(shrink)
            }
        }
    }

    private fun show(receipt: JSONObject) {
        findViewById<View>(R.id.busy).visibility = View.GONE
        // It never says what was copied (S34).
        Log.i(TAG, "the result: ${receipt.getString("title")}")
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
