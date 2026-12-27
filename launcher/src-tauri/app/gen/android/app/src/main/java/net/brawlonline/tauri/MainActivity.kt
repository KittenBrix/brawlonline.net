package net.brawlonline.tauri

import android.content.Intent
import android.os.Bundle
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  companion object {
    /** The launcher's screen, for what shows over it (Alert.kt). Of the main thread. */
    var current: MainActivity? = null
      private set
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    current = this
    FilePicker.register(this)
    LauncherStart.prepare(this) // super.onCreate starts the Rust side.
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // Back: the page's history, else the home screen with the app alive, as a home screen does. Finishing the activity
    // here ended in Rust's window-destroyed quit with the process still running (an abort in a destroyed mutex).
    onBackPressedDispatcher.addCallback(
      this,
      object : OnBackPressedCallback(true) {
        override fun handleOnBackPressed() {
          val page = launcherPage
          if (page != null && page.canGoBack()) page.goBack() else moveTaskToBack(true)
        }
      },
    )
    // The system bars and the camera cut-out, as iOS's safe area: the page pads its body by them (viewport.js).
    val density = resources.displayMetrics.density.toDouble()
    ViewCompat.setOnApplyWindowInsetsListener(findViewById(android.R.id.content)) { _, windowInsets ->
      val bars = windowInsets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      Native.insets(bars.top / density, bars.left / density, bars.bottom / density, bars.right / density)
      windowInsets
    }
  }

  override fun onDestroy() {
    Alert.dismissAll()
    // (Made again, the new one gets the picker's answer.)
    if (isFinishing) FilePicker.cancel()
    if (current === this) current = null
    launcherPage = null
    super.onDestroy()
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    if (BuildConfig.DEBUG) {
      FakeEngine.onIntent(intent)
      TryBox.onIntent(intent)
    }
  }

  /** The launcher's page, for Back. */
  private var launcherPage: WebView? = null

  override fun onWebViewCreate(webView: WebView) {
    launcherPage = webView
    if (BuildConfig.DEBUG) TryBox.page = webView
    // The page's width and scale are its viewport's (app/src/mobile/viewport.js), which a web view ignores
    // without this.
    webView.settings.useWideViewPort = true
  }
}
