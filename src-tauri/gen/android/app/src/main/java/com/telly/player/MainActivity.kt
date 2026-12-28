package com.telly.player

import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.OrientationEventListener
import android.view.View
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : TauriActivity() {
  /** Whether the player has the whole screen, its cutout too. */
  var wholeScreen = false
  /** The WebView Telly's pages are in, once there is one. */
  var page: WebView? = null
    private set
  /** A controller's buttons, told to the page (src/lib/pad.ts). */
  private val pad = Pad(
    { button, down -> tell("telly-pad", "{button:'$button',down:$down}") },
    { speed -> tell("telly-pad", "{button:'scroll',speed:$speed}") },
  )
  /** Telly on the device's other screen, when it has one. */
  val second by lazy { SecondScreen(this) }

  /** Tells the page something happened, as an event on its window with `detail` (JavaScript) as its detail. */
  fun tell(event: String, detail: String) {
    page?.evaluateJavascript("window.dispatchEvent(new CustomEvent('$event',{detail:$detail}))", null)
  }

  override fun onWebViewCreate(webView: WebView) {
    page = webView
    // The page keeps the focus through a touch: without it, Android spends the next press of the D-pad on giving the focus back, and the page never hears it.
    webView.isFocusableInTouchMode = true
    webView.requestFocus()
    second.refresh()
  }

  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus) {
      page?.requestFocus()
      setBars()
    }
    second.keys = !hasFocus
  }

  override fun dispatchKeyEvent(event: KeyEvent): Boolean = pad.key(event) || super.dispatchKeyEvent(event)

  override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean = padMotion(event) || super.dispatchGenericMotionEvent(event)

  /** A controller's stick moved, wherever Android sent it. */
  fun padMotion(event: MotionEvent): Boolean = pad.motion(event)

  override fun onStart() {
    super.onStart()
    second.start()
  }

  override fun onStop() {
    super.onStop()
    second.stop()
  }

  override fun onPause() {
    super.onPause()
    pad.release()
  }

  /** The player hides the status and navigation bars, and a swipe from an edge shows them for a moment. Elsewhere they are there. */
  fun setBars() {
    val controller = WindowCompat.getInsetsController(window, window.decorView)
    controller.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    if (wholeScreen) controller.hide(WindowInsetsCompat.Type.systemBars()) else controller.show(WindowInsetsCompat.Type.systemBars())
  }

  /** Which way the player's button turned the screen: null while it follows the phone. */
  private var turned: Boolean? = null
  private val held by lazy {
    object : OrientationEventListener(this) {
      override fun onOrientationChanged(degrees: Int) {
        if (degrees == ORIENTATION_UNKNOWN) return
        val sideways = degrees in 60..120 || degrees in 240..300
        val upright = degrees !in 30..330 || degrees in 150..210
        if (turned == true && sideways || turned == false && upright) follow()
      }
    }
  }

  private fun follow() {
    turned = null
    held.disable()
    if (wholeScreen) requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR
  }

  fun turn(sideways: Boolean) {
    turned = sideways
    requestedOrientation = if (sideways) ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE else ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
    if (held.canDetectOrientation()) held.enable()
  }

  /** The player was opened or left. */
  fun setWhole(on: Boolean) {
    wholeScreen = on
    turned = null
    held.disable()
    setBars()
    // Behind the camera's cutout, over the upright player.
    findViewById<View>(android.R.id.content).setBackgroundColor(if (on) Color.rgb(18, 18, 18) else Color.TRANSPARENT)
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    setBars()
    // Telly's pages keep clear of the bars, a camera's cutout and the keyboard, but for the player's.
    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val sideways = resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
      val kept = WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime()
      val bars = insets.getInsets(if (wholeScreen) kept else kept or WindowInsetsCompat.Type.systemBars())
      if (wholeScreen && sideways) view.setPadding(0, 0, 0, 0) else view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }
}
