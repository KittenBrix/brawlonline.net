package net.brawlonline.tauri

import android.os.Handler
import android.os.Looper
import android.view.WindowManager
import com.google.android.material.dialog.MaterialAlertDialogBuilder
import com.google.android.material.progressindicator.LinearProgressIndicator
import java.util.concurrent.CancellationException

/** Work that takes a while (a disc image to copy has gigabytes) shows how far it is, and can be stopped. */
class Progress(title: String) {
  private val main = Handler(Looper.getMainLooper())
  /** 0: not known. */
  @Volatile var total = 0L
  private var done = 0L
  private var percent = -1
  @Volatile private var stopped = false
  // Of the main thread.
  private var over = false
  private var bar: LinearProgressIndicator? = null
  private var close: (() -> Unit)? = null

  init {
    main.postDelayed({ if (!over) show(title) }, 400)
  }

  private fun show(title: String) = Alert.onScreen({ close = null }) { activity ->
    val bar = LinearProgressIndicator(activity).apply {
      isIndeterminate = total == 0L
      val edge = (24 * resources.displayMetrics.density).toInt()
      setPadding(edge, edge, edge, 0)
    }
    val dialog = MaterialAlertDialogBuilder(activity).setTitle(title).setView(bar)
      .setNegativeButton("Cancel") { _, _ -> stopped = true }.setCancelable(false).create()
    // A phone that sleeps may hold the copy up.
    dialog.window?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    this.bar = bar
    close = dialog::dismiss
    if (over) main.post { dialog.dismiss() }
    dialog
  }

  fun check() {
    if (stopped) throw CancellationException()
  }

  fun add(bytes: Int) {
    check()
    done += bytes
    val now = if (total > 0) (done * 100 / total).toInt() else return
    if (now == percent) return
    percent = now
    main.post { bar?.setProgressCompat(now, false) }
  }

  fun end() {
    main.post {
      over = true
      close?.invoke()
    }
  }
}
