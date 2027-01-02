package net.brawlonline.tauri

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Android's records of how the app's processes ended, the launcher's and the games', as text for the logs
 * (app/src/mobile/android/phone.rs). A native crash's has the system's tombstone, a protobuf from Android 12 on
 * (system/core/debuggerd/proto/tombstone.proto), of which this reads what crashed. As the older app's CrashRecords.java
 * (EmissaryRecomp).
 */
object CrashRecords {
  private const val MOST_RECORDS = 12
  private const val MOST_FRAMES = 64
  private const val MOST_BYTES = 4 shl 20
  private const val MOST_TEXT = 200_000

  fun text(context: Context): String = buildString {
    append("How the app's processes ended, as Android recorded it, the newest first\n")
    try {
      val records = context.getSystemService(ActivityManager::class.java).getHistoricalProcessExitReasons(null, 0, MOST_RECORDS)
      if (records.isEmpty()) append("(none)\n")
      val time = SimpleDateFormat("yyyy-MM-dd HH:mm:ss Z", Locale.US)
      for (record in records) {
        append("\n--- ${time.format(Date(record.timestamp))}  ${record.processName} (pid ${record.pid})  ${reason(record.reason)}\n")
        record.description?.let { append("$it\n") }
        append("Status ${record.status}, importance ${record.importance}, memory ${record.pss shr 10} MB (PSS) ${record.rss shr 10} MB (RSS)\n")
        if (record.reason == ApplicationExitInfo.REASON_CRASH_NATIVE || record.reason == ApplicationExitInfo.REASON_ANR) append(trace(record))
      }
    } catch (e: RuntimeException) {
      append("The records can't be read: $e\n")
    }
  }

  private fun trace(record: ApplicationExitInfo): String = try {
    val bytes = record.traceInputStream?.use(::read)
    when {
      bytes == null -> "(no trace)\n"
      isText(bytes) -> String(bytes).take(MOST_TEXT) + "\n"
      else -> tombstone(bytes)
    }
  } catch (e: Exception) { // Of any phone's own making.
    "The trace can't be read: $e\n"
  }

  private fun read(from: InputStream): ByteArray {
    val all = ByteArrayOutputStream()
    val buffer = ByteArray(1 shl 14)
    while (all.size() < MOST_BYTES) {
      val read = from.read(buffer)
      if (read < 0) break
      all.write(buffer, 0, read)
    }
    return all.toByteArray()
  }

  /** (A protobuf's first byte is a field's number and kind, below the letters.) */
  private fun isText(bytes: ByteArray) = bytes.take(64).all { it >= 0x20 || it in 0x09..0x0d }

  private fun reason(reason: Int) = when (reason) {
    ApplicationExitInfo.REASON_EXIT_SELF -> "ended by itself"
    ApplicationExitInfo.REASON_SIGNALED -> "killed by a signal"
    ApplicationExitInfo.REASON_LOW_MEMORY -> "killed for low memory"
    ApplicationExitInfo.REASON_CRASH -> "CRASH (Java)"
    ApplicationExitInfo.REASON_CRASH_NATIVE -> "CRASH (native)"
    ApplicationExitInfo.REASON_ANR -> "NOT RESPONDING"
    ApplicationExitInfo.REASON_INITIALIZATION_FAILURE -> "failed to start"
    ApplicationExitInfo.REASON_PERMISSION_CHANGE -> "a permission changed"
    ApplicationExitInfo.REASON_EXCESSIVE_RESOURCE_USAGE -> "killed for what it used"
    ApplicationExitInfo.REASON_USER_REQUESTED -> "ended by the user"
    ApplicationExitInfo.REASON_USER_STOPPED -> "the user was stopped"
    ApplicationExitInfo.REASON_DEPENDENCY_DIED -> "what it depended on ended"
    ApplicationExitInfo.REASON_OTHER -> "killed by the system"
    else -> "reason $reason"
  }

  /** A field of a protobuf message: a number, or bytes. */
  class Field(val id: Int, val number: Long, val bytes: ByteArray) {
    val text get() = String(bytes)
    val fields get() = fields(bytes)
  }

  fun fields(data: ByteArray): List<Field> {
    var at = 0
    fun number(): Long {
      var value = 0L
      for (shift in 0 until 64 step 7) {
        val byte = data[at++].toInt()
        value = value or ((byte and 0x7f).toLong() shl shift)
        if (byte and 0x80 == 0) return value
      }
      throw IllegalArgumentException("a number too long")
    }
    fun bytes(count: Long): ByteArray {
      require(count in 0..(data.size - at).toLong()) { "cut off" }
      return data.copyOfRange(at, at + count.toInt()).also { at += count.toInt() }
    }
    return buildList {
      while (at < data.size) {
        val key = number()
        val id = (key ushr 3).toInt()
        when (val kind = (key and 7).toInt()) {
          0 -> add(Field(id, number(), ByteArray(0)))
          1 -> bytes(8)
          2 -> add(Field(id, 0, bytes(number())))
          5 -> bytes(4)
          else -> throw IllegalArgumentException("kind $kind")
        }
      }
    }
  }

  private fun List<Field>.text(id: Int) = firstOrNull { it.id == id }?.text.orEmpty()
  private fun List<Field>.number(id: Int) = firstOrNull { it.id == id }?.number ?: 0

  /**
   * Tombstone { build_fingerprint 2, timestamp 4, tid 6, signal_info 10, abort_message 14, causes 15, threads 16 (a map: value 2) };
   * Signal { number 1, name 2, code_name 4, has_fault_address 8, fault_address 9 }; Cause { human_readable 1 };
   * Thread { id 1, name 2, current_backtrace 4 }; BacktraceFrame { rel_pc 1, function_name 4, function_offset 5, file_name 6, build_id 8 }.
   */
  fun tombstone(data: ByteArray): String = buildString {
    val all = fields(data)
    append("Tombstone ${all.text(4)}, ${all.text(2)}\n")
    all.firstOrNull { it.id == 10 }?.fields?.let { signal ->
      append("Signal ${signal.number(1)} (${signal.text(2)}, ${signal.text(4)})")
      if (signal.number(8) != 0L) append(", fault address 0x${java.lang.Long.toHexString(signal.number(9))}")
      append("\n")
    }
    if (all.text(14).isNotEmpty()) append("Abort message: ${all.text(14)}\n")
    all.filter { it.id == 15 }.forEach { append("Cause: ${it.fields.text(1)}\n") }
    val crashed = all.filter { it.id == 16 }.mapNotNull { entry -> entry.fields.firstOrNull { it.id == 2 }?.fields }.firstOrNull { it.number(1) == all.number(6) }
    if (crashed == null) {
      append("(no backtrace)\n")
      return@buildString
    }
    append("Thread ${crashed.number(1)} \"${crashed.text(2)}\":\n")
    crashed.filter { it.id == 4 }.take(MOST_FRAMES).forEachIndexed { index, frame ->
      val at = frame.fields
      append(String.format(Locale.US, "  #%02d pc %016x  %s", index, at.number(1), at.text(6)))
      if (at.text(4).isNotEmpty()) append(" (${at.text(4)}+${at.number(5)})")
      if (at.text(8).isNotEmpty()) append(" (BuildId: ${at.text(8)})")
      append("\n")
    }
  }
}
