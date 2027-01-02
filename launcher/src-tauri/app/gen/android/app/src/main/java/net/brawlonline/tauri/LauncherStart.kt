package net.brawlonline.tauri

import android.content.Context
import android.os.LocaleList
import android.system.Os
import java.util.Locale

/** What the Rust side reads as it starts, once in a process: Android gives an app none of a Linux program's variables. */
object LauncherStart {
  private var done = false

  fun prepare(context: Context) {
    if (done) return
    done = true
    // The profile is in files/.config (crates/platform/src/paths/linux.rs), what can be made again in the cache folder.
    // (TMPDIR is set, but to a folder an app can't write to.)
    Os.setenv("HOME", context.filesDir.path, true)
    Os.setenv("TMPDIR", context.cacheDir.path, true)
    Os.setenv("XDG_CACHE_HOME", context.cacheDir.path, true)
    val languages = LocaleList.getDefault().let { list -> List(list.size()) { posixName(list[it]) } }
    Os.setenv("LANG", "${languages.first()}.UTF-8", true)
    Os.setenv("LANGUAGE", languages.joinToString(":"), true)
    // The Dolphin in this APK is a client that the Rust side then has (app/src/mobile/android/emissary.rs).
    if (BuildConfig.DOLPHIN) {
      Os.setenv("PPO_ANDROID_DOLPHIN", BuildConfig.VERSION_NAME, true)
      Os.setenv("PPO_ANDROID_DOLPHIN_TOOL", "${context.applicationInfo.nativeLibraryDir}/libdolphintool.so", true)
    }
    Bundled.unpack(context)
    if (BuildConfig.DEBUG) FakeEngine.unpack(context)
    EngineHost.prepare(context)
    Links.prepare(context)
    AppUpdate.prepare(context)
    OldAppImport.prepare(context)
    Phone.prepare(context)
    Native.start(
      context.applicationContext, KeyStorage::class.java, EngineHost::class.java, Alert::class.java, FilePicker::class.java, Links::class.java,
      AppUpdate::class.java, OldAppImport::class.java, Phone::class.java
    )
  }

  /** "en_US". Without a script, which the reader takes for a region: Traditional Chinese is told by its region. */
  private fun posixName(locale: Locale): String {
    // (Not locale.language, which has old codes for some languages.)
    val language = locale.toLanguageTag().substringBefore('-')
    val region = locale.country.ifEmpty { if (locale.script == "Hant") "TW" else "" }
    return if (region.isEmpty()) language else "${language}_$region"
  }
}
