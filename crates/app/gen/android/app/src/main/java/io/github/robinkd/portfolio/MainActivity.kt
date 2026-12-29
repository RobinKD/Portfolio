package io.github.robinkd.portfolio

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  private var page: WebView? = null
  private val question =
    registerForActivityResult(ActivityResultContracts.RequestPermission()) {
      tellPage("alertpermission")
    }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    keepClearOfSystemBars(findViewById(android.R.id.content))
  }

  /** From now on, the page checks the alerts and shows those that are reached. */
  override fun onStart() {
    super.onStart()
    isInFront = true
    AlertJob.leaveToPage()
  }

  override fun onStop() {
    isInFront = false
    super.onStop()
  }

  /** The user tapped a notification while the application was open behind. */
  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    if (intent.action == SHOW_ALERTS) tellPage("alertopened")
  }

  /** Called before the page is loaded. */
  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    page = webView
    webView.addJavascriptInterface(SystemBars(), "systemBars")
    webView.addJavascriptInterface(AlertChecks(), "alertChecks")
    webView.addJavascriptInterface(MoodPage(), "moodPage")
  }

  private fun tellPage(event: String) {
    page?.evaluateJavascript("dispatchEvent(new Event('$event'))", null)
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

  /** The same for the checks of the alerts in the background, in ui/src/lib/background.svelte.ts. */
  inner class AlertChecks {
    @JavascriptInterface fun allowed() = AlertNotifications.areAllowed(this@MainActivity)

    /** Asks the user, or opens the settings of Android once it no longer lets us ask. */
    @JavascriptInterface
    fun allow() {
      runOnUiThread {
        if (canAsk()) {
          getPreferences(MODE_PRIVATE).edit().putBoolean(ASKED, true).apply()
          question.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else {
          try {
            startActivity(AlertNotifications.settings(this@MainActivity))
          } catch (_: ActivityNotFoundException) {
            // The user can still find them by hand, as the page says.
          }
        }
      }
    }

    /** With the name of the notifications in the settings of Android. */
    @JavascriptInterface
    fun start(name: String) {
      AlertNotifications.name(this@MainActivity, name)
      AlertJob.schedule(this@MainActivity)
    }

    @JavascriptInterface fun stop() = AlertJob.cancel(this@MainActivity)

    @JavascriptInterface fun seen(alert: String) = AlertNotifications.remove(this@MainActivity, alert)
  }

  /** The page of CNN about the mood of the market, for ui/src/lib/android.ts, which names no address. */
  inner class MoodPage {
    /** In the browser of the user. Returns false without one. */
    @JavascriptInterface
    fun open(): Boolean {
      val view = Intent(Intent.ACTION_VIEW, Uri.parse(FEAR_AND_GREED))
      return try {
        startActivity(view.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        true
      } catch (_: ActivityNotFoundException) {
        false
      }
    }
  }

  /** Before Android 13, there is nothing to ask. Later, it ignores a question after two refusals. */
  private fun canAsk(): Boolean {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return false
    val permission = Manifest.permission.POST_NOTIFICATIONS
    if (checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) return false
    return !getPreferences(MODE_PRIVATE).getBoolean(ASKED, false) ||
      shouldShowRequestPermissionRationale(permission)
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

  companion object {
    /** What a notification asks for. */
    const val SHOW_ALERTS = "io.github.robinkd.portfolio.SHOW_ALERTS"

    /** The same as in crates/app/src/links.rs. */
    private const val FEAR_AND_GREED = "https://edition.cnn.com/markets/fear-and-greed"

    private const val ASKED = "asked for notifications"

    /** Read and written by the main thread only. */
    var isInFront = false
      private set
  }
}
