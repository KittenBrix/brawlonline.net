package net.brawlonline.tauri

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.content.Intent
import android.os.Binder
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.os.RemoteException
import android.os.SystemClock
import android.util.Log
import java.io.File
import java.util.UUID
import kotlin.concurrent.thread
import org.json.JSONObject

/**
 * The launcher's side of a game in its own process (EngineActivity.kt): one at a time. The Rust side starts and stops
 * it here (app/src/mobile/android/engine_host.rs) and is told once how it ended, when its process is gone: only then
 * can the next one start.
 */
object EngineHost {
  private const val TAG = "BrawlOnline"
  /** The games' processes (the manifest's), one at a time. */
  private val PROCESSES = listOf(":game", ":dolphin")
  private const val START_MS = 30_000L
  /** A game that is still there so long after it was asked to end is ended with its process. (Emissary saves first: 12 s at most.) */
  private const val STOP_MS = 15_000L

  // The page's codes for a game that ended with none of its own (handle_dolphin_exit_code.ts).
  private const val CRASHED = 0xa0
  private const val NOT_RESPONDING = 0xa1
  /** Ended from outside: by the player in the system's list of apps, or by the system. The page says nothing then. */
  private const val KILLED = 0x89

  /** ours: this run of the launcher started it, so its end is told. */
  private class Session(val id: String, val ours: Boolean) {
    var game: IGame? = null
    var pid = 0
    var started = false
    var stopping = false
    var over = false
    var error: String? = null
    var code: Int? = null
  }

  private lateinit var context: Context
  private val lock = Object()
  private var session: Session? = null
  /** The last game's process, which the system may still list for a moment. */
  private var endedPid = 0

  /** Before the Rust side starts, and before a game's process comes. */
  fun prepare(context: Context) {
    this.context = context.applicationContext
  }

  /**
   * null: the game is on its way in its process. Else why it isn't. Waits for it, so never on the main thread.
   * sdl: the library is an SDL program (SdlEngineActivity.kt), else one with ppo_engine.h's table.
   */
  @JvmStatic
  fun start(sdl: Boolean, library: String, dataDir: String, runtimeDir: String, args: Array<String>, touch: Boolean): String? =
    start(
      Intent(context, if (sdl) SdlEngineActivity::class.java else EngineActivity::class.java)
        .putExtra(GameLink.LIBRARY, library)
        .putExtra(GameLink.DATA_DIR, dataDir)
        .putExtra(GameLink.RUNTIME_DIR, runtimeDir)
        .putExtra(GameLink.ARGS, args)
        .putExtra(GameLink.TOUCH, touch),
    )

  /** The same for the app's own Dolphin (DolphinEngineActivity.kt). start: a DolphinStart of the Rust side, as JSON. */
  @JvmStatic
  fun startDolphin(start: String): String? {
    if (running()) return "The game could not start: a game is already running."
    try {
      DolphinEngineActivity.useFolder(context.filesDir, File(JSONObject(start).getString("user")))
    } catch (e: Exception) {
      Log.e(TAG, "EngineHost: Dolphin's folder", e)
      return "Dolphin's folder could not be used."
    }
    return start(Intent(context, DolphinEngineActivity::class.java).putExtra(DolphinEngineActivity.START, start))
  }

