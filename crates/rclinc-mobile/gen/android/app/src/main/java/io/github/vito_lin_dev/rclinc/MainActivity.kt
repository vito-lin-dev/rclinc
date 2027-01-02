package io.github.vito_lin_dev.rclinc

import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.webkit.WebSettings
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

/** The only window. What is in it comes from the part in Rust. */
class MainActivity : TauriActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        if (BuildConfig.DEBUG) {
            intent.getStringExtra("self_test")?.let(Native::selfTest)
        }
        val light = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
        enableEdgeToEdge(light, light)
        super.onCreate(savedInstanceState)
        keepClear(findViewById(android.R.id.content))
    }

    /** Nothing of the page is below the bars of the system, the camera or the keyboard. */
    private fun keepClear(content: View) {
        ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
            val covered = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or
                    WindowInsetsCompat.Type.displayCutout() or
                    WindowInsetsCompat.Type.ime(),
            )
            view.setPadding(covered.left, covered.top, covered.right, covered.bottom)
            WindowInsetsCompat.CONSUMED
        }
    }

    /** The page keeps nothing (S21) and gets at nothing (S22). */
    override fun onWebViewCreate(webView: WebView) {
        webView.settings.apply {
            domStorageEnabled = false
            cacheMode = WebSettings.LOAD_NO_CACHE
            allowFileAccess = false
            allowContentAccess = false
            setGeolocationEnabled(false)
            javaScriptCanOpenWindowsAutomatically = false
            mediaPlaybackRequiresUserGesture = true
        }
    }
}
