package net.brawlonline.tauri

import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import java.io.IOException
import java.util.concurrent.CancellationException

/**
 * The old app's files (app/src/mobile/android/import_ipc.rs), in the folder that the player chose with [FilePicker]:
 * what is in it, and its files, only ever to read. What is wanted and where it goes is import_old.rs's. The Rust side
 * calls these from threads of its own.
 */
object OldAppImport {
  /** (AndroidManifest.xml's <queries> has it too: without, Android says it is not installed.) */
  private const val OLD_APP = "net.brawlonline.emissary"

  private lateinit var context: Context
  @Volatile private var progress: Progress? = null

  fun prepare(context: Context) {
    this.context = context.applicationContext
  }

  @JvmStatic
  fun installed(): Boolean = try {
    context.packageManager.getPackageInfo(OLD_APP, 0)
    true
  } catch (e: PackageManager.NameNotFoundException) {
    false
  }

  /** What is in a folder, four lines each: its address, its name, "folder" or "file", its bytes (-1: not told). */
  @JvmStatic
  fun children(folder: String): String {
    val at = Uri.parse(folder)
    val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE)
    val inside = DocumentsContract.buildChildDocumentsUriUsingTree(at, DocumentsContract.getDocumentId(at))
    val found = context.contentResolver.query(inside, columns, null, null, null) ?: throw IOException("The folder can't be read")
    return found.use {
      buildList {
        while (it.moveToNext()) {
          val id = it.getString(0) ?: continue
          val name = it.getString(1).orEmpty()
          if ('\n' in name) continue
          add(DocumentsContract.buildDocumentUriUsingTree(at, id).toString())
          add(name)
          add(if (it.getString(2) == Document.MIME_TYPE_DIR) "folder" else "file")
          add(if (it.isNull(3)) "-1" else it.getLong(3).toString())
        }
      }.joinToString("\n")
    }
  }

  /** A file, opened to read: its descriptor, which is the caller's to close. */
  @JvmStatic
  fun open(file: String): Int {
    val opened = context.contentResolver.openFileDescriptor(Uri.parse(file), "r") ?: throw IOException("The file can't be read")
    return opened.detachFd()
  }

  /** Shows how far the work is, with its Cancel. `total`: its bytes, 0 when not known. */
  @JvmStatic
  fun begin(title: String, total: Long) {
    progress?.end()
    progress = Progress(title).also { it.total = total }
  }

  /** `bytes` more are done. false: the player stopped it. */
  @JvmStatic
  fun going(bytes: Int): Boolean = try {
    progress?.add(bytes)
    true
  } catch (e: CancellationException) {
    false
  }

  @JvmStatic
  fun end() {
    progress?.end()
    progress = null
  }
}
