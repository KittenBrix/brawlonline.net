package net.brawlonline.tauri

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.text.format.Formatter
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.concurrent.CancellationException
import java.util.concurrent.CompletableFuture

/**
 * The system's document picker (app/src/mobile/android/open_dialog.rs and save_dialog.rs), as iOS's FilePicker.swift.
 * What is picked is a document of some app's, not a file with a path: the launcher reads a copy of its own
 * ([bringIn]), a folder's too, which iOS uses where it is. The Rust side calls these from threads of its own and
 * waits: never on the main thread.
 */
object FilePicker {
  private const val TAG = "BrawlOnline"
  /** Left free after a copy: a full phone misbehaves. */
  private const val SPARE_BYTES = 200_000_000L

  private lateinit var context: Context
  private val main = Handler(Looper.getMainLooper())
  // Both of the main thread.
  private var launcher: ActivityResultLauncher<Intent>? = null
  /** The picker on screen (one at a time). */
  private var waiting: CompletableFuture<List<Uri>>? = null

  /** As the activity is made: also a new one, which gets the answer of a picker its predecessor opened. */
  fun register(activity: MainActivity) {
    context = activity.applicationContext
    launcher = activity.registerForActivityResult(StartActivityForResult()) { result ->
      val data = result.data.takeIf { result.resultCode == Activity.RESULT_OK }
      val several = data?.clipData?.let { clip -> List(clip.itemCount) { clip.getItemAt(it).uri } }
      answer(several ?: listOfNotNull(data?.data))
    }
  }

  /** Nothing chosen: the launcher closes. */
  fun cancel() = answer(emptyList())

  private fun answer(uris: List<Uri>) {
    waiting?.complete(uris)
    waiting = null
  }

  private fun ask(intent: Intent): List<Uri> {
    val answer = CompletableFuture<List<Uri>>()
    main.post {
      val launcher = launcher
      if (waiting != null || launcher == null) {
        answer.complete(emptyList())
        return@post
      }
      waiting = answer
      try {
        launcher.launch(intent)
      } catch (e: RuntimeException) { // No picker on this device, or no screen.
        Log.e(TAG, "FilePicker: not opened", e)
        cancel()
      }
    }
    return answer.get().also { Log.i(TAG, "FilePicker: ${intent.action}: ${it.size} chosen") }
  }

