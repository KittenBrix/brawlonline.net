package net.brawlonline.tauri

import android.content.Context
import android.util.Log
import java.io.File
import java.util.zip.ZipInputStream

/**
 * The launcher's page, its bridge, its icons and the online game plugin as files, which the Rust side reads
 * (app/src/mobile/android/mod.rs `given_resources` and `page_folders`): an APK's assets are no files. Unpacked again after every install of the app.
 */
object Bundled {
  fun unpack(context: Context) {
    val folder = File(context.filesDir, "bundled")
    val installed = context.packageManager.getPackageInfo(context.packageName, 0).lastUpdateTime.toString()
    val stamp = File(folder, ".installed")
    if (stamp.isFile && stamp.readText() == installed) return

    val started = System.currentTimeMillis()
    // Into another folder first: a start that ends halfway leaves no half page behind.
    val making = File(context.filesDir, "bundled.new")
    making.deleteRecursively()
    ZipInputStream(context.assets.open("bundled.zip").buffered()).use { zip ->
      generateSequence { zip.nextEntry }.forEach { entry ->
        val file = File(making, entry.name)
        if (entry.isDirectory) {
          file.mkdirs()
        } else {
          file.parentFile?.mkdirs()
          file.outputStream().use { zip.copyTo(it) }
        }
      }
    }
    File(making, ".installed").writeText(installed)
    folder.deleteRecursively()
    check(making.renameTo(folder)) { "$making could not be renamed to $folder" }
    Log.i("BrawlOnline", "The page was unpacked in ${System.currentTimeMillis() - started} ms")
  }
}
