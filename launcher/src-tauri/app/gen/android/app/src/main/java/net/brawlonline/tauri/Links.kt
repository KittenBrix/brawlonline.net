package net.brawlonline.tauri

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import java.io.File

/** What the launcher gives to other apps (app/src/mobile/android/shell.rs): a link to open, a file to share. Any thread. */
object Links {
  private const val TAG = "BrawlOnline"
  private lateinit var context: Context

  fun prepare(context: Context) {
    this.context = context.applicationContext
  }

  /** false: no app opens it. */
  @JvmStatic
  fun open(url: String): Boolean =
    // BROWSABLE: only what an app offers to web pages, as some links come from other players.
    start(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addCategory(Intent.CATEGORY_BROWSABLE))

  /** The system's share sheet with one of the app's own files (res/xml/shared_files.xml). false: it could not open. */
  @JvmStatic
  fun share(path: String): Boolean {
    val file = File(path)
    val uri = try {
      FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
    } catch (e: IllegalArgumentException) {
      Log.w(TAG, "Links: not a file to share", e)
      return false
    }
    val send = Intent(Intent.ACTION_SEND)
      .setDataAndType(uri, MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase()) ?: "application/octet-stream")
      .putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    return start(Intent.createChooser(send, null))
  }

  private fun start(intent: Intent): Boolean = try {
    context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    Log.i(TAG, "Links: ${intent.action} is open")
    true
  } catch (e: ActivityNotFoundException) {
    Log.w(TAG, "Links: no app for it")
    false
  } catch (e: RuntimeException) { // Not allowed to it (a file: address, an app that is not exported).
    Log.w(TAG, "Links: not opened", e)
    false
  }
}
