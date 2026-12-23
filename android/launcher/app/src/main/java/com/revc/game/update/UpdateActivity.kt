package com.revc.game.update

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.lifecycleScope
import com.revc.game.ReVcLog
import com.revc.game.crash.CrashGuard
import com.revc.game.ui.screens.UpdateScreen
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The dedicated update launcher screen. Self-contained: on open it checks
 * the update feed itself (so it is always fresh), then walks the user
 * through download (live percentage / speed / size / ETA), sha256
 * verification, and the package installer.
 *
 * Replaces the DownloadManager flow the old launcher card used: the system
 * download only surfaced a notification, while this screen shows exactly
 * what is happening with the APK byte for byte.
 */
class UpdateActivity : ComponentActivity() {

    private var phase by mutableStateOf<UpdateScreen.Phase>(UpdateScreen.Phase.Checking)

    private var downloader: UpdateDownloader? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ReVcLog.i("update screen: open")
        CrashGuard.install(this)

        setContent {
            UpdateScreen.Content(
                phase = phase,
                callbacks = UpdateScreen.Callbacks(
                    onDownload = { manifest -> startDownload(manifest) },
                    onCancel = { cancelDownload() },
                    onInstall = { install() },
                    onRetry = { recheck() },
                    onClose = { finish() },
                ),
            )
        }

        recheck()
    }

    override fun onDestroy() {
        downloader?.cancel()
        super.onDestroy()
    }

    private fun recheck() {
        phase = UpdateScreen.Phase.Checking
        lifecycleScope.launch {
            val result = withContext(Dispatchers.IO) {
                UpdateChecker.checkSync(this@UpdateActivity)
            }
            phase = when (result) {
                is UpdateChecker.Result.UpdateAvailable ->
                    UpdateScreen.Phase.Available(result.manifest)

                UpdateChecker.Result.UpToDate ->
                    UpdateScreen.Phase.UpToDate

                is UpdateChecker.Result.Failed ->
                    UpdateScreen.Phase.CheckFailed(result.reason)
            }
        }
    }

    private fun startDownload(manifest: UpdateManifest) {
        // Android 8+: the user must allow this app to install packages once,
        // in system settings. Ask before spending the user's data.
        if (!UpdateInstaller.canRequestInstalls(this)) {
            val opened = UpdateInstaller.openInstallPermissionSettings(this)
            ReVcLog.i("update screen: install permission missing (settings opened: $opened)")
            return
        }

        phase = UpdateScreen.Phase.Downloading(manifest, null)
        lifecycleScope.launch {
            val dl = UpdateDownloader { progress ->
                // Hop to the main thread for the Compose state write.
                launch(Dispatchers.Main) {
                    phase = UpdateScreen.Phase.Downloading(manifest, progress)
                }
            }.also { downloader = it }

            val result = withContext(Dispatchers.IO) { dl.download(this@UpdateActivity, manifest) }
            downloader = null

            when (result) {
                is UpdateDownloader.Result.Cancelled -> {
                    ReVcLog.i("update screen: download cancelled by user")
                    phase = UpdateScreen.Phase.Available(manifest)
                }

                is UpdateDownloader.Result.Failure -> {
                    ReVcLog.w("update screen: download failed: ${result.reason}")
                    phase = UpdateScreen.Phase.Failed(result.reason)
                }

                is UpdateDownloader.Result.Success -> verify(result.file, manifest)
            }
        }
    }

    private fun verify(file: java.io.File, manifest: UpdateManifest) {
        phase = UpdateScreen.Phase.Verifying(manifest)
        lifecycleScope.launch {
            val ok = withContext(Dispatchers.IO) {
                UpdateInstaller.verify(file, manifest)
            }
            if (ok) {
                phase = UpdateScreen.Phase.Ready(manifest)
            } else {
                file.delete()
                phase = UpdateScreen.Phase.Failed("checksum mismatch -- download deleted")
            }
        }
    }

    private fun cancelDownload() {
        downloader?.cancel()
    }

    private fun install() {
        if (!UpdateInstaller.install(this)) {
            phase = UpdateScreen.Phase.Failed("could not launch the package installer")
        }
    }
}
