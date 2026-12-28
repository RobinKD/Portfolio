package io.github.robinkd.portfolio

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.os.Handler
import android.os.Looper
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import org.json.JSONObject

/** What Rust does, in `crates/app/src/android.rs`. Loading the library again does nothing. */
object AlertCheck {
  init {
    System.loadLibrary("portfolio_app")
  }

  /**
   * Takes up to some minutes. Returns the notifications to show as JSON, an empty text if the next
   * checks are useless, or null after a failure.
   */
  external fun check(folder: String, run: Int): String?

  /** The run ends soon, without any trace unless it was already at its end. */
  external fun stop(run: Int)
}

/**
 * Checks the alerts about every hour, even if the application is closed. Android decides when, and
 * calls everything here in the main thread.
 */
class AlertJob : JobService() {
  /** Null once Android no longer waits for the end. */
  private var parameters: JobParameters? = null
  private var run = 0
  private var isStopped = false

  override fun onStartJob(parameters: JobParameters): Boolean {
    // The page checks by itself, and shows what is reached.
    if (MainActivity.isInFront) return false
    if (!AlertNotifications.areAllowed(this)) {
      cancel(this)
      return false
    }
    this.parameters = parameters
    lastRun += 1
    run = lastRun
    isStopped = false
    running = this
    val current = run
    thread(name = "alerts") {
      val told = runCatching { AlertCheck.check(dataDir.absolutePath, current) }.getOrNull()
      Handler(Looper.getMainLooper()).post { finish(current, told) }
    }
    return true
  }

  /** Nothing was recorded: the next check does it all. */
  override fun onStopJob(parameters: JobParameters): Boolean {
    this.parameters = null
    leaveToPage()
    return false
  }

  private fun finish(ended: Int, told: String?) {
    // Even after a stop, which can come too late: an alert is only told once.
    if (!told.isNullOrEmpty()) AlertNotifications.show(this, JSONObject(told))
    if (ended != run) return
    // Unless the user has just opened the application and may have turned the checks on.
    if (told == "" && !isStopped) cancel(this)
    // Another job can have started since Android stopped this one, and the page must still stop it.
    if (running === this) running = null
    parameters?.let { jobFinished(it, false) }
    parameters = null
  }

  companion object {
    private const val ID = 1
    private val PERIOD = TimeUnit.HOURS.toMillis(1)

    private var lastRun = 0
    private var running: AlertJob? = null

    /** Nothing changes if it is already scheduled: the hour does not start again. */
    fun schedule(context: Context) {
      val scheduler = scheduler(context)
      if (scheduler.getPendingJob(ID)?.intervalMillis == PERIOD) return
      val service = ComponentName(context, AlertJob::class.java)
      val job =
        JobInfo.Builder(ID, service)
          .setPeriodic(PERIOD)
          .setPersisted(true)
          .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
      scheduler.schedule(job.build())
    }

    fun cancel(context: Context) = scheduler(context).cancel(ID)

    /** Stops the check under way, which would be in the way of the page. */
    fun leaveToPage() {
      running?.let {
        it.isStopped = true
        AlertCheck.stop(it.run)
      }
    }

    private fun scheduler(context: Context) =
      context.getSystemService(Context.JOB_SCHEDULER_SERVICE) as JobScheduler
  }
}
