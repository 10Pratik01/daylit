package app.planner.alarm

import android.Manifest
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.RingtoneManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import app.planner.MainActivity
import app.planner.data.DateKey
import app.planner.data.Repo
import app.planner.data.isDone
import app.planner.data.upcomingAlarms
import java.time.LocalDateTime
import java.time.ZoneId

/**
 * Item alarms. Only the next one is set with AlarmManager (as an alarm clock, so it rings on time even in Doze); when it
 * fires, every alarm due at that minute rings (alarm sound, repeating until you act) and the following one is set.
 * Rescheduled after every save, at boot and when the time zone or clock changes.
 */
object Alarms {
    const val CHANNEL = "alarms"
    private const val REQ_NEXT = 1

    fun schedule(context: Context) {
        val app = context.applicationContext
        val am = app.getSystemService(AlarmManager::class.java) ?: return
        val pi = PendingIntent.getBroadcast(app, REQ_NEXT, Intent(app, AlarmReceiver::class.java), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val next = Repo.data.value.upcomingAlarms(LocalDateTime.now()).firstOrNull()
        if (next == null) { am.cancel(pi); return }
        val at = next.third.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        val canExact = Build.VERSION.SDK_INT < Build.VERSION_CODES.S || am.canScheduleExactAlarms()
        if (canExact) am.setAlarmClock(AlarmManager.AlarmClockInfo(at, openApp(app)), pi)
        else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)   // no exact-alarm permission: may be a few minutes late
    }

    private fun openApp(c: Context) = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java).putExtra("tab", "today"), PendingIntent.FLAG_IMMUTABLE)

    fun channel(c: Context) {
        val nm = c.getSystemService(NotificationManager::class.java) ?: return
        if (nm.getNotificationChannel(CHANNEL) != null) return
        nm.createNotificationChannel(NotificationChannel(CHANNEL, "Alarms", NotificationManager.IMPORTANCE_HIGH).apply {
            description = "Alarms you set on plan items"
            setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM),
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
            enableVibration(true)
        })
    }

    /** Ring one alarm: a heads-up notification whose sound repeats until it is opened, marked done, snoozed or swiped away. */
    fun ring(c: Context, id: String, day: String, title: String, text: String) {
        if (Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(c, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
        channel(c)
        val code = (id + day).hashCode()
        fun action(a: String) = PendingIntent.getBroadcast(c, code xor a.hashCode(),
            Intent(c, AlarmActionReceiver::class.java).setAction(a).putExtra("id", id).putExtra("day", day).putExtra("title", title).putExtra("text", text),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val n = NotificationCompat.Builder(c, CHANNEL)
            .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
            .setContentTitle(title).setContentText(text)
            .setCategory(NotificationCompat.CATEGORY_ALARM).setPriority(NotificationCompat.PRIORITY_MAX)
            .setContentIntent(openApp(c)).setAutoCancel(true)
            .addAction(0, "Done", action("done")).addAction(0, "Snooze 10 min", action("snooze"))
            .build().apply { flags = flags or Notification.FLAG_INSISTENT }
        c.getSystemService(NotificationManager::class.java)?.notify(code, n)
    }
}

/** The next alarm time arrived: ring everything due now (within the last 2 minutes), then set the following one. */
class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Repo.init(context)
        val now = LocalDateTime.now()
        if (intent.getBooleanExtra("snooze", false)) {
            Alarms.ring(context, intent.getStringExtra("id") ?: return, intent.getStringExtra("day") ?: "", intent.getStringExtra("title") ?: "Alarm", "Snoozed · " + (intent.getStringExtra("text") ?: ""))
            return
        }
        Repo.data.value.upcomingAlarms(now.minusMinutes(2), 1).filter { !it.third.isAfter(now.plusSeconds(30)) }.forEach { (it, day, _) ->
            val time = it.time?.let(DateKey::timeLabel) ?: "today"
            Alarms.ring(context, it.id, day, it.title, if ((it.alarm ?: 0) == 0) "Now · $time" else "In ${DateKey.durationLabel(it.alarm!!)} · $time")
        }
        Alarms.schedule(context)
    }
}

/** Done / Snooze buttons on a ringing alarm. */
class AlarmActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getStringExtra("id") ?: return
        val day = intent.getStringExtra("day") ?: return
        context.getSystemService(NotificationManager::class.java)?.cancel((id + day).hashCode())
        Repo.init(context)
        when (intent.action) {
            "done" -> if (Repo.data.value.items.firstOrNull { it.id == id }?.isDone(day) == false) { Repo.toggleItem(id, day); Repo.saveNow() }
            "snooze" -> {
                val am = context.getSystemService(AlarmManager::class.java) ?: return
                val pi = PendingIntent.getBroadcast(context, (id + day).hashCode(),
                    Intent(context, AlarmReceiver::class.java).putExtra("snooze", true).putExtra("id", id).putExtra("day", day)
                        .putExtra("title", intent.getStringExtra("title")).putExtra("text", intent.getStringExtra("text")),
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, System.currentTimeMillis() + 10 * 60_000, pi)
            }
        }
    }
}

/** After a reboot, an app update or a clock / time-zone change, set the next alarm again. */
class AlarmRescheduleReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) { Repo.init(context); Alarms.schedule(context) }
}
