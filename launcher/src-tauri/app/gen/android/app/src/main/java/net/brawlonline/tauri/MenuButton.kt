package net.brawlonline.tauri

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.view.View
import android.widget.RelativeLayout
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import net.brawlonline.emissary.TouchLayout

/**
 * The button that opens the game's own menu, on every screen of a game: with the on-screen controller, with a real one,
 * and in a replay. It looks like the controller's START. It is a view of its own size, over the controller, so that the
 * fingers beside it stay the controller's.
 */
@SuppressLint("ViewConstructor") // Never from a layout file.
class MenuButton(context: Context, open: () -> Unit) : View(context) {
  private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x58EEEEEE }
  private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; color = 0xC8EEEEEE.toInt() }
  private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    textAlign = Paint.Align.CENTER
    typeface = Typeface.DEFAULT_BOLD
    color = 0xF0EEEEEE.toInt()
  }
  private val shape = RectF()
  private var margin = 0f // Around the shape, for the finger.

  init {
    contentDescription = "Menu"
    isFocusable = false // Keys and controllers stay the game's.
    isSoundEffectsEnabled = false
    setOnClickListener { open() }
  }

  /**
   * Its place on a screen of this size, in the units of TouchControls.java's layout: beside L on a wide screen, under
   * START on an upright one, and in the top right corner without the [controller].
   */
  fun place(width: Int, height: Int, controller: Boolean) {
    if (width <= 0 || height <= 0) return
    val game = if (controller) TouchLayout.gameHeight(width, height) else null
    val u = if (game != null) min(width / 100f, (height - game) / 150f) else min(width, height) / 100f
    val w = (if (game != null) 18 else 16) * u
    val h = (if (game != null) 7 else 6) * u
    val (x, y) = when {
      game != null -> Pair((width - w) / 2, game + 16 * u) // START ends at 13.
      controller -> Pair(30 * u, 5.5f * u) // L is from 4 to 26, and 9 high from 4.
      else -> Pair(width - 4 * u - w, 4 * u)
    }
    margin = 2 * u
    shape.set(margin, margin, margin + w, margin + h)
    stroke.strokeWidth = max(2f, 0.45f * u)
    stroke.setShadowLayer(0.6f * u, 0f, 0f, 0x90000000.toInt())
    text.textSize = 3.5f * u
    text.setShadowLayer(0.8f * u, 0f, 0f, 0xC0000000.toInt())
    layoutParams = RelativeLayout.LayoutParams((w + 2 * margin).roundToInt(), (h + 2 * margin).roundToInt()).apply {
      addRule(RelativeLayout.ALIGN_PARENT_LEFT) // Also where the language reads from the right.
      leftMargin = (x - margin).roundToInt()
      topMargin = (y - margin).roundToInt()
    }
    invalidate()
  }

  override fun drawableStateChanged() {
    super.drawableStateChanged()
    invalidate() // Filled while it is held.
  }

  override fun onDraw(canvas: Canvas) {
    val corner = shape.height() / 2
    if (isPressed) canvas.drawRoundRect(shape, corner, corner, fill)
    canvas.drawRoundRect(shape, corner, corner, stroke)
    canvas.drawText("MENU", shape.centerX(), shape.centerY() - (text.descent() + text.ascent()) / 2, text)
  }
}
