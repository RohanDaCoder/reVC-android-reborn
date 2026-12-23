package com.revc.game.crash

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.compose.setContent
import com.revc.game.R
import com.revc.game.ReVcLog
import com.revc.game.ui.screens.CrashScreen
import java.io.File
import java.io.IOException

/**
 * The crash popup: shows why the game died and what to do next.
 *
 * Two roads lead here: CrashGuard for Kotlin/Java exceptions (launched from
 * the dying process, which is kept alive long enough to display this), and
 * the engine's native signal handler (src/skel/android/signalhandler/
 * SignalHandler.cpp) for SIGSEGV & friends, which execs an "am start" from a
 * fork()ed child. Both pass the reason as an intent extra and the crash_log.txt
 * path for the full details.
 *
 * A third road is the launcher: after a native crash the "am start" popup is
 * best effort, so MainActivity checks for an unshown report on the next start
 * and opens this in MODE_REPORT -- the process is healthy in that case, so
 * there is no Restart button and Close simply finishes the dialog.
 *
 * In the dying-process modes it runs in its own task over the dead game;
 * Close and Restart are both in charge of actually ending the process.
 */
class CrashDialogActivity : ComponentActivity() {

    private var crashFile: File? = null
    private var reason: String = ""
    private var reportMode = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ReVcLog.i("crash dialog: showing")

        reason = intent.getStringExtra(EXTRA_REASON)
            ?.takeIf { it.isNotBlank() }
            ?: getString(R.string.crash_unknown_reason)

        crashFile = intent.getStringExtra(EXTRA_FILE)
            ?.takeIf { it.isNotBlank() }
            ?.let(::File)

        reportMode = intent.getStringExtra(EXTRA_MODE) == MODE_REPORT

        val logPath = crashFile?.absolutePath ?: getString(R.string.crash_log_unavailable)

        setContent {
            CrashScreen.Content(
                reason = reason,
                logPath = if (crashFile != null) logPath else null,
                callbacks = CrashScreen.Callbacks(
                    onCopy = { copyDetails() },
                    onRestart = if (reportMode) null else { { restartApp() } },
                    onClose = { closeApp() },
                ),
            )
        }

        // Back must not drop the user onto a frozen game screen: treat it as Close.
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                closeApp()
            }
        })
    }

    private fun copyDetails() {
        // The log is read here, on the tap, not in onCreate: the native
        // handler may still be flushing the file while this dialog comes up.
        val log = crashFile?.let { readTail(it) }.orEmpty()
        val details = if (log.isBlank()) reason else "$reason\n\n$log"

        val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(
            ClipData.newPlainText(getString(R.string.crash_clipboard_label), details)
        )
        Toast.makeText(this, R.string.crash_copied, Toast.LENGTH_SHORT).show()
    }

    private fun readTail(file: File): String {
        return try {
            val text = file.readText()
            if (text.length > MAX_DETAIL_CHARS) {
                text.substring(text.length - MAX_DETAIL_CHARS)
            } else {
                text
            }
        } catch (ignored: IOException) {
            ""
        }
    }

    private fun restartApp() {
        packageManager.getLaunchIntentForPackage(packageName)?.let { launch ->
            launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            startActivity(launch)
        }
        exit()
    }

    private fun closeApp() {
        exit()
    }

    /**
     * The crashed process behind this dialog is beyond saving (its state is
     * exactly what the popup is about), so leaving is a hard exit. In report
     * mode the process is healthy: closing just returns to the launcher.
     */
    private fun exit() {
        if (reportMode) {
            finish()
            return
        }
        finishAffinity()
        Runtime.getRuntime().exit(0)
    }

    companion object {
        const val EXTRA_REASON = "reason"
        const val EXTRA_FILE = "file"

        /** [EXTRA_MODE] value: reporting a crash from a previous session. */
        const val EXTRA_MODE = "mode"
        const val MODE_REPORT = "report"

        private const val MAX_DETAIL_CHARS = 8000
    }
}
