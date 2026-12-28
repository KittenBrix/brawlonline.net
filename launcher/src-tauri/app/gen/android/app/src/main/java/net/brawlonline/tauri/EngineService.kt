package net.brawlonline.tauri

import android.app.Service
import android.content.Intent

/**
 * The game's process binds this one in the launcher's (EngineHost.kt), which the system then also keeps while the
 * game is on the screen, and starts again if it was killed.
 */
class EngineService : Service() {
  override fun onCreate() {
    super.onCreate()
    EngineHost.prepare(this) // Without the launcher's own start, when a game brought this process back.
  }

  override fun onBind(intent: Intent) = EngineHost.fromGame
}
