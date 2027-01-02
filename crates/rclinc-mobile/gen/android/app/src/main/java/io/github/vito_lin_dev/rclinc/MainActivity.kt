package io.github.vito_lin_dev.rclinc

import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.view.WindowManager
import android.webkit.WebSettings
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

/** The only window. What is in it comes from the part in Rust. */
class MainActivity : TauriActivity() {
    private val phone get() = (application as RclincApp).phone
    private var wanted: Permit? = null
    private var next: Intent? = null
    private val question = registerForActivityResult(RequestPermission()) { isGiven ->
        wanted?.let {
            val explains = shouldShowRequestPermissionRationale(it.permission)
            phone.permits.afterAsking(it, isGiven, explains)
        }
        wanted = null
        Native.changed()
        next?.takeIf { isGiven }?.let(::startActivity)
        next = null
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        if (BuildConfig.DEBUG) {
            intent.getStringExtra("self_test")?.let {
                if (it == "lose_key") {
                    KeyVault.forget()
                }
                Native.selfTest(it)
            }
            intent.getStringExtra("copy")?.let {
                phone.clipboard.copyAsOther(it, intent.getBooleanExtra("private", false))
            }
        }
        // The system must not take pictures of what was copied, such as for the recent apps (S33).
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        val light = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
        enableEdgeToEdge(light, light)
        super.onCreate(savedInstanceState)
        keepClear(findViewById(android.R.id.content))
    }

    override fun onStart() {
        super.onStart()
        phone.appear(this)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        phone.focus(hasFocus)
    }

    override fun onStop() {
        phone.disappear()
        super.onStop()
    }

    /** Lets the system ask. The page has explained the reason before. */
    internal fun ask(permit: Permit) {
        if (wanted == null) {
            wanted = permit
            phone.permits.beforeAsking(shouldShowRequestPermissionRationale(permit.permission))
            question.launch(permit.permission)
        }
    }

    /** Opens another window of this app that needs a [permit], if the user agrees. */
    internal fun askAndOpen(permit: Permit, window: Intent) {
        if (phone.permits.isGiven(permit)) {
            startActivity(window)
        } else if (wanted == null) {
            next = window
            ask(permit)
        }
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
