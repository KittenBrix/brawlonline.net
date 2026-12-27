package net.brawlonline.tauri

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import androidx.core.content.ContextCompat
import androidx.core.content.IntentCompat
import androidx.lifecycle.Lifecycle
import java.io.File
import java.security.MessageDigest
import java.util.concurrent.CancellationException
import java.util.concurrent.CompletableFuture

/**
 * What the app's updater (app/src/mobile/android/app_update.rs) asks of Android: what is installed, what an APK is, and the
 * system's installer, which asks the player each time. The Rust side calls these from a thread of its own.
 */
object AppUpdate {
  private const val TAG = "BrawlOnline"
  private const val RESULT = "net.brawlonline.tauri.INSTALL_RESULT"

  private lateinit var context: Context
  private var progress: Progress? = null

  fun prepare(context: Context) {
    this.context = context.applicationContext
  }

  /** The launcher is on the screen and no game runs, which an install would end. */
  @JvmStatic
  fun free(): Boolean =
    MainActivity.current?.lifecycle?.currentState?.isAtLeast(Lifecycle.State.RESUMED) == true && !EngineHost.running()

  /** This app: its id, its versionCode, the SHA-256 of its signing certificates. A line each. */
  @JvmStatic
  fun installed(): String = describe(context.packageManager.getPackageInfo(context.packageName, PackageManager.GET_SIGNING_CERTIFICATES))

  /** The same of an APK. null: Android can't read it, or its signature does not hold. */
  @JvmStatic
  fun archive(path: String): String? =
    context.packageManager.getPackageArchiveInfo(path, PackageManager.GET_SIGNING_CERTIFICATES)?.let(::describe)

  private fun describe(app: PackageInfo): String {
    val signers = app.signingInfo?.apkContentsSigners.orEmpty().map { hex(MessageDigest.getInstance("SHA-256").digest(it.toByteArray())) }
    return "${app.packageName}\n${app.longVersionCode}\n${signers.sorted().joinToString(",")}"
  }

  @JvmStatic
  fun sha256(path: String): String {
    val digest = MessageDigest.getInstance("SHA-256")
    val buffer = ByteArray(1 shl 20)
    File(path).inputStream().use { file ->
      while (true) {
        val read = file.read(buffer)
        if (read < 0) break
        digest.update(buffer, 0, read)
      }
    }
    return hex(digest.digest())
  }

  private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

  /** The player lets this app ask for installs ("Install unknown apps"). */
  @JvmStatic
  fun allowed(): Boolean = context.packageManager.canRequestPackageInstalls()

  /** That setting's screen. Android may end the app when it is turned on. */
  @JvmStatic
  fun openSetting() {
    val screen = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))
    context.startActivity(screen.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
  }

  /** Shows how far a download of `total` bytes is, until [downloaded]. */
  @JvmStatic
  fun downloading(title: String, total: Long) {
    progress = Progress(title).also { it.total = total }
  }

  /** So many bytes more. false: the player stopped it. */
  @JvmStatic
  fun received(bytes: Int): Boolean = try {
    progress?.add(bytes)
    true
  } catch (e: CancellationException) {
    false
  }

  @JvmStatic
  fun downloaded() {
    progress?.end()
    progress = null
  }

  /**
   * Hands the APK to the system's installer, which shows its own question over the launcher. An install that goes on ends
   * this app, so there is an answer only when it did not: "" when the player said no, else why.
   */
  @JvmStatic
  fun install(path: String): String {
    val file = File(path)
    val installer = context.packageManager.packageInstaller
    // (What an earlier run left halfway.)
    installer.mySessions.forEach { left -> runCatching { installer.abandonSession(left.sessionId) } }
    val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
      setAppPackageName(context.packageName)
      setSize(file.length())
      // Never without the player.
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED)
    }
    val answer = CompletableFuture<String>()
    val results = object : BroadcastReceiver() {
      override fun onReceive(context: Context, intent: Intent) = onResult(intent, answer)
    }
    ContextCompat.registerReceiver(context, results, IntentFilter(RESULT), ContextCompat.RECEIVER_NOT_EXPORTED)
    val id = installer.createSession(params)
    try {
      installer.openSession(id).use { session ->
        session.openWrite("base.apk", 0, file.length()).use { to ->
          file.inputStream().use { it.copyTo(to, 1 shl 20) }
          session.fsync(to)
        }
        // (Mutable: the system adds its answer.)
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
        session.commit(PendingIntent.getBroadcast(context, id, Intent(RESULT).setPackage(context.packageName), flags).intentSender)
      }
      Log.i(TAG, "AppUpdate: session $id, ${file.length()} bytes, is with the system's installer")
      return answer.get()
    } catch (e: Exception) { // No space, or a session the system refuses.
      Log.e(TAG, "AppUpdate: not installed", e)
      runCatching { installer.abandonSession(id) }
      return e.message ?: e.toString()
    } finally {
      context.unregisterReceiver(results)
    }
  }

  private fun onResult(intent: Intent, answer: CompletableFuture<String>) {
    val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
    val message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
    Log.i(TAG, "AppUpdate: the installer's status $status (${message ?: "no message"})")
    when (status) {
      PackageInstaller.STATUS_PENDING_USER_ACTION -> {
        val question = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java)
        try {
          context.startActivity(question!!.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (e: RuntimeException) {
          Log.e(TAG, "AppUpdate: the installer's question", e)
          answer.complete("Android's installer could not be opened.")
        }
      }
      PackageInstaller.STATUS_SUCCESS -> Unit // (The app is about to end.)
      PackageInstaller.STATUS_FAILURE_ABORTED -> answer.complete("")
      PackageInstaller.STATUS_FAILURE_STORAGE -> answer.complete("There is not enough space on this device.")
      else -> answer.complete(message ?: "Android gave no reason (status $status).")
    }
  }
}