  /** The documents or folders chosen, two lines each: its address, its name. "": none. */
  @JvmStatic
  fun pick(folders: Boolean, multiple: Boolean): String {
    val intent = if (folders) {
      Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
    } else {
      // Any type: a disc image or a save has none that the system knows. The Rust side reads the endings.
      Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple)
    }
    return lines(ask(intent).map { if (folders) DocumentsContract.buildDocumentUriUsingTree(it, DocumentsContract.getTreeDocumentId(it)) else it })
  }

  /** A new document, empty, where the player chose, as [pick] gives one. */
  @JvmStatic
  fun create(name: String): String {
    val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
    return lines(
      ask(
        Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
          .setType(type ?: "application/octet-stream").putExtra(Intent.EXTRA_TITLE, name)
      )
    )
  }

  private fun lines(uris: List<Uri>) = uris.joinToString("\n") { uri ->
    val name = try {
      entries(uri).firstOrNull()?.name
    } catch (e: RuntimeException) {
      Log.w(TAG, "FilePicker: no name", e)
      null
    }
    "$uri\n${(name ?: uri.lastPathSegment.orEmpty()).replace('\n', ' ')}"
  }

  private class Entry(val id: String?, val name: String, val folder: Boolean, val bytes: Long)

  /** What a query of a document, or of a folder's children, gives. Not every app has every column. */
  private fun entries(uri: Uri): List<Entry> =
    context.contentResolver.query(uri, null, null, null, null)?.use { found ->
      val id = found.getColumnIndex(Document.COLUMN_DOCUMENT_ID)
      val name = found.getColumnIndex(Document.COLUMN_DISPLAY_NAME)
      val type = found.getColumnIndex(Document.COLUMN_MIME_TYPE)
      val size = found.getColumnIndex(Document.COLUMN_SIZE)
      generateSequence { found.takeIf { it.moveToNext() } }.map {
        Entry(
          if (id < 0) null else it.getString(id),
          (if (name < 0) null else it.getString(name)).orEmpty(),
          type >= 0 && it.getString(type) == Document.MIME_TYPE_DIR,
          if (size < 0 || it.isNull(size)) -1 else it.getLong(size),
        )
      }.toList()
    }.orEmpty()

  /** A document and the file it becomes. bytes: -1 when its app does not tell. */
  private class Item(val from: Uri, val to: File, val bytes: Long)

  /**
   * Copies what [pick] gave to the path `target`, in place of what was there, which stays until the copy is whole.
   * null: done. "": the player stopped it. Else why it failed.
   */
  @JvmStatic
  fun bringIn(uri: String, name: String, folder: Boolean, target: String): String? {
    val to = File(target)
    val making = File("$target.partial")
    val progress = Progress("Copying $name")
    return try {
      making.deleteRecursively()
      to.parentFile?.mkdirs()
      val items = mutableListOf<Item>()
      if (folder) list(Uri.parse(uri), making, items, progress) else items += Uri.parse(uri).let { Item(it, making, entries(it).firstOrNull()?.bytes ?: -1) }
      val bytes = items.sumOf { it.bytes.coerceAtLeast(0) }
      val free = to.parentFile!!.usableSpace
      if (bytes + SPARE_BYTES > free) {
        return "It needs ${size(bytes + SPARE_BYTES)} of free space on this device, which has ${size(free)}."
      }
      progress.total = if (items.any { it.bytes < 0 }) 0 else bytes
      for (item in items) {
        val input = context.contentResolver.openInputStream(item.from) ?: throw IOException("${item.to.name} can't be read")
        input.use { from -> item.to.outputStream().use { copy(from, it, progress) } }
      }
      to.deleteRecursively()
      if (!making.renameTo(to)) throw IOException("$making could not be renamed")
      Log.i(TAG, "FilePicker: ${items.size} files, $bytes bytes copied in")
      null
    } catch (e: CancellationException) {
      Log.i(TAG, "FilePicker: the copy was stopped")
      ""
    } catch (e: Exception) { // The other app's errors, of any kind.
      Log.e(TAG, "FilePicker: not copied", e)
      if (inTheCloud(Uri.parse(uri), folder)) {
        "It isn't on your phone (it's in the cloud, like Google Drive). Download it, then choose the downloaded file."
      } else {
        e.message ?: e.toString()
      }
    } finally {
      progress.end()
      making.deleteRecursively()
    }
  }

  /** Another app's document that is no file on this phone: its app would have to send it, and did not. */
  private fun inTheCloud(uri: Uri, folder: Boolean): Boolean {
    if (folder || uri.authority.orEmpty().startsWith("com.android.")) return false
    return try {
      context.contentResolver.openFileDescriptor(uri, "r")?.use { it.statSize < 0 } ?: true
    } catch (e: Exception) { // As in bringIn.
      true
    }
  }

  private fun list(folder: Uri, to: File, items: MutableList<Item>, progress: Progress) {
    progress.check()
    if (!to.mkdirs()) throw IOException("${to.name} could not be made")
    for (entry in entries(DocumentsContract.buildChildDocumentsUriUsingTree(folder, DocumentsContract.getDocumentId(folder)))) {
      // (A name is another app's word: never a way out of the folder.)
      if (entry.id == null || entry.name in listOf("", ".", "..") || '/' in entry.name) continue
      val from = DocumentsContract.buildDocumentUriUsingTree(folder, entry.id)
      if (entry.folder) list(from, File(to, entry.name), items, progress) else items += Item(from, File(to, entry.name), entry.bytes)
    }
  }

  /** Writes the file into the document that [create] gave. null: done, else why not. */
  @JvmStatic
  fun export(path: String, uri: String): String? = try {
    // ("wt": an older, longer file's end does not stay.)
    val output = context.contentResolver.openOutputStream(Uri.parse(uri), "wt") ?: throw IOException("The file can't be written")
    output.use { to -> File(path).inputStream().use { copy(it, to, null) } }
    Log.i(TAG, "FilePicker: ${File(path).length()} bytes saved")
    null
  } catch (e: Exception) { // As in bringIn.
    Log.e(TAG, "FilePicker: not saved", e)
    e.message ?: e.toString()
  }

  private fun copy(from: InputStream, to: OutputStream, progress: Progress?) {
    val buffer = ByteArray(1 shl 20)
    while (true) {
      val read = from.read(buffer)
      if (read < 0) return
      to.write(buffer, 0, read)
      progress?.add(read)
    }
  }

  private fun size(bytes: Long) = Formatter.formatShortFileSize(context, bytes)
}
