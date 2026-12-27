package net.brawlonline.emissary

import android.content.Context
import android.view.View

/** What SdlEngineActivity.kt asks of TouchControls.java (scripts/stage-sdl.sh), which only its own package may. */
object TouchLayout {
  fun controls(context: Context, game: View): View = TouchControls(context, game)

  /** The game's height on an upright phone, where the controls are below it; null: it has the whole screen. */
  fun gameHeight(width: Int, height: Int): Int? = if (TouchControls.isPortrait(width, height)) TouchControls.portraitGameHeight(height) else null
}
