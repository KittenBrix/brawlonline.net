package net.brawlonline.tauri

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.IBinder
import android.os.Process
import android.os.RemoteException
import android.util.Log
import kotlin.concurrent.thread

/**
 * A game's bond with the launcher's process (EngineHost.kt), for the activity that shows it in the process ":game" (or ":dolphin"):
 * whether the game is wanted, how its start went, and its end, which is the process's too.
 *
 * onWanted: the launcher wants this game; again each time a new launcher's process is bound. onStop: the launcher asks
 * the game to end, once it is on its way ([playing]); before that, the process just ends. Both on the main thread.
 */
class GameLink(private val activity: Activity, private val onWanted: () -> Unit, private val onStop: () -> Unit) : ServiceConnection {
  private val session = activity.intent.getStringExtra(SESSION).orEmpty()
  @Volatile private var launcher: ILauncher? = null

  /** The client was called: the game is on its way, or was. */
  @Volatile var playing = false

  /** The launcher asked for the end. */
  @Volatile var stopped = false
    private set

  /** The process ends. Of the main thread, as [visible]. */
  var leaving = false
    private set

  /** The game is in front. */
  var visible = false

  /** There is a launcher, and it wants this game. */
  var wanted = false
    private set

  private val game = object : IGame.Stub() {
    override fun stop() = stopGame()
  }

  fun connect() {
    // (The application's: the bond holds until the process ends.)
    activity.applicationContext.bindService(Intent(activity, EngineService::class.java), this, Context.BIND_AUTO_CREATE)
  }

  /** The launcher's process: also a new one, when the first was killed while the game went on. */
  override fun onServiceConnected(name: ComponentName, service: IBinder) {
    val launcher = ILauncher.Stub.asInterface(service)
    this.launcher = launcher
    wanted = try {
      launcher.attach(session, game, playing)
    } catch (e: RemoteException) {
      return // It is gone again: another one follows.
    }
    if (wanted) onWanted() else if (!playing) leave(null)
  }

  override fun onServiceDisconnected(name: ComponentName) {
    launcher = null
    wanted = false
  }

  /** The game is on its way (null), or why it isn't: the process is then to be left. From any thread. */
  fun started(error: String?) {
    if (error != null) Log.e(TAG, "The game did not start: $error")
    try {
      launcher?.started(error)
    } catch (e: RemoteException) {
      Log.w(TAG, "The launcher is gone", e)
    }
  }

  fun stopGame() {
    stopped = true
    activity.runOnUiThread { if (playing) onStop() else leave(STOPPED) }
  }

  /** The end of this process: code is the game's, null when there was none to tell. */
  fun leave(code: Int?) {
    if (leaving) return
    leaving = true
    // The launcher waits for the process's end, so nothing here may hold it up for long.
    thread(name = "game-end", isDaemon = true) {
      Thread.sleep(3000)
      Process.killProcess(Process.myPid())
    }
    try {
      if (code != null) launcher?.ended(code)
    } catch (e: RemoteException) {
      Log.w(TAG, "The launcher is gone", e)
    }
    // Not when the player is elsewhere: another app is in front then.
    if (visible) showLauncher()
    activity.finishAndRemoveTask()
    Process.killProcess(Process.myPid())
  }

  fun showLauncher() {
    activity.startActivity(Intent(activity, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
  }

  companion object {
    const val TAG = "BrawlOnlineGame"
    /** For a game that was stopped before it began. */
    private const val STOPPED = 0

    // The start's extras.
    const val SESSION = "session"
    const val LIBRARY = "library"
    const val DATA_DIR = "dataDir"
    const val RUNTIME_DIR = "runtimeDir"
    const val ARGS = "args"
    const val TOUCH = "touch"
  }
}
