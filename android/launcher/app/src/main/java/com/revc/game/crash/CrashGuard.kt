package com.revc.game.crash

import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Looper
import com.revc.game.GameActivity
import com.revc.game.R
import com.revc.game.ReVcLog
import java.io.File
import java.io.PrintWriter
import java.io.StringWriter
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Last-resort handler for uncaught Kotlin/Java exceptions.
 *
 * Catches the crash, writes a full report to the same crash_log.txt the
 * native engine writes (in the game folder, falling back to app storage when
 * the game folder is not writable), and shows the crash popup
 * (CrashDialogActivity) with the reason.
 *
 * Showing a window from a crashing process is the tricky part: when the main
 * thread crashes its message loop has already unwound, so the activity would
 * have nothing to run on. The classic trick (used by CustomActivityOnCrash
 * and friends) is to re-enter Looper.loop() from inside the handler -- the
 * crashed callback has returned by then, and the loop happily dispatches the
 * crash dialog's lifecycle. The dialog is in charge of ending the process.
 *
 * Native crashes (SIGSEGV & friends) never arrive here; they are caught by
 * the engine's signal handler in src/skel/android/signalhandler/SignalHandler.cpp,
 * which writes a report to the same crash_log.txt and launches the same dialog
 * through "am start". That at-crash-time popup is best effort (the fork+exec
 * path is not guaranteed on every Android version), so the launcher also
 * checks [pendingNativeReport] on start and shows the report once there.
 */
object CrashGuard {

    /** 1 MB: crash_log.txt is append-only, so cap it to keep the folder tidy. */
    private const val MAX_LOG_BYTES = 1024 * 1024

    private const val PREFS_NAME = "revc_crash_guard"
    private const val PREF_NATIVE_REPORT_SIZE = "native_report_size"

    /** Only the tail of crash_log.txt is scanned for the reason line. */
    private const val TAIL_CHARS = 8192

    @Volatile
    private var installed = false

    private var previousHandler: Thread.UncaughtExceptionHandler? = null

