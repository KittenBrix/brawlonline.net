package net.brawlonline.tauri

import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.ActivityInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkRequest
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.system.Os
import android.util.Log
import android.view.InputDevice
import android.view.KeyEvent
import android.view.Surface
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.widget.RelativeLayout
import android.window.OnBackInvokedDispatcher
import java.util.concurrent.CountDownLatch
import kotlin.math.abs
import kotlin.math.roundToInt
import net.brawlonline.emissary.TouchLayout
import org.libsdl.app.SDLActivity

/**
 * A client whose library is an SDL program ("host": "android-sdl"): Emissary's libmain.so, with SDL in it. SDL's own
 * activity (scripts/stage-sdl.sh) has the screen, the sound and the controllers, and calls the library's SDL_main on a
 * thread of its own. Otherwise as EngineActivity.kt: a process and a task of its own, for one game.
 */
class SdlEngineActivity : SDLActivity() {
  private lateinit var link: GameLink
  private val wanted = CountDownLatch(1)
  private var loadError: String? = null
  private var wifi: WifiManager.WifiLock? = null
  /** The network the game started on, which its process stays on (heldNetwork). */
  private var held: ConnectivityManager.NetworkCallback? = null

  private fun extra(name: String) = intent.getStringExtra(name).orEmpty()

