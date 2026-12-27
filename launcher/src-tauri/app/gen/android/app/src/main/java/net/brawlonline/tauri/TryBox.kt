package net.brawlonline.tauri

import android.content.Intent
import android.webkit.WebView

/**
 * Debug builds only: a message box, the app's update, and the game client's pack, by hand
 * (app/src/mobile/android/try_box.rs and try_engine.rs say how).
 */
object TryBox {
  /** The launcher's page, for its own calls. */
  var page: WebView? = null

  fun onIntent(intent: Intent) {
    intent.getStringExtra("tryBox")?.let { show(it, intent.getIntExtra("cancel", 0)) }
    intent.getStringExtra("tryUpdate")?.let(::update)
    intent.getStringExtra("tryEngine")?.let {
      engine(it)
      if (it == "launch") page?.evaluateJavascript("void window.launcher.dolphin.launchNetplayDolphin({ bootGame: true })", null)
    }
  }

  @JvmStatic private external fun show(buttons: String, cancel: Int)
  @JvmStatic private external fun update(list: String)
  @JvmStatic private external fun engine(what: String)
}
