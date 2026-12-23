package com.revc.game

import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.revc.game.crash.CrashDialogActivity
import com.revc.game.crash.CrashGuard
import com.revc.game.ui.screens.LauncherScreen
import com.revc.game.update.UpdateActivity
import com.revc.game.update.UpdateChecker
import com.revc.game.update.UpdateManifest
import java.io.File

/**
 * Launcher screen (Compose, reVC design system -- no Material).
 *
 * A calm front door before the game: shows where the game files must live
 * and whether they were found, starts the game, and offers new versions as
 * they appear on the update feed (revc_update.json). The update card opens
 * the dedicated UpdateActivity, which owns the download / verify / install
 * flow with live progress.
 */
class MainActivity : ComponentActivity() {

    private var versionName by mutableStateOf("?")
    private var gameFilesFound by mutableStateOf<Boolean?>(null)
    private var update by mutableStateOf<UpdateManifest?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        versionName = currentVersionName()
        ReVcLog.i("launcher: onCreate (version $versionName)")

        // The launcher is a normal Kotlin app: cover it with the same crash
        // popup as the game (see CrashGuard for how it works).
        CrashGuard.install(this)

        // A native crash (SIGSEGV and friends) during the previous session left
        // a report in the game folder. The at-crash-time popup is best effort
        // (the signal handler's fork+exec "am start" does not work on every
        // Android version), so this is the guaranteed path: show the report
        // once, before anything else grabs the attention.
        CrashGuard.pendingNativeReport(this)?.let { reason ->
            CrashGuard.markNativeReportShown(this)
            startActivity(
                Intent(this, CrashDialogActivity::class.java)
                    .putExtra(CrashDialogActivity.EXTRA_REASON, reason)
                    .putExtra(
                        CrashDialogActivity.EXTRA_FILE,
                        CrashGuard.nativeReportFile(this)?.absolutePath ?: ""
                    )
                    .putExtra(CrashDialogActivity.EXTRA_MODE, CrashDialogActivity.MODE_REPORT)
            )
        }

        setContent {
            LauncherScreen.Content(
                state = LauncherScreen.State(
                    versionName = versionName,
                    gameFilesFound = gameFilesFound,
                    gameDirPath = GameActivity.getGameDir().absolutePath,
                    update = update,
                ),
                callbacks = LauncherScreen.Callbacks(
                    onPlay = { startActivity(Intent(this, GameActivity::class.java)) },
                    onUpdate = { startActivity(Intent(this, UpdateActivity::class.java)) },
                ),
            )
        }

        // Quiet by design: only an available update (or nothing) shows up on
        // the launcher -- no "check failed" noise on a plane.
        UpdateChecker.checkAsync(this) { result ->
            if (result is UpdateChecker.Result.UpdateAvailable) {
                ReVcLog.i("launcher: update available: v${result.manifest.version}")
                update = result.manifest
            }
        }
    }

    override fun onResume() {
        super.onResume()
        // Coming back from the storage-permission settings screen, the
        // install-permission settings screen, the update screen, or the game
        // itself -- cheap enough to re-check on every resume.
        refreshGameFolderStatus()
    }

    // --- Game files status ------------------------------------------------------

    private fun refreshGameFolderStatus() {
        val dir = GameActivity.getGameDir()
        val found = looksLikeGameDir(dir)
        ReVcLog.v("launcher: game files ${if (found) "found" else "missing"} in ${dir.absolutePath}")
        gameFilesFound = found
    }

    /**
     * Heuristic for "the user actually copied their GTA:VC files in": the big
     * archive, or the classic models/ + data/ folder pair. Anything less and
     * the engine would boot straight into a missing-files error anyway.
     */
    private fun looksLikeGameDir(dir: File): Boolean {
        if (!dir.isDirectory) return false
        if (File(dir, "models/gta_vc.img").exists()) return true
        if (File(dir, "gta_vc.img").exists()) return true
        return File(dir, "models").isDirectory && File(dir, "data").isDirectory
    }

    // --- Misc -------------------------------------------------------------------

    private fun currentVersionName(): String {
        return try {
            @Suppress("DEPRECATION")
            packageManager.getPackageInfo(packageName, 0).versionName ?: "?"
        } catch (e: PackageManager.NameNotFoundException) {
            "?"
        }
    }
}
