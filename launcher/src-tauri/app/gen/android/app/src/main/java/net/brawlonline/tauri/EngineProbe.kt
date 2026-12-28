package net.brawlonline.tauri

import android.annotation.SuppressLint
import android.app.Service
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.IBinder
import android.os.Process
import android.os.RemoteException
import android.util.Log
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import kotlin.concurrent.thread

/** Whether a client's SDL library reads a disc image in place: a computer's `WiiCompiled --probe-disc <image>`. */
object EngineProbe {
  private const val TAG = "BrawlOnline"
  private const val WAIT_S = 60L
  /** No answer: the library did not load, or the process ended. (The client's own codes are 0 and up.) */
  const val NO_ANSWER = -1

  /** The launcher's side. Waits, so never on the main thread. */
  fun ask(context: Context, library: String, image: String): Int {
    val answer = CompletableFuture<Int>()
    val connection = object : ServiceConnection {
      override fun onServiceConnected(name: ComponentName, service: IBinder) {
        thread(name = "disc-probe") {
          answer.complete(
            try {
              IProbe.Stub.asInterface(service).probeDisc(library, image)
            } catch (e: RemoteException) {
              Log.w(TAG, "The disc probe ended", e)
              NO_ANSWER
            }
          )
        }
      }

      override fun onServiceDisconnected(name: ComponentName) {
        answer.complete(NO_ANSWER)
      }
    }
    try {
      if (!context.bindService(Intent(context, EngineProbeService::class.java), connection, Context.BIND_AUTO_CREATE)) return NO_ANSWER
      return answer.get(WAIT_S, TimeUnit.SECONDS)
    } catch (e: TimeoutException) {
      Log.w(TAG, "The disc probe did not answer")
      return NO_ANSWER
    } finally {
      context.unbindService(connection)
    }
  }

  /** In the probe's process (app/src/mobile/android/engine_process.rs). `library` is loaded already. */
  @JvmStatic external fun run(library: String, image: String): Int
}

/** A process of its own, which ends with the answer: the library is large, and starts once in a process. */
class EngineProbeService : Service() {
  private val probe = object : IProbe.Stub() {
    override fun probeDisc(library: String, image: String): Int {
      var code = EngineProbe.NO_ANSWER
      // (The client's own main thread has a large stack too.)
      val run = Runnable {
        try {
          System.loadLibrary("brawl_online_launcher_lib")
          @SuppressLint("UnsafeDynamicallyLoadedCode") // The versions' store checked it, and keeps it read-only.
          System.load(library)
          code = EngineProbe.run(library, image)
        } catch (e: LinkageError) {
          Log.e("BrawlOnlineGame", "The disc probe: $e")
        }
      }
      Thread(null, run, "probe", 64L shl 20).run { start(); join() }
      return code
    }
  }

  override fun onBind(intent: Intent) = probe

  override fun onDestroy() {
    super.onDestroy()
    Process.killProcess(Process.myPid())
  }
}
