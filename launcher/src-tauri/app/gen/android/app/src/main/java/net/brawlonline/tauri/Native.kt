package net.brawlonline.tauri

import android.content.Context

/** The app's own calls into its Rust library (app/src/mobile/android/java.rs); the web view's are `generated/Rust.kt`. */
object Native {
  init {
    System.loadLibrary("brawl_online_launcher_lib")
  }

  /** Before the launcher starts, so before its first request: the certificate check and the classes that the Rust side calls are Java's. */
  @JvmStatic external fun start(
    context: Context, keyStorage: Class<KeyStorage>, engineHost: Class<EngineHost>, alert: Class<Alert>, filePicker: Class<FilePicker>, links: Class<Links>,
    appUpdate: Class<AppUpdate>, oldAppImport: Class<OldAppImport>, phone: Class<Phone>
  )

  /** The window's insets in the page's points (app/src/mobile/android/screen.rs): the page keeps its controls out of them. */
  @JvmStatic external fun insets(top: Double, left: Double, bottom: Double, right: Double)

  /** The process of the game that EngineHost.start began is gone (app/src/mobile/android/engine_host.rs). */
  @JvmStatic external fun gameEnded(code: Int)
}
