package net.brawlonline.tauri

import android.Manifest
import android.app.ActivityManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log

/**
 * Phone notifications for what the launcher plays a sound for (src/android/phone/tauri/android_alerts.ts): messages, invites
 * and friend requests, and a search that found a match. As the older app's LauncherNotifications.java (EmissaryRecomp).
 * None while one of the app's screens is in front. They come while the app runs: a closed one gets none.
 */
object Notifications {
  private const val TAG = "BrawlOnline"
  private const val CHAT = "chat"
  private const val ONLINE = "online"
  private const val PREFERENCES = "notifications"
  private const val REQUEST = 7301

  private fun preferences(context: Context) = context.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)

  private fun manager(context: Context) = context.getSystemService(NotificationManager::class.java)

  private fun channels(context: Context) {
    val channels = listOf(
      Triple(CHAT, "Messages", NotificationManager.IMPORTANCE_HIGH),
      Triple("invites", "Invites and friend requests", NotificationManager.IMPORTANCE_HIGH),
      Triple("match", "Match found", NotificationManager.IMPORTANCE_HIGH),
      Triple(ONLINE, "Staying online", NotificationManager.IMPORTANCE_MIN),
    )
    manager(context).createNotificationChannels(channels.map { (id, name, importance) -> NotificationChannel(id, name, importance) })
  }

  private fun allowed(context: Context) = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
    context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

  /** Android 13 and later: the player is asked once, at the first sign-in. */
  fun askOnce() {
    Handler(Looper.getMainLooper()).post {
      val activity = MainActivity.current ?: return@post
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || allowed(activity)) return@post
      if (preferences(activity).getBoolean("asked", false)) return@post
      preferences(activity).edit().putBoolean("asked", true).apply()
      activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQUEST)
    }
  }

  fun post(context: Context, channel: String, title: String, body: String, tag: String) {
    if (!preferences(context).getBoolean("on", true) || !allowed(context) || inFront(context)) return
    channels(context)
    val notification = Notification.Builder(context, channel)
      .setSmallIcon(android.R.drawable.stat_notify_chat)
      .setContentTitle(title)
      .setContentText(body)
      .setStyle(Notification.BigTextStyle().bigText(body))
      .setCategory(if (channel == CHAT) Notification.CATEGORY_MESSAGE else Notification.CATEGORY_SOCIAL)
      .setAutoCancel(true)
      .setContentIntent(openApp(context))
      .build()
    manager(context).notify(tag, 1, notification)
  }

  /** The bell menu's switch: on, the app stays online in the background and notifies; off, neither. */
  fun keepOnline(context: Context, on: Boolean) {
    preferences(context).edit().putBoolean("on", on).apply()
    val service = Intent(context, KeepOnline::class.java)
    Handler(Looper.getMainLooper()).post {
      try {
        // (Not startForegroundService: it ends the app when the switch goes off again before the service came up. The
        // launcher is on the screen here, so a plain start is allowed.)
        if (on) context.startService(service) else context.stopService(service)
      } catch (e: RuntimeException) {
        Log.w(TAG, "Notifications: not kept online", e)
      }
    }
  }

  private fun openApp(context: Context): PendingIntent = PendingIntent.getActivity(
    context, 0,
    Intent(context, MainActivity::class.java).setAction(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
  )

  /** The launcher or a game (a process of its own) is on the screen. */
  private fun inFront(context: Context) =
    context.getSystemService(ActivityManager::class.java).runningAppProcesses.orEmpty().any {
      it.processName.startsWith(context.packageName) && it.importance <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND
    }

  /**
   * Keeps the launcher's process running in the background, where Android would freeze it within seconds: the player would
   * show as offline, and nothing would reach them. It has a quiet notification of its own.
   */
  class KeepOnline : Service() {
    override fun onBind(intent: Intent?) = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
      channels(this)
      val notification = Notification.Builder(this, ONLINE)
        .setSmallIcon(android.R.drawable.stat_notify_chat)
        .setContentTitle("Brawl Online: online")
        .setContentText("Messages, invites and friend requests reach you. Turn off in the bell menu.")
        .setOngoing(true)
        .setContentIntent(openApp(this))
        .build()
      try {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
          startForeground(7304, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_REMOTE_MESSAGING)
        } else {
          startForeground(7304, notification)
        }
      } catch (e: RuntimeException) {
        Log.w(TAG, "Notifications: not in the foreground", e)
        stopSelf()
      }
      return START_NOT_STICKY
    }

    /** The player closed the launcher. (A game's task, which goes at the end of each game, is told here too.) */
    override fun onTaskRemoved(rootIntent: Intent?) {
      if (rootIntent?.component?.className == MainActivity::class.java.name) stopSelf()
    }
  }
}
