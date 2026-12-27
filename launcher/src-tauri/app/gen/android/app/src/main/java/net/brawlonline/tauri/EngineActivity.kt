package net.brawlonline.tauri

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Bundle
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import kotlin.concurrent.thread

/** The client's library in the game's process, behind engine-abi/ppo_engine.h (app/src/mobile/android/engine_process.rs). */
object EngineProcess {
  /** Hears the game's end, once, from a thread of the client's. */
  @Volatile var onEnd: (Int) -> Unit = {}

  init {
    System.loadLibrary("brawl_online_launcher_lib")
  }

  /** The game's screen, or null: nothing draws in the one before any more. */
  @JvmStatic external fun setSurface(surface: Surface?)

  /** null: the game is on its way. Else why it isn't. */
  @JvmStatic external fun start(library: String, dataDir: String, runtimeDir: String, touch: Boolean): String?

  @JvmStatic external fun stop(): Boolean

  @JvmStatic fun ended(code: Int) = onEnd(code)
}

/**
 * A game's screen, in a process of its own (":game") that lives for one game: EngineHost.kt starts it. It is a task of
 * its own too, so the player can go to the launcher and back while they play. (SdlEngineActivity.kt: for a client whose
 * library is an SDL program.)
 */
class EngineActivity : Activity(), SurfaceHolder.Callback {
  private lateinit var link: GameLink
  private var hasScreen = false

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    // (While the client is called there is nothing to end yet: startGame does it then.)
    link = GameLink(this, onWanted = ::startGame, onStop = { EngineProcess.stop() })
    window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    val view = SurfaceView(this)
    view.holder.addCallback(this)
    setContentView(view)
    hideBars()
    EngineProcess.onEnd = { code -> runOnUiThread { link.leave(code) } }
    link.connect()
  }

  /** Again each time the player comes back to the game. */
  override fun surfaceCreated(holder: SurfaceHolder) = EngineProcess.setSurface(holder.surface)

  override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
    hasScreen = true
    startGame()
  }

  override fun surfaceDestroyed(holder: SurfaceHolder) {
    hasScreen = false
    EngineProcess.setSurface(null)
  }

  /** Once there is both a screen and a launcher that wants the game. */
  private fun startGame() {
    if (!link.wanted || !hasScreen || link.playing || link.leaving) return
    link.playing = true
    val library = intent.getStringExtra(GameLink.LIBRARY).orEmpty()
    val dataDir = intent.getStringExtra(GameLink.DATA_DIR).orEmpty()
    val runtimeDir = intent.getStringExtra(GameLink.RUNTIME_DIR).orEmpty()
    val touch = intent.getBooleanExtra(GameLink.TOUCH, true)
    // (A client's library is large, and its start may take a while.)
    thread(name = "game-start") {
      val error = try {
        @SuppressLint("UnsafeDynamicallyLoadedCode") // The versions' store checked it, and keeps it read-only.
        System.load(library)
        EngineProcess.start(library, dataDir, runtimeDir, touch)
      } catch (e: LinkageError) {
        e.message ?: e.toString()
      } catch (e: RuntimeException) {
        e.message ?: e.toString()
      }
      link.started(error)
      if (error != null) runOnUiThread { link.leave(null) } else if (link.stopped) EngineProcess.stop()
    }
  }

  /** Back is easily touched by mistake in a game, so it ends nothing: the launcher comes to the front. */
  @Deprecated("Deprecated in Java")
  @SuppressLint("MissingSuperCall")
  override fun onBackPressed() = link.showLauncher()

  override fun onResume() {
    super.onResume()
    link.visible = true
  }

  override fun onPause() {
    link.visible = false
    super.onPause()
  }

  /** The player removed the game from the list of apps, or the system took its screen away: it can't go on. */
  override fun onDestroy() {
    super.onDestroy()
    if (!link.leaving) link.stopGame()
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus) hideBars()
  }

  @Suppress("DEPRECATION") // setDecorFitsSystemWindows: Android 15 and later do it by themselves.
  private fun hideBars() {
    window.setDecorFitsSystemWindows(false)
    window.attributes = window.attributes.apply { layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS }
    window.insetsController?.run {
      systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
      hide(WindowInsets.Type.systemBars())
    }
  }
}