    fun install(context: Context) {
        if (installed) return
        installed = true
        previousHandler = Thread.getDefaultUncaughtExceptionHandler()
        val appContext = context.applicationContext
        Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
            handleCrash(appContext, thread, throwable)
        }
    }

    private fun handleCrash(context: Context, thread: Thread, throwable: Throwable) {
        val reason = shortReason(throwable)
        ReVcLog.e("uncaught exception on thread ${thread.name}: $reason", throwable)
        val file = writeReport(context, thread, throwable)

        var dialogStarted = false
        try {
            context.startActivity(
                Intent(context, CrashDialogActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    .putExtra(CrashDialogActivity.EXTRA_REASON, reason)
                    .putExtra(CrashDialogActivity.EXTRA_FILE, file?.absolutePath ?: "")
            )
            dialogStarted = true
        } catch (ignored: Exception) {
            // Cannot start the dialog (e.g. background activity restriction on
            // Android 10+). The report file is still on disk; let the previous
            // handler do the default thing so the process still dies cleanly.
        }
        if (!dialogStarted) {
            val chain = previousHandler
            if (chain != null) {
                chain.uncaughtException(thread, throwable)
            } else {
                Runtime.getRuntime().exit(10)
            }
            return
        }

        if (thread === Looper.getMainLooper().thread) {
            // Main-thread crash: the loop has unwound past the crashing
            // callback; re-entering it lets the dialog run. Does not return.
            Looper.loop()
        } else {
            // Background-thread crash: the main thread is healthy and will run
            // the dialog. Park this thread so the default uncaught-exception
            // kill does not tear the dialog (and the process) down.
            while (true) {
                try {
                    Thread.sleep(60_000L)
                } catch (ignored: InterruptedException) {
                }
            }
        }
    }

    /**
     * The popup headline: exception class, message and the topmost frame --
     * enough to say *why* the game died without a wall of text.
     */
    private fun shortReason(throwable: Throwable): String {
        val top = throwable.stackTrace.firstOrNull()
        return buildString {
            append(throwable.javaClass.name)
            throwable.message?.let { append(": ").append(it) }
            append('\n')
            if (top != null) {
                append("at ").append(top.className).append('.')
                    .append(top.methodName)
                    .append('(').append(top.fileName)
                    .append(':').append(top.lineNumber).append(')')
            }
        }
    }

    private fun writeReport(context: Context, thread: Thread, throwable: Throwable): File? {
        val stamp = SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(Date())
        val stack = StringWriter().also { throwable.printStackTrace(PrintWriter(it)) }.toString().trim()

        val report = buildString {
            appendLine()
            appendLine("==== reVC Java crash ($stamp) ====")
            appendLine("Thread: ${thread.name}")
            appendLine("Device: ${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}")
            appendLine("App: ${versionName(context)}")
            appendLine(shortReason(throwable))
            appendLine(stack)
            appendLine()
        }

        // Preferred location: the game folder, next to the native crash log,
        // so every piece of crash evidence is in one user-visible place.
        return try {
            File(GameActivity.getGameDir(), "crash_log.txt").let {
                it.appendCapped(report)
                ReVcLog.i("crash report written to ${it.absolutePath}")
                it
            }
        } catch (ignored: Exception) {
            try {
                File(context.filesDir, "crash_log.txt").let {
                    it.appendCapped(report)
                    ReVcLog.i("crash report written to ${it.absolutePath} (fallback location)")
                    it
                }
            } catch (ignored: Exception) {
                ReVcLog.w("crash report could not be written", ignored)
                null
            }
        }
    }

    /** appendText, but start a fresh file once the log outgrows [MAX_LOG_BYTES]. */
    private fun File.appendCapped(text: String) {
        if (exists() && length() > MAX_LOG_BYTES) delete()
        appendText(text)
    }

    // --- Native crash reports (previous session) ---------------------------------

    /**
     * The crash log the native signal handler appends to (same file Java
     * reports go to). Null when it does not exist / the folder is unreadable.
     */
    fun nativeReportFile(context: Context): File? = try {
        GameActivity.getGameDir().resolve("crash_log.txt").takeIf { it.exists() }
    } catch (ignored: Exception) {
        null
    }

    /**
     * The last native crash report, unless it was already shown: the log is
     * append-only, so its current size doubles as the "already seen" marker.
     * Returns a one-line reason (the "signal:" line the handler writes), or
     * null when there is nothing new to show.
     */
    fun pendingNativeReport(context: Context): String? {
        val file = nativeReportFile(context) ?: return null
        return try {
            val size = file.length()
            val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            if (size == 0L || size == prefs.getLong(PREF_NATIVE_REPORT_SIZE, -1L)) return null
            extractReason(file)
                ?: context.getString(R.string.crash_previous_session)
        } catch (ignored: Exception) {
            null
        }
    }

    /** Records the current report as shown; call right after displaying it. */
    fun markNativeReportShown(context: Context) {
        try {
            nativeReportFile(context)?.let {
                context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
                    .edit()
                    .putLong(PREF_NATIVE_REPORT_SIZE, it.length())
                    .apply()
            }
        } catch (ignored: Exception) {
        }
    }

    /** The "signal: ..." (or header) line of the last native report. */
    private fun extractReason(file: File): String? = try {
        val text = file.readText()
        val tail = if (text.length > TAIL_CHARS) text.substring(text.length - TAIL_CHARS) else text
        tail.lineSequence().lastOrNull { it.startsWith("signal: ") }
            ?: tail.lineSequence().lastOrNull { it.startsWith("==== reVC native crash") }
    } catch (ignored: Exception) {
        null
    }

    private fun versionName(context: Context): String {
        return try {
            @Suppress("DEPRECATION")
            context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: "?"
        } catch (e: Exception) {
            "?"
        }
    }
}
