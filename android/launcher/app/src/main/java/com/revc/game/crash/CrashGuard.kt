package com.revc.game.crash

import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Looper
import com.revc.game.GameActivity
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
 * which launches the same dialog through "am start".
 */
object CrashGuard {

    /** 1 MB: crash_log.txt is append-only, so cap it to keep the folder tidy. */
    private const val MAX_LOG_BYTES = 1024 * 1024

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

    private fun versionName(context: Context): String {
        return try {
            @Suppress("DEPRECATION")
            context.packageManager.getPackageInfo(context.packageName, 0).versionName ?: "?"
        } catch (e: Exception) {
            "?"
        }
    }
}
