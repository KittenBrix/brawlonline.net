package net.brawlonline.tauri

import android.content.Intent
import android.os.Bundle
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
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
    // Back follows what the page shows, not the web view's history (the router mixes push and replace, so the history is
    // not the screens' order): the page (shared/back.ts) closes the top window or goes up a level and answers true; at
    // the front menu it answers false and the app goes to the home screen, as a home screen does. Finishing the
    // activity here ended in Rust's window-destroyed quit with the process still running (an abort in a destroyed mutex).
    onBackPressedDispatcher.addCallback(
      this,
      object : OnBackPressedCallback(true) {
        override fun handleOnBackPressed() {
          val page = launcherPage
          if (page == null) {
            moveTaskToBack(true)
          } else {
            page.evaluateJavascript("window.__ppoBack ? window.__ppoBack() : false") { handled ->
              if (handled != "true") moveTaskToBack(true)
            }
          }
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

  /**
   * Controllers move the launcher's menus through the page's own controller mode (src/renderer/lib/controller), which
   * reads them with the web view's Gamepad API. The web view hears of a controller only while it has the focus, which it
   * loses to nothing in particular (a dialog, no touch yet), so it is given it.
   */
  private fun focusPage(source: Int) {
    val isPad = source and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD ||
      source and InputDevice.SOURCE_JOYSTICK == InputDevice.SOURCE_JOYSTICK
    launcherPage?.takeIf { isPad && !it.hasFocus() }?.requestFocus()
  }

  override fun dispatchKeyEvent(event: KeyEvent): Boolean {
    focusPage(event.source)
    // B that the page does not take (controller mode is off) would become Android's Back, and leave the app.
    return super.dispatchKeyEvent(event) || event.keyCode == KeyEvent.KEYCODE_BUTTON_B
  }

  override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
    focusPage(event.source)
    return super.dispatchGenericMotionEvent(event)
  }

  /** The launcher's page, for Back and the controllers. */
  private var launcherPage: WebView? = null

  /** Its process ended (PageRecovery.kt). */
  fun pageGone() {
    launcherPage = null
  }

  override fun onWebViewCreate(webView: WebView) {
    launcherPage = webView
    if (BuildConfig.DEBUG) TryBox.page = webView
    // The page's width and scale are its viewport's (app/src/mobile/viewport.js), which a web view ignores
    // without this.
    webView.settings.useWideViewPort = true
  }
}
