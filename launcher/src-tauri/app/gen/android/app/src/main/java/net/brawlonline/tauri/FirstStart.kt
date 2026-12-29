package net.brawlonline.tauri

import android.app.ActivityManager
import android.content.Context
import android.os.Build
import android.util.Log
import java.io.File
import java.io.IOException

/**
 * A low-end phone that is new to the app starts Emissary at 720p instead of its 1080p, as in the older app
 * (GameActivity.java lowTierResolution, EmissaryRecomp). Only while the player's Config.toml has no resolution, so a choice in
 * the game's graphics settings always stays, and only on the app's first install.
 */
object FirstStart {
  private val RESOLUTION = Regex("""(?m)^\s*resolution_multiplier\s*=""")
  private val VIDEO = Regex("""(?m)^[ \t]*\[video][ \t]*\r?$""")

  fun prepare(context: Context, config: File) {
    try {
      val text = if (config.exists()) config.readText() else ""
      if (RESOLUTION.containsMatchIn(text) || !firstInstall(context) || !lowEnd(context)) return
      config.writeText(at720p(text))
      Log.i(GameLink.TAG, "FirstStart: a low-end phone's first start: 720p")
    } catch (e: IOException) {
      Log.w(GameLink.TAG, "FirstStart: the resolution stays", e)
    }
  }

  /** `text` has no resolution_multiplier. */
  fun at720p(text: String): String {
    val line = "resolution_multiplier = 1.5"
    val video = VIDEO.find(text)
    if (video != null) return text.replaceRange(video.range.last + 1, video.range.last + 1, "\n$line")
    return (if (text.isBlank()) "" else text.trimEnd() + "\n\n") + "[video]\n$line\n"
  }

  private fun firstInstall(context: Context) =
    context.packageManager.getPackageInfo(context.packageName, 0).run { firstInstallTime == lastUpdateTime }

  /** By Android's own measures: no media performance class and under 6 GB of memory, or its low-memory mark. */
  private fun lowEnd(context: Context): Boolean {
    val manager = context.getSystemService(ActivityManager::class.java)
    if (manager.isLowRamDevice) return true
    val memory = ActivityManager.MemoryInfo().also(manager::getMemoryInfo)
    val rated = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && Build.VERSION.MEDIA_PERFORMANCE_CLASS >= Build.VERSION_CODES.S
    return !rated && memory.totalMem < 6_000_000_000L
  }
}
