package io.github.robinkd.portfolio

import android.annotation.SuppressLint
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.app.NotificationChannelCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import org.json.JSONObject

/** Notifications of the alerts that are reached. Their texts come from Rust or from the page. */
object AlertNotifications {
  private const val CHANNEL = "alerts"
  private const val GROUP = "alerts"
  private const val ALERT = 1
  private const val SUMMARY = 2
  /** Android refuses more than 50. The application shows them all. */
  private const val MOST = 20

  /** Whether the user lets the application show them, as a whole and in this channel. */
  fun areAllowed(context: Context): Boolean {
    val manager = NotificationManagerCompat.from(context)
    val importance = manager.getNotificationChannelCompat(CHANNEL)?.importance
    return manager.areNotificationsEnabled() && importance != NotificationManagerCompat.IMPORTANCE_NONE
  }

  /** Creates the channel, or gives it another name. */
  fun name(context: Context, name: String) {
    val importance = NotificationManagerCompat.IMPORTANCE_DEFAULT
    val channel = NotificationChannelCompat.Builder(CHANNEL, importance).setName(name).build()
    NotificationManagerCompat.from(context).createNotificationChannel(channel)
  }

  /** Where the user changes their mind. */
  fun settings(context: Context): Intent =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
        .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
    } else {
      val application = Uri.fromParts("package", context.packageName, null)
      Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, application)
    }

  // Without the permission, Android shows nothing.
  @SuppressLint("MissingPermission")
  fun show(context: Context, told: JSONObject) {
    val alerts = told.getJSONArray("alerts")
    if (alerts.length() == 0) return
    val manager = NotificationManagerCompat.from(context)
    val hidden = builder(context).setContentTitle(told.getString("hidden")).build()
    val shown = (0 until minOf(alerts.length(), MOST)).map { alerts.getJSONObject(it) }
    for (alert in shown) {
      val text = alert.getString("text")
      val notification =
        builder(context)
          .setContentTitle(alert.getString("title"))
          .setContentText(text)
          .setStyle(NotificationCompat.BigTextStyle().bigText(text))
          .setPublicVersion(hidden)
      manager.notify(alert.getString("id"), ALERT, notification.build())
    }
    val ids = shown.map { it.getString("id") }.toSet()
    if ((ids + active(context)).size < 2) return
    val summary =
      builder(context)
        .setContentTitle(told.getString("group"))
        .setGroupSummary(true)
        .setPublicVersion(hidden)
    manager.notify(SUMMARY, summary.build())
  }

  /** The user has seen it in the application. */
  fun remove(context: Context, alert: String) {
    val manager = NotificationManagerCompat.from(context)
    manager.cancel(alert, ALERT)
    if ((active(context) - alert).isEmpty()) manager.cancel(SUMMARY)
  }

  /** Alerts whose notification is still there. */
  private fun active(context: Context): Set<String> {
    val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
    return manager.activeNotifications.mapNotNull { it.tag }.toSet()
  }

  /** On a locked screen, Android shows the public version if the user hides sensitive content. */
  private fun builder(context: Context): NotificationCompat.Builder {
    // Directly the activity: Android 12 blocks a service that opens it.
    val open = Intent(context, MainActivity::class.java).setAction(MainActivity.SHOW_ALERTS)
    val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    return NotificationCompat.Builder(context, CHANNEL)
      .setSmallIcon(R.drawable.ic_alert)
      .setContentIntent(PendingIntent.getActivity(context, 0, open, flags))
      .setAutoCancel(true)
      .setGroup(GROUP)
      .setGroupAlertBehavior(NotificationCompat.GROUP_ALERT_CHILDREN)
      .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
  }
}
