package com.telly.player

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat

/** Keeps Telly running while episodes come from the PC, with the screen off or another app open. The copying itself is in phone.rs. */
class GettingService : Service() {
  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    val manager = getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= 26) {
      manager.createNotificationChannel(NotificationChannel(CHANNEL, "Downloads", NotificationManager.IMPORTANCE_LOW))
    }
    val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
    val notification = NotificationCompat.Builder(this, CHANNEL)
      .setSmallIcon(R.drawable.ic_download)
      .setContentTitle("Downloading from the PC")
      .setContentIntent(open)
      .setOngoing(true)
      .build()
    try {
      ServiceCompat.startForeground(this, 1, notification, if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC else 0)
    } catch (e: IllegalStateException) {
      stopSelf()
    }
    return START_NOT_STICKY
  }

  /** Android gives this kind of service six hours a day. */
  override fun onTimeout(startId: Int, fgsType: Int) = stopSelf()

  companion object {
    private const val CHANNEL = "downloads"

    fun run(context: Context, on: Boolean) {
      val intent = Intent(context, GettingService::class.java)
      if (!on) {
        context.stopService(intent)
        return
      }
      try {
        if (Build.VERSION.SDK_INT >= 26) context.startForegroundService(intent) else context.startService(intent)
      } catch (e: IllegalStateException) {
        // Not from the background: the next time Telly is open.
      }
    }
  }
}