  override fun onCreate(savedInstanceState: Bundle?) {
    link = GameLink(this, onWanted = ::onWanted, onStop = { nativeSendQuit() })
    // Where the client's files are. It reads these as it starts, then launch.env in the data folder.
    Os.setenv("WIICOMPILED_RUNTIME_DIR", extra(GameLink.RUNTIME_DIR), true)
    Os.setenv("WIICOMPILED_DATA_DIR", extra(GameLink.DATA_DIR), true)
    super.onCreate(savedInstanceState) // Loads the library.
    window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    hideBars()
    if (!mBrokenLibraries) {
      addTouchControls()
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT) { gameMenu() }
      }
    }
    heldNetwork()
    link.connect()
  }

  private fun onWanted() {
    if (mBrokenLibraries) {
      // (SDL refuses a library whose SDL is of another version than its Java.)
      link.started(loadError ?: "The game client doesn't fit this version of the app.")
      link.leave(null)
    } else {
      wanted.countDown()
    }
  }

  override fun getLibraries(): Array<String> = arrayOf("main")

  @SuppressLint("UnsafeDynamicallyLoadedCode") // The versions' store checked it, and keeps it read-only.
  override fun loadLibraries() {
    try {
      System.load(extra(GameLink.LIBRARY))
    } catch (e: UnsatisfiedLinkError) {
      loadError = e.message ?: e.toString()
      throw e
    }
  }

  override fun getMainSharedObject(): String = extra(GameLink.LIBRARY)

  override fun getArguments(): Array<String> = intent.getStringArrayExtra(GameLink.ARGS) ?: emptyArray()

  /** On SDL's thread, once there is a screen. The client mostly ends the process itself, with its exit code. */
  override fun main() {
    wanted.await()
    if (link.stopped) return
    link.playing = true
    link.started(null)
    val code = nativeRunMain(mainSharedObject, mainFunction, arguments)
    Log.i(GameLink.TAG, "The game returned $code")
    runOnUiThread { link.leave(code) }
    // SDL finishes the activity when this returns: the end above comes first.
    Thread.sleep(5000)
  }

  /**
   * The on-screen controller, not in a replay or a spectated game: over the game, or below it on an upright phone. The
   * menu's button is in all of them.
   */
  private fun addTouchControls() {
    val controller = intent.getBooleanExtra(GameLink.TOUCH, true)
    if (controller) mLayout.addView(TouchLayout.controls(this, mSurface), ViewGroup.LayoutParams(MATCH_PARENT, MATCH_PARENT))
    val menu = MenuButton(this, ::gameMenu)
    mLayout.addView(menu, ViewGroup.LayoutParams(0, 0)) // Until the screen's size is known.
    mLayout.addOnLayoutChangeListener { _, left, top, right, bottom, oldLeft, oldTop, oldRight, oldBottom ->
      val width = right - left
      val height = bottom - top
      if (controller) fitGame(width, height)
      // (Not inside this layout pass.)
      if (width != oldRight - oldLeft || height != oldBottom - oldTop) mLayout.post { menu.place(width, height, controller) }
    }
  }

  private fun fitGame(width: Int, height: Int) {
    if (width <= 0 || height <= 0) return
    val gameHeight = TouchLayout.gameHeight(width, height) ?: MATCH_PARENT
    if (mSurface.layoutParams?.height == gameHeight) return
    // (Not inside this layout pass.)
    mLayout.post {
      mSurface.layoutParams = RelativeLayout.LayoutParams(MATCH_PARENT, gameHeight).apply { addRule(RelativeLayout.ALIGN_PARENT_TOP) }
    }
  }

  /** As the player holds the phone. (SDL would choose by the size of the game's window.) */
  override fun setOrientationBis(w: Int, h: Int, resizable: Boolean, hint: String?) {
    requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_FULL_USER
  }

  /** Back opens the game's own menu, and goes back in it: Escape does that on a computer. */
  private fun gameMenu() {
    onNativeKeyDown(KeyEvent.KEYCODE_ESCAPE)
    onNativeKeyUp(KeyEvent.KEYCODE_ESCAPE)
  }

  override fun onResume() {
    super.onResume()
    link.visible = true
    // Sticks and touches as they come, not once for each picture.
    window.decorView.requestUnbufferedDispatch(InputDevice.SOURCE_CLASS_JOYSTICK or InputDevice.SOURCE_CLASS_POINTER)
    val lock = wifi ?: (applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager)
      .createWifiLock(WifiManager.WIFI_MODE_FULL_LOW_LATENCY, "BrawlOnline:game").also { it.setReferenceCounted(false); wifi = it }
    lock.acquire()
    steadyCpu(true)
  }

  override fun onPause() {
    link.visible = false
    wifi?.release()
    steadyCpu(false)
    super.onPause()
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus) {
      hideBars()
      if (!mBrokenLibraries) fastScreen()
    }
  }

  /** The player removed the game from the list of apps, or the system took its screen away. */
  override fun onDestroy() {
    held?.let { runCatching { getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(it) } }
    super.onDestroy() // Asks the client to end, and waits a second for it.
    link.leave(null)
  }

  /**
   * The screen's fastest rate that shows each of the game's 60 pictures a second equally long. Without it, an adaptive
   * screen may stay at 60 Hz, which drops the pictures that the client draws between two of the game's.
   */
  private fun fastScreen() {
    val display = display ?: return
    val now = display.mode
    val even = display.supportedModes
      .filter { it.physicalWidth == now.physicalWidth && it.physicalHeight == now.physicalHeight }
      .filter { mode -> (mode.refreshRate / 60).let { it.roundToInt() >= 1 && abs(it - it.roundToInt()) < 0.02f } }
      .maxByOrNull { it.refreshRate } ?: return
    window.attributes = window.attributes.apply { preferredDisplayModeId = even.modeId }
    val surface = mSurface?.holder?.surface?.takeIf { it.isValid } ?: return
    surface.setFrameRate(even.refreshRate, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE)
  }

  /**
   * Sustained performance mode where the phone has it: a steady CPU speed instead of bursts and throttling as the phone
   * warms up. As the older app's GamePerformance.java (EmissaryRecomp), which this app's game screen did not have yet.
   */
  private fun steadyCpu(on: Boolean) {
    try {
      if (getSystemService(PowerManager::class.java)?.isSustainedPerformanceModeSupported == true) window.setSustainedPerformanceMode(on)
    } catch (e: RuntimeException) {
      Log.w("BrawlOnline", "SdlEngineActivity: sustained performance: $e")
    }
  }

  /**
   * The game's process stays on the network it started on (only this process: the launcher's is not bound). A match's
   * peers know the phone by that network's address, so Android moving the game to another default network (Samsung's
   * "Switch to mobile data" on weak Wi-Fi, Wi-Fi coming into range on mobile data) ends the match. When that network is
   * lost for good, the binding goes and the game follows Android's default again. As the older app's NetworkWatch.java,
   * without its log.
   */
  private fun heldNetwork() {
    val connectivity = getSystemService(ConnectivityManager::class.java) ?: return
    val start = connectivity.activeNetwork ?: return
    if (!connectivity.bindProcessToNetwork(start)) return
    val callback = object : ConnectivityManager.NetworkCallback() {
      override fun onLost(network: Network) {
        if (network == start) connectivity.bindProcessToNetwork(null)
      }
    }
    try {
      // (Every network, not the default's callback: that one says lost when the default only moves to another.)
      connectivity.registerNetworkCallback(NetworkRequest.Builder().build(), callback)
      held = callback
    } catch (e: RuntimeException) {
      connectivity.bindProcessToNetwork(null)
    }
  }

  @Suppress("DEPRECATION") // As in EngineActivity.kt.
  private fun hideBars() {
    window.setDecorFitsSystemWindows(false)
    window.attributes = window.attributes.apply { layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS }
    window.insetsController?.run {
      systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
      hide(WindowInsets.Type.systemBars())
    }
  }
}
