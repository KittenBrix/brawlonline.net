package net.brawlonline.tauri

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.SystemClock
import android.util.Log
import java.net.Inet4Address
import kotlin.math.abs

/**
 * The game's process stays on the network it started on (only this process: the launcher's is not bound). A match's
 * peers know the phone by that network's address, so Android moving the game to another default network (Samsung's
 * "Switch to mobile data" on weak Wi-Fi, Wi-Fi coming into range on mobile data) ends the match. When that network is
 * lost for good, the binding goes and the game follows Android's default again. Each change is a line in network.txt
 * (GameLog.kt), and so is a mobile connection's quality when it moves a lot: a disconnect can then be told from a change
 * on the phone. No address is written, only how many there are and a number that changes with them. As the older
 * app's NetworkWatch.java (EmissaryRecomp).
 */
class GameNetwork(context: Context) {
  private val connectivity: ConnectivityManager? = context.getSystemService(ConnectivityManager::class.java)
  private val callbacks = mutableListOf<ConnectivityManager.NetworkCallback>()

  fun hold() {
    val connectivity = connectivity ?: return
    try {
      val start = connectivity.activeNetwork
      log("--- game started on ${describe(start)}")
      connectivity.registerDefaultNetworkCallback(Default(start).also(callbacks::add))
      if (start == null) return
      if (!connectivity.bindProcessToNetwork(start)) return log("the game could not be held on it")
      // (Every network, not the default's callback: that one says lost when the default only moves to another.)
      val any = NetworkRequest.Builder().removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build()
      connectivity.registerNetworkCallback(any, Held(connectivity, start).also(callbacks::add))
    } catch (e: RuntimeException) {
      Log.w(GameLink.TAG, "GameNetwork: not held", e)
      connectivity.bindProcessToNetwork(null)
    }
  }

  fun release() {
    callbacks.forEach { runCatching { connectivity?.unregisterNetworkCallback(it) } }
    callbacks.clear()
  }

  private inner class Default(private var last: Network?) : ConnectivityManager.NetworkCallback() {
    override fun onAvailable(network: Network) {
      if (network == last) return
      last = network
      log("Android's default network is now ${describe(network)}")
    }

    override fun onLost(network: Network) {
      if (network != last) return
      last = null
      log("Android has no default network (lost $network)")
    }
  }

  private inner class Held(private val connectivity: ConnectivityManager, private val network: Network) : ConnectivityManager.NetworkCallback() {
    private var addresses = addresses(connectivity.getLinkProperties(network))
    private var signal = 0
    private var down = 0
    private var up = 0
    private var suspended = false
    private var toldAt = 0L

    override fun onLost(network: Network) {
      if (network != this.network) return
      connectivity.bindProcessToNetwork(null)
      log("the game's network $network was lost: the game follows Android's default, ${describe(connectivity.activeNetwork)}")
    }

    override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
      val now = addresses(properties)
      if (network != this.network || now == addresses) return
      log("the game's network changed address: $addresses -> $now")
      addresses = now
    }

    override fun onCapabilitiesChanged(network: Network, now: NetworkCapabilities) {
      if (network != this.network || !now.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)) return
      val paused = !now.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_SUSPENDED)
      if (paused != suspended) {
        suspended = paused
        log(if (paused) "mobile data suspended (a call, or the network paused it)" else "mobile data back")
      }
      val at = SystemClock.elapsedRealtime()
      val (newDown, newUp) = now.linkDownstreamBandwidthKbps to now.linkUpstreamBandwidthKbps
      val moved = toldAt == 0L || abs(now.signalStrength - signal) >= 6 || jumped(down, newDown) || jumped(up, newUp)
      if (!moved || toldAt != 0L && at - toldAt < QUALITY_EVERY_MS) return
      signal = now.signalStrength
      down = newDown
      up = newUp
      toldAt = at
      val strength = if (signal == NetworkCapabilities.SIGNAL_STRENGTH_UNSPECIFIED) "unknown" else "$signal dBm"
      log("mobile data: signal $strength, about $down kbit/s down, $up kbit/s up (Android's estimate)")
    }
  }

  private fun jumped(was: Int, now: Int) = now >= was * 2L && now != was || now * 2L <= was && now != was

  private fun describe(network: Network?): String {
    if (network == null) return "no network"
    val has = connectivity?.getNetworkCapabilities(network)
    val kinds = KINDS.filter { has?.hasTransport(it.key) == true }.values
    return "${kinds.joinToString(" ").ifEmpty { "network" }} $network ${addresses(connectivity?.getLinkProperties(network))}"
  }

  private fun addresses(properties: LinkProperties?): String {
    val all = properties?.linkAddresses.orEmpty()
    val (v4, v6) = all.map { it.address }.filter { !it.isLinkLocalAddress }.partition { it is Inet4Address }
    return "(${v4.size} IPv4, ${v6.size} IPv6, ${Integer.toHexString(all.hashCode())})"
  }

  private fun log(line: String) = GameLog.write("network.txt", 128L shl 10, line)

  private companion object {
    const val QUALITY_EVERY_MS = 5_000L
    val KINDS = mapOf(
      NetworkCapabilities.TRANSPORT_WIFI to "Wi-Fi", NetworkCapabilities.TRANSPORT_CELLULAR to "mobile data",
      NetworkCapabilities.TRANSPORT_ETHERNET to "Ethernet", NetworkCapabilities.TRANSPORT_VPN to "VPN",
    )
  }
}
