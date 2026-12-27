package net.brawlonline.tauri

import android.app.Dialog
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.google.android.material.dialog.MaterialAlertDialogBuilder
import java.util.concurrent.CompletableFuture

/** The launcher's message boxes (app/src/mobile/android/message_box.rs), as iOS's Alert.swift: a dialog over the launcher. */
object Alert {
  private val main = Handler(Looper.getMainLooper())
  /** What is on the launcher's screen, on the main thread: it goes, answered, with the activity. */
  private val shown = mutableSetOf<Dialog>()

  /**
   * The index of the button pressed, waited for: never on the main thread. `buttons`: one label a line. `places`: the
   * indexes of the dialog's positive, negative and neutral button, -1 for none; empty: a column of buttons.
   * `cancel`: the answer for a box left with Back, or that can't be shown.
   */
  @JvmStatic
  fun show(title: String, message: String, buttons: String, places: IntArray, cancel: Int): Int {
    val answer = CompletableFuture<Int>()
    val labels = buttons.split('\n')
    onScreen({ answer.complete(cancel) }) { activity ->
      val box = MaterialAlertDialogBuilder(activity).setTitle(title)
      if (places.isNotEmpty()) {
        val (positive, negative, neutral) = places.toList()
        box.setMessage(message)
        if (positive >= 0) box.setPositiveButton(labels[positive]) { _, _ -> answer.complete(positive) }
        if (negative >= 0) box.setNegativeButton(labels[negative]) { _, _ -> answer.complete(negative) }
        if (neutral >= 0) box.setNeutralButton(labels[neutral]) { _, _ -> answer.complete(neutral) }
        box.create()
      } else {
        // (One view that scrolls: a phone on its side is not tall.)
        val edge = (24 * activity.resources.displayMetrics.density).toInt()
        val column = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
        column.addView(TextView(activity).apply { text = message; setPadding(edge, edge / 2, edge, edge / 2) })
        val dialog = box.setView(ScrollView(activity).apply { addView(column) }).create()
        labels.forEachIndexed { index, label ->
          val button = Button(activity, null, android.R.attr.borderlessButtonStyle).apply { text = label }
          button.setOnClickListener {
            answer.complete(index)
            dialog.dismiss()
          }
          column.addView(button)
        }
        dialog
      }.apply { setCanceledOnTouchOutside(false) }
    }
    return answer.get()
  }

  /** Shows what `make` makes over the launcher. `gone` once it is no longer there, or can't be. Any thread. */
  fun onScreen(gone: () -> Unit, make: (MainActivity) -> Dialog) {
    main.post {
      val activity = MainActivity.current
      if (activity == null || activity.isFinishing) {
        Log.w("BrawlOnline", "Alert: the launcher has no screen")
        return@post gone()
      }
      try {
        val dialog = make(activity)
        dialog.setOnDismissListener {
          shown.remove(dialog)
          gone()
        }
        dialog.show()
        shown.add(dialog)
      } catch (e: RuntimeException) {
        Log.e("BrawlOnline", "Alert: not shown", e)
        gone()
      }
    }
  }

  /** The activity goes. */
  fun dismissAll() = shown.toList().forEach { it.dismiss() }
}
