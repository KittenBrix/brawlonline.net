package net.brawlonline.tauri

import android.content.Context
import android.content.Intent
import android.os.Build
import java.io.File
import java.security.MessageDigest
import java.util.zip.ZipFile
import org.json.JSONObject

/**
 * Debug builds only: a client that plays nothing (engine-abi/fake_engine.c), as a version to install, and a way to
 * play it by hand (app/src/mobile/android/fake_engine.rs says how).
 */
object FakeEngine {
  private const val LIBRARY = "lib/libfake_engine.so"

  /** Out of the APK, where scripts/build-rust.sh put it, with the manifest of a version. */
  fun unpack(context: Context) {
    val folder = File(context.filesDir, "fake-engine")
    folder.deleteRecursively()
    val library = File(folder, LIBRARY)
    library.parentFile?.mkdirs()
    ZipFile(context.applicationInfo.sourceDir).use { apk ->
      val entry = Build.SUPPORTED_ABIS.firstNotNullOf { apk.getEntry("lib/$it/${library.name}") }
      apk.getInputStream(entry).use { from -> library.outputStream().use { from.copyTo(it) } }
    }
    val hash = MessageDigest.getInstance("SHA-256").digest(library.readBytes()).joinToString("") { "%02x".format(it) }
    val manifest = JSONObject()
      .put("v", 1).put("backend", "fake").put("version", "1.0.0").put("core", BuildConfig.VERSION_NAME)
      .put("host", "abi").put("hostAbi", 1).put("library", LIBRARY)
      .put("features", JSONObject().put("core", true).put("readOnlyCard", true).put("playback", true))
      .put("sha256", JSONObject().put(LIBRARY, hash))
    File(folder, "ppo-engine.json").writeText(manifest.toString())
  }

  fun onIntent(intent: Intent) {
    intent.getStringExtra("fakeEngine")?.let(::play)
  }

  @JvmStatic private external fun play(what: String)
}
