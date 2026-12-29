package net.brawlonline.tauri

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import java.io.File
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.concurrent.thread

/**
 * What a bug report of an Emissary game needs of the phone, in the Logs of the User folder that the game plays with, which
 * "Download logs" and bug reports take whole: heat.txt (this file) and network.txt (GameNetwork.kt).
 */
object GameLog {
  private const val EVERY_MS = 30_000L
  private const val HEAT_BYTES = 256L shl 10
  private const val BUSIEST = 3
  /** USER_HZ, on every Android. */
  private const val TICKS = 100.0

  @Volatile private var folder: File? = null
  private var watcher: Thread? = null

  /** data: the client's folder, whose launch.env names the User folder (crates/emissary/src/launch.rs). */
  fun prepare(data: File) {
    folder = try {
      userFolder(File(data, "launch.env").readText())?.let { File(it, "Logs").apply { mkdirs() } }
    } catch (e: IOException) {
      Log.w(GameLink.TAG, "GameLog: no folder", e)
      null
    }
  }

  fun userFolder(env: String): String? =
    env.lineSequence().firstOrNull { it.startsWith("BRAWL_ONLINE_CORE=") }?.substringAfter('=')?.takeIf { it.isNotEmpty() }

  /** A line at the end of the file, which starts again when it is over `most` bytes. */
  @Synchronized
  fun write(name: String, most: Long, line: String) {
    val file = File(folder ?: return, name)
    try {
      if (file.length() > most) file.delete()
      file.appendText("${SimpleDateFormat("yyyy-MM-dd HH:mm:ss.SSS", Locale.US).format(Date())} $line\n")
    } catch (e: IOException) {
      Log.w(GameLink.TAG, "GameLog: $name", e)
    }
  }

  /** While the game is on the screen: how hot the phone is, and how hard it works. */
  fun start(activity: Activity) {
    if (watcher != null || folder == null) return
    val context = activity.applicationContext
    val display = activity.display
    fun line() = "thermal ${thermal(context)} headroom ${headroom(context)} battery ${battery(context)} refresh ${display?.refreshRate?.toInt()} Hz"
    watcher = thread(name = "game-log", isDaemon = true) {
      val began = SystemClock.elapsedRealtime()
      heat("--- game on the screen: ${Build.MODEL}, Android ${Build.VERSION.RELEASE}, ${line()}")
      try {
        var before = threads()
        var beforeAt = began
        while (true) {
          Thread.sleep(EVERY_MS)
          val now = threads()
          val nowAt = SystemClock.elapsedRealtime()
          val seconds = (nowAt - beforeAt) / 1000.0
          val busiest = now.map { (id, thread) -> thread.name to (thread.ticks - (before[id]?.ticks ?: 0)) / TICKS / seconds * 100 }
            .sortedByDescending { it.second }.take(BUSIEST).joinToString { (name, share) -> "$name ${share.toInt()}%" }
          heat("t=${(nowAt - began) / 1000}s ${line()} threads $busiest")
          before = now
          beforeAt = nowAt
        }
      } catch (e: InterruptedException) {
        heat("--- game left the screen after ${(SystemClock.elapsedRealtime() - began) / 1000} s")
      } catch (e: RuntimeException) {
        Log.w(GameLink.TAG, "GameLog: heat", e)
      }
    }
  }

  fun stop() {
    watcher?.interrupt()
    watcher = null
  }

  private fun heat(line: String) = write("heat.txt", HEAT_BYTES, line)

  private class Busy(val name: String, val ticks: Long)

  /** This process's threads, and the processor time of each so far. */
  private fun threads(): Map<String, Busy> =
    File("/proc/self/task").list().orEmpty().mapNotNull { id -> threadOf(id)?.let { id to it } }.toMap()

  private fun threadOf(id: String): Busy? = try {
    busy(File("/proc/self/task/$id/stat").readText())
  } catch (e: IOException) { // It ended.
    null
  }

  private fun busy(stat: String): Busy? {
    // "12 (a name) R ...": the name may have spaces. utime and stime are the 14th and 15th.
    val fields = stat.substringAfterLast(") ").split(' ')
    val ticks = (fields.getOrNull(11)?.toLongOrNull() ?: return null) + (fields.getOrNull(12)?.toLongOrNull() ?: return null)
    return Busy(stat.substringAfter('(').substringBeforeLast(')'), ticks)
  }

  private fun thermal(context: Context) = when (val status = context.getSystemService(PowerManager::class.java).currentThermalStatus) {
    PowerManager.THERMAL_STATUS_NONE -> "none"
    PowerManager.THERMAL_STATUS_LIGHT -> "light"
    PowerManager.THERMAL_STATUS_MODERATE -> "moderate"
    PowerManager.THERMAL_STATUS_SEVERE -> "SEVERE"
    PowerManager.THERMAL_STATUS_CRITICAL -> "CRITICAL"
    PowerManager.THERMAL_STATUS_EMERGENCY -> "EMERGENCY"
    PowerManager.THERMAL_STATUS_SHUTDOWN -> "SHUTDOWN"
    else -> "$status"
  }

  /** 1.0 is where the phone starts to slow down hard. */
  private fun headroom(context: Context): String {
    val headroom = context.getSystemService(PowerManager::class.java).getThermalHeadroom(0)
    return if (headroom.isNaN()) "unknown" else String.format(Locale.US, "%.2f", headroom)
  }

  private fun battery(context: Context): String {
    val tenths = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, -1) ?: -1
    return if (tenths < 0) "unknown" else "${tenths / 10}.${tenths % 10}C"
  }
}
