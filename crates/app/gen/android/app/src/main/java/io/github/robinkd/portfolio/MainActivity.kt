package io.github.robinkd.portfolio

import android.os.Bundle
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    keepClearOfSystemBars(findViewById(android.R.id.content))
  }

  /** Called before the page is loaded. */
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(SystemBars(), "systemBars")
  }

  /** What the page can ask for, in ui/src/lib/android.ts: its theme can differ from Android's. */
  inner class SystemBars {
    @JavascriptInterface
    fun show(isDark: Boolean) {
      runOnUiThread {
        val page = if (isDark) R.color.page_dark else R.color.page_light
        findViewById<View>(android.R.id.content).setBackgroundColor(getColor(page))
        WindowCompat.getInsetsController(window, window.decorView).apply {
          isAppearanceLightStatusBars = !isDark
          isAppearanceLightNavigationBars = !isDark
        }
      }
    }
  }

  /** Android draws the window behind its bars, the camera cutout and the keyboard. */
  private fun keepClearOfSystemBars(content: View) {
    val covered =
      WindowInsetsCompat.Type.systemBars() or
        WindowInsetsCompat.Type.displayCutout() or
        WindowInsetsCompat.Type.ime()
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val bars = insets.getInsets(covered)
      view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }
}
