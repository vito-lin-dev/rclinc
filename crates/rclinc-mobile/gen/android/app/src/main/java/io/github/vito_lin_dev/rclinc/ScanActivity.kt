package io.github.vito_lin_dev.rclinc

import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.util.Log
import android.util.Size
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowManager
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors

/**
 * Shows what the camera sees until there is a QR code in it. That is the only way for one to get
 * into the app (D89), and the page then asks whether to use it. No picture is kept.
 */
class ScanActivity : ComponentActivity() {
    private val reader = Executors.newSingleThreadExecutor()
    private var isDone = false
    private var seesAnything = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        val dark = SystemBarStyle.dark(Color.TRANSPARENT)
        enableEdgeToEdge(dark, dark)

        val preview = PreviewView(this)
        // A black bar for everything that is not the picture, so that it can be read anywhere.
        val hint = TextView(this).apply {
            text = intent.getStringExtra(HINT)
            textSize = 16f
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
        }
        val cancel = Button(this).apply {
            text = intent.getStringExtra(CANCEL)
            isAllCaps = false
            setOnClickListener { finish() }
        }
        val gap = (16 * resources.displayMetrics.density).toInt()
        val page = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setBackgroundColor(Color.BLACK)
            addView(hint, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                setMargins(gap, gap, gap, gap)
            })
            addView(preview, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(cancel, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                setMargins(gap, gap, gap, gap)
            })
        }
        ViewCompat.setOnApplyWindowInsetsListener(page) { view, insets ->
            val covered = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
            )
            view.setPadding(covered.left, covered.top, covered.right, covered.bottom)
            WindowInsetsCompat.CONSUMED
        }
        setContentView(page)
        open(preview)
    }

    override fun onDestroy() {
        reader.shutdown()
        super.onDestroy()
    }

    private fun open(preview: PreviewView) {
        val provider = ProcessCameraProvider.getInstance(this)
        provider.addListener({
            try {
                show(provider.get(), preview)
            } catch (problem: ExecutionException) {
                giveUp(problem)
            } catch (problem: IllegalArgumentException) {
                // There is no camera that could do this.
                giveUp(problem)
            } catch (problem: IllegalStateException) {
                giveUp(problem)
            }
        }, mainExecutor)
    }

    private fun show(cameras: ProcessCameraProvider, preview: PreviewView) {
        val picture = Preview.Builder().build()
        picture.surfaceProvider = preview.surfaceProvider
        val enough = ResolutionStrategy(
            Size(1280, 720),
            ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER,
        )
        val analysis = ImageAnalysis.Builder()
            .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
            .setResolutionSelector(
                ResolutionSelector.Builder().setResolutionStrategy(enough).build(),
            )
            .build()
        analysis.setAnalyzer(reader) { image -> image.use(::look) }
        val back = CameraSelector.DEFAULT_BACK_CAMERA
        // Some tablets only have one that looks at the user.
        val camera = if (cameras.hasCamera(back)) back else CameraSelector.DEFAULT_FRONT_CAMERA
        cameras.bindToLifecycle(this, camera, picture, analysis)
    }

    private fun look(image: ImageProxy) {
        if (!seesAnything) {
            seesAnything = true
            last = "works"
            Log.i(TAG, "the camera works")
        }
        val brightness = image.planes[0]
        val bytes = ByteArray(brightness.buffer.remaining())
        brightness.buffer.get(bytes)
        val text = Native.read(bytes, image.width, image.height, brightness.rowStride) ?: return
        runOnUiThread {
            if (!isDone && !isFinishing) {
                isDone = true
                Native.scanned(text)
                finish()
            }
        }
    }

    private fun giveUp(problem: Exception) {
        last = problem.toString()
        Native.notScanned(last)
        finish()
    }

    internal companion object {
        /** How the camera was the last time, for the page "Check". */
        @Volatile
        var last = ""
            private set

        private const val HINT = "hint"
        private const val CANCEL = "cancel"

        /** Both texts are in the language of the app, which can be another than the system's. */
        fun intent(context: Context, hint: String, cancel: String): Intent =
            Intent(context, ScanActivity::class.java).putExtra(HINT, hint).putExtra(CANCEL, cancel)
    }
}