  private fun start(intent: Intent): String? {
    val mine = Session(UUID.randomUUID().toString(), ours = true)
    synchronized(lock) {
      if (running()) return "The game could not start: a game is already running."
      session = mine
    }
    // (Its own task, and never an old activity in it: that would come with the last game's extras.)
    intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK).putExtra(GameLink.SESSION, mine.id)
    try {
      context.startActivity(intent)
    } catch (e: RuntimeException) {
      Log.e(TAG, "EngineHost: the game's activity", e)
      synchronized(lock) { session = null }
      return "The game's screen could not be opened."
    }
    synchronized(lock) {
      val until = SystemClock.elapsedRealtime() + START_MS
      while (!mine.started && !mine.over) {
        val left = until - SystemClock.elapsedRealtime()
        if (left <= 0) break
        lock.wait(left)
      }
      if (mine.started) return null
      if (mine.over) return mine.error ?: "The game ended as it started."
      // Given up on: it is turned away if it still comes.
      session = null
      if (mine.pid != 0) Process.killProcess(mine.pid)
      return mine.error ?: "The game did not start in time."
    }
  }

  /** Asks the game to end. false: nothing runs. */
  @JvmStatic
  fun stop(): Boolean {
    val (mine, game) = synchronized(lock) {
      val mine = session ?: return false
      mine.stopping = true
      mine to mine.game
    }
    // (One that has not come yet is asked when it does.)
    game?.let(::askToStop)
    Handler(Looper.getMainLooper()).postDelayed({
      synchronized(lock) {
        if (session === mine && mine.pid != 0) {
          Log.w(TAG, "EngineHost: the game does not end, its process ${mine.pid} is killed")
          Process.killProcess(mine.pid)
        }
      }
    }, STOP_MS)
    return true
  }

  /** A game runs, also one of an earlier run of the launcher that has not come back to this one yet. */
  @JvmStatic
  fun running(): Boolean = synchronized(lock) { session != null || (strays().isNotEmpty() && !endStrays()) }

  /** Whether an SDL library reads a disc image (EngineProbe.kt): its code, 0 for yes, or -1 without an answer. */
  @JvmStatic
  fun probeDisc(library: String, image: String): Int = EngineProbe.ask(context, library, image)

  /** Games' processes that no session here is for. */
  private fun strays(): List<Int> {
    val names = PROCESSES.map { context.packageName + it }
    val processes = context.getSystemService(ActivityManager::class.java).runningAppProcesses.orEmpty()
    return processes.filter { it.processName in names && it.pid != endedPid }.map { it.pid }
  }

  /**
   * When a game freezes or crashes, Android can start its process again with no game in it, and that one stays. Play said
   * "a game is already running" until the phone got rid of it, also after the launcher was closed and opened again. A real
   * game from an earlier run of the launcher still has its screen, so that one is left alone. true: they are gone.
   */
  private fun endStrays(): Boolean {
    if (endedPid == 0 && gameTasks().isNotEmpty()) return false
    repeat(20) {
      val left = strays()
      if (left.isEmpty()) return true
      if (it == 0) Log.w(TAG, "EngineHost: processes $left are left from a game that ended, they are killed")
      left.forEach(Process::killProcess)
      Thread.sleep(50)
    }
    return strays().isEmpty()
  }

  private fun askToStop(game: IGame) {
    try {
      game.stop()
    } catch (e: RemoteException) {
      Log.i(TAG, "EngineHost: the game is gone already")
    }
  }

  /** The game's process calls these through EngineService.kt, on threads of the system's. */
  val fromGame = object : ILauncher.Stub() {
    override fun attach(id: String, game: IGame, playing: Boolean): Boolean {
      val pid = Binder.getCallingPid()
      val mine = synchronized(lock) {
        val now = session
        val mine = when {
          now != null -> now.takeIf { it.id == id }
          playing -> Session(id, ours = false).also { it.started = true; session = it }
          else -> null
        }
        mine?.game = game
        mine?.pid = pid
        mine
      }
      Log.i(TAG, "EngineHost: the game's process $pid is ${if (mine == null) "turned away" else if (mine.ours) "here" else "back"}")
      if (mine == null) return false
      try {
        game.asBinder().linkToDeath({ over(mine) }, 0)
      } catch (e: RemoteException) {
        over(mine)
        return false
      }
      if (synchronized(lock) { mine.stopping }) askToStop(game)
      return true
    }

    override fun started(error: String?) = ofCaller { mine ->
      mine.error = error
      mine.started = error == null
      lock.notifyAll()
    }

    override fun ended(code: Int) = ofCaller { it.code = code }

    private fun ofCaller(tell: (Session) -> Unit) {
      val pid = Binder.getCallingPid()
      synchronized(lock) { session?.takeIf { it.pid == pid }?.let(tell) }
    }
  }

  /** The game's process is gone. */
  private fun over(mine: Session) {
    val tell = synchronized(lock) {
      if (mine.over) return
      mine.over = true
      endedPid = mine.pid
      if (session === mine) session = null
      lock.notifyAll()
      mine.started && mine.ours
    }
    Log.i(TAG, "EngineHost: the game's process ${mine.pid} is gone (code ${mine.code})")
    removeTask()
    // (Another thread: how it ended may take a moment to be known.)
    if (tell) thread(name = "game-ended") { Native.gameEnded(mine.code ?: codeOf(mine)) }
  }

  /** The games' screens there are, also the ones in the list of apps. */
  private fun gameTasks(): List<ActivityManager.AppTask> {
    val names = listOf(EngineActivity::class.java, SdlEngineActivity::class.java, DolphinEngineActivity::class.java).map { it.name }
    return context.getSystemService(ActivityManager::class.java).appTasks
      .filter { it.taskInfo?.baseIntent?.component?.className in names }
  }

  /** Of a game whose process was killed, the system keeps the screen, to start it again from the list of apps. */
  private fun removeTask() {
    try {
      gameTasks().forEach { it.finishAndRemoveTask() }
    } catch (e: RuntimeException) {
      Log.i(TAG, "EngineHost: the game's task is gone already ($e)")
    }
  }

  /**
   * The code for a game that told none, from the system's record of its process, which is there soon after: its own exit
   * code when it ended the process itself, as Emissary does.
   */
  private fun codeOf(mine: Session): Int {
    val manager = context.getSystemService(ActivityManager::class.java)
    repeat(20) {
      val record = manager.getHistoricalProcessExitReasons(null, mine.pid, 1).firstOrNull()
      if (record != null && PROCESSES.any(record.processName::endsWith)) {
        Log.i(TAG, "EngineHost: $record")
        return when (record.reason) {
          ApplicationExitInfo.REASON_EXIT_SELF -> record.status
          // (One that was asked to end is no crash to tell the player of.)
          ApplicationExitInfo.REASON_CRASH, ApplicationExitInfo.REASON_CRASH_NATIVE -> if (mine.stopping) KILLED else CRASHED
          ApplicationExitInfo.REASON_ANR -> NOT_RESPONDING
          else -> KILLED
        }
      }
      Thread.sleep(100)
    }
    return KILLED
  }
}
