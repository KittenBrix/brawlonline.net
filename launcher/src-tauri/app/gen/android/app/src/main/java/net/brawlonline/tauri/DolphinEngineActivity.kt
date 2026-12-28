package net.brawlonline.tauri

import android.app.Activity
import android.app.Application
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.system.Os
import android.util.Log
import java.io.File
import java.io.IOException
import java.nio.file.Files
import org.json.JSONObject

/**
 * The app's own Dolphin, when it was built in (-Pdolphin: dolphin.gradle.kts, scripts/stage-dolphin.sh): a process of its
 * own (":dolphin"), as a game's (EngineActivity.kt), whose task has this empty screen at the bottom. Dolphin's screens
 * open over it, and once they are all gone, so is the process. The start is a DolphinStart of the Rust side
 * (crates/engine_seam/src/dolphin.rs).
 *
 * Dolphin's classes are named, not used: this one is in every build of the app, and Dolphin is not.
 */
class DolphinEngineActivity : Activity() {
  private lateinit var link: GameLink
  private val handler = Handler(Looper.getMainLooper())

  /** Dolphin's screens there are, the ones that are closing too. */
  private val screens = mutableSetOf<Activity>()
  private var front = false
  private var frontSince = 0L

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    link = GameLink(this, onWanted = ::open, onStop = ::stopDolphin)
    application.registerActivityLifecycleCallbacks(watch)
    link.connect()
  }

  private fun open() {
    if (link.playing || link.leaving) return
    link.playing = true
    try {
      val start = JSONObject(intent.getStringExtra(START).orEmpty())
      start.optJSONObject("env")?.let { env -> env.keys().forEach { Os.setenv(it, env.getString(it), true) } }
      startActivity(screenFor(start))
    } catch (e: Exception) {
      link.started(e.message ?: e.toString())
      link.leave(null)
    }
  }

  private fun screenFor(start: JSONObject): Intent {
    val screen = Intent()
    when (val name = start.getString("screen")) {
      "main" -> return screen.setClassName(this, "org.dolphinemu.dolphinemu.ui.main.MainActivity")
      "controllers" -> return screen.setClassName(this, "$HOST.DolphinControllersActivity")
      "card", "disc" -> screen.setClassName(this, "$HOST.DolphinPlayActivity")
      else -> throw IOException("Dolphin has no screen $name.")
    }
    fun give(extra: String, key: String) {
      if (start.has(key)) screen.putExtra("$HOST.$extra", start.getString(key))
    }
    give("CONFIG", "config")
    if (start.getString("screen") == "disc") {
      give("GAME", "boot")
    } else {
      give("BOOT", "boot")
      give("DISC", "disc")
      give("CARD", "card")
      give("CARD_LIST", "cardList")
      give("REPLAY_COMM", "comm")
      give("ROOM", "room")
    }
    return screen
  }

  /** The game ends as from Dolphin's own menu, which saves what there is to save. */
  private fun stopDolphin() {
    if (screens.none { it.javaClass.name == GAME && !it.isFinishing }) return link.leave(0)
    try {
      Class.forName("org.dolphinemu.dolphinemu.NativeLibrary").getMethod("StopEmulation").invoke(null)
    } catch (e: ReflectiveOperationException) {
      Log.e(GameLink.TAG, "Dolphin can't be asked to stop", e)
      link.leave(0)
    }
  }

  /**
   * Over when this screen is in front and stays there. (Between Dolphin's screens it may be, for a moment.) A closing
   * screen is waited for, but not for long: the system may take its time to end it.
   */
  private val look = object : Runnable {
    override fun run() {
      if (!front || !link.playing || link.leaving) return
      val waited = SystemClock.elapsedRealtime() - frontSince
      val open = screens.any { !it.isFinishing }
      if (!open && (screens.isEmpty() && waited >= SETTLE_MS || waited >= CLOSE_MS)) {
        link.leave(0)
      } else {
        handler.postDelayed(this, SETTLE_MS)
      }
    }
  }

  private val watch = object : Application.ActivityLifecycleCallbacks {
    override fun onActivityCreated(activity: Activity, state: Bundle?) {
      if (activity === this@DolphinEngineActivity) return
      if (screens.isEmpty() && !link.stopped) link.started(null)
      screens += activity
    }

    override fun onActivityResumed(activity: Activity) {
      link.visible = true
      front = activity === this@DolphinEngineActivity
      if (front) {
        frontSince = SystemClock.elapsedRealtime()
        handler.removeCallbacks(look)
        handler.postDelayed(look, SETTLE_MS)
      }
    }

    override fun onActivityPaused(activity: Activity) {
      link.visible = false
      if (activity === this@DolphinEngineActivity) front = false
    }

    override fun onActivityDestroyed(activity: Activity) {
      screens -= activity
    }

    override fun onActivityStarted(activity: Activity) = Unit
    override fun onActivityStopped(activity: Activity) = Unit
    override fun onActivitySaveInstanceState(activity: Activity, state: Bundle) = Unit
  }

  /** The player removed it from the list of apps. */
  override fun onDestroy() {
    super.onDestroy()
    if (isFinishing && !link.leaving) link.leave(0)
  }

  companion object {
    const val START = "start"
    private const val HOST = "net.brawlonline.emissary.dolphin"
    private const val GAME = "org.dolphinemu.dolphinemu.activities.EmulationActivity"
    private const val SETTLE_MS = 500L
    private const val CLOSE_MS = 4000L

    /**
     * In the launcher's process, before Dolphin's own starts, which reads its User folder's place then
     * (EmissaryRecomp's BrawlOnlineApplication: files/data/User): it is the one that the launcher names.
     */
    fun useFolder(files: File, user: File) {
      val place = File(files, "data/User").toPath()
      Files.createDirectories(place.parent)
      Files.createDirectories(user.toPath())
      // (This takes a link away, not what it names, and throws at a folder with something in it.)
      Files.deleteIfExists(place)
      Files.createSymbolicLink(place, user.toPath())
    }
  }
}
