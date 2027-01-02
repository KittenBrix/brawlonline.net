package net.brawlonline.tauri

import android.annotation.SuppressLint
import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.util.Log

/** What the Rust side asks of the phone (app/src/mobile/android/phone.rs), from threads of its own. */
@SuppressLint("StaticFieldLeak") // The application's context.
object Phone {
  private lateinit var context: Context

  fun prepare(context: Context) {
    this.context = context.applicationContext
  }

  @JvmStatic
  fun notify(channel: String, title: String, body: String, tag: String) = Notifications.post(context, channel, title, body, tag)

  @JvmStatic
  fun askNotifications() = Notifications.askOnce()

  @JvmStatic
  fun keepOnline(on: Boolean) = Notifications.keepOnline(context, on)

  /** Wi-Fi or a cable that the player does not pay by the megabyte for: a download may start by itself. */
  @JvmStatic
  fun onWifi(): Boolean = try {
    capabilities(context)?.run {
      hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) &&
        (hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET))
    } ?: false
  } catch (e: RuntimeException) {
    Log.w("BrawlOnline", "Phone: the network can't be read", e)
    false
  }

  /** How the app's processes ended lately, for the logs. */
  @JvmStatic
  fun exits(): String = CrashRecords.text(context)

  /** Mobile data, and no Wi-Fi or cable with it. */
  fun onMobileData(context: Context): Boolean = try {
    capabilities(context)?.run {
      hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) && !hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
        !hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
    } ?: false
  } catch (e: RuntimeException) {
    false
  }

  private fun capabilities(context: Context): NetworkCapabilities? =
    context.getSystemService(ConnectivityManager::class.java)?.run { getNetworkCapabilities(activeNetwork) }
}
