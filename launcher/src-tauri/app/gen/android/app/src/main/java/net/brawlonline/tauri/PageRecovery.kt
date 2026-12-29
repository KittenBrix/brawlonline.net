package net.brawlonline.tauri

import android.os.SystemClock
import android.util.Log
import android.view.ViewGroup
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebView

/**
 * Android ends the page's process first when memory is short (a game was open), and the whole app with it unless the
 * page's owner answers for it. The web view's client asks here (scripts/build-rust.sh adds the call to wry's): the
 * activity is made again, as at a change of the phone's settings, which wry answers with a new page of the same launcher.
 * The Rust side, its connection and a running game go on.
 */
object PageRecovery {
  private const val MOST = 3
  private const val WITHIN_MS = 60_000L
  private val times = ArrayDeque<Long>()

  /** On the main thread. false: Android ends the app, as it would have. */
  @JvmStatic
  fun gone(page: WebView, detail: RenderProcessGoneDetail): Boolean {
    val now = SystemClock.elapsedRealtime()
    while (times.isNotEmpty() && now - times.first() > WITHIN_MS) times.removeFirst()
    val activity = MainActivity.current
    Log.w("BrawlOnline", "PageRecovery: the page's process ${if (detail.didCrash()) "crashed" else "was ended for its memory"}")
    // (A page that ends its process each time would be made again for ever.)
    if (activity == null || times.size >= MOST) return false
    times.addLast(now)
    (page.parent as? ViewGroup)?.removeView(page)
    activity.pageGone()
    page.destroy()
    activity.recreate()
    return true
  }
}
