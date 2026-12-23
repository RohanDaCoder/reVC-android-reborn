package com.revc.game

import android.app.DownloadManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.os.Bundle
import android.view.View
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import com.revc.game.crash.CrashGuard
import com.revc.game.databinding.ActivityMainBinding
import com.revc.game.update.UpdateChecker
import com.revc.game.update.UpdateInstaller
import com.revc.game.update.UpdateManifest
import java.io.File
/**
 * Launcher screen (Material 3).
 *
 * A calm front door before the game: shows where the game files must live and
 * whether they were found, starts the game, and offers new versions as they
 * appear on the update feed (revc_update.json, see com.revc.game.update).
 *
 * Replaces the old flow where tapping the icon dropped the user straight into
 * SDL -- and, without the storage permission, straight back out of it with
 * only a toast to explain why.
 */
class MainActivity : AppCompatActivity() {

    private lateinit var binding: ActivityMainBinding

    private var pendingUpdate: UpdateManifest? = null
    private var downloadId: Long = -1

    private enum class UpdateUiState { HIDDEN, READY_TO_DOWNLOAD, DOWNLOADING, READY_TO_INSTALL }
    private var updateUiState = UpdateUiState.HIDDEN

    private val downloadCompleteReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action != DownloadManager.ACTION_DOWNLOAD_COMPLETE) return
            if (intent.getLongExtra(DownloadManager.EXTRA_DOWNLOAD_ID, -1) != downloadId) return
            val manifest = pendingUpdate ?: return
            handleDownloadComplete(manifest)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ReVcLog.i("launcher: onCreate (version ${currentVersionName()})")

        // The launcher is a normal Kotlin app: cover it with the same crash
        // popup as the game (see CrashGuard for how it works).
        CrashGuard.install(this)

        binding = ActivityMainBinding.inflate(layoutInflater)
        setContentView(binding.root)

        binding.playButton.setOnClickListener {
            startActivity(Intent(this, GameActivity::class.java))
        }
        binding.updateButton.setOnClickListener { onUpdateButtonClicked() }

        binding.versionText.text = getString(R.string.launcher_version, currentVersionName())

        // Quiet by design: only an available update (or nothing) shows up on
        // the launcher -- no "check failed" noise on a plane.
        UpdateChecker.checkAsync(this) { result ->
            if (result is UpdateChecker.Result.UpdateAvailable) showUpdate(result.manifest)
        }
    }

    override fun onResume() {
        super.onResume()
        // Coming back from the storage-permission settings screen, the
        // install-permission settings screen, or the game itself -- cheap
        // enough to re-check on every resume.
        refreshGameFolderStatus()
    }

    override fun onStart() {
        super.onStart()
        ContextCompat.registerReceiver(
            this,
            downloadCompleteReceiver,
            IntentFilter(DownloadManager.ACTION_DOWNLOAD_COMPLETE),
            ContextCompat.RECEIVER_NOT_EXPORTED
        )
    }

    override fun onStop() {
        super.onStop()
        unregisterReceiver(downloadCompleteReceiver)
    }

    // --- Game files card ------------------------------------------------------

    private fun refreshGameFolderStatus() {
        val dir = GameActivity.getGameDir()
        val hasGameFiles = looksLikeGameDir(dir)
        ReVcLog.v("launcher: game files ${if (hasGameFiles) "found" else "missing"} in ${dir.absolutePath}")

        binding.gameStatusText.text =
            getString(if (hasGameFiles) R.string.game_files_found else R.string.game_files_missing)
        binding.gameStatusText.setTextColor(
            ContextCompat.getColor(
                this,
                if (hasGameFiles) R.color.vc_status_ok else R.color.vc_status_bad
            )
        )
        binding.gamePathText.text = dir.absolutePath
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

    // --- Update card ------------------------------------------------------------

    private fun showUpdate(manifest: UpdateManifest) {
        pendingUpdate = manifest
        updateUiState = UpdateUiState.READY_TO_DOWNLOAD
        binding.updateCard.visibility = View.VISIBLE
        binding.updateTitle.text = getString(R.string.update_available, manifest.version)
        binding.updateNotes.text = manifest.notes ?: ""
        binding.updateButton.isEnabled = true
        binding.updateButton.setText(R.string.update_download)
    }

    private fun onUpdateButtonClicked() {
        when (updateUiState) {
            UpdateUiState.HIDDEN, UpdateUiState.DOWNLOADING -> Unit

            UpdateUiState.READY_TO_DOWNLOAD -> {
                val manifest = pendingUpdate ?: return
                if (!UpdateInstaller.canRequestInstalls(this)) {
                    // Android 8+: the user must allow this app to install
                    // packages once, in system settings.
                    val opened = UpdateInstaller.openInstallPermissionSettings(this)
                    if (opened) {
                        Toast.makeText(
                            this,
                            R.string.update_install_permission_hint,
                            Toast.LENGTH_LONG
                        ).show()
                    }
                    return
                }
                updateUiState = UpdateUiState.DOWNLOADING
                binding.updateButton.isEnabled = false
                binding.updateButton.setText(R.string.update_downloading)
                downloadId = UpdateInstaller.download(this, manifest)
            }

            UpdateUiState.READY_TO_INSTALL -> {
                UpdateInstaller.install(this)
            }
        }
    }

    private fun handleDownloadComplete(manifest: UpdateManifest) {
        val dm = getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
        val cursor = dm.query(DownloadManager.Query().setFilterById(downloadId))
        var status = DownloadManager.STATUS_FAILED
        if (cursor.moveToFirst()) {
            status = cursor.getInt(cursor.getColumnIndexOrThrow(DownloadManager.COLUMN_STATUS))
        }
        cursor.close()

        if (status != DownloadManager.STATUS_SUCCESSFUL) {
            resetUpdateButton()
            Toast.makeText(this, R.string.update_failed, Toast.LENGTH_LONG).show()
            return
        }

        val file = UpdateInstaller.apkFile(this)
        if (!UpdateInstaller.verify(file, manifest)) {
            file.delete()
            resetUpdateButton()
            Toast.makeText(this, R.string.update_verify_failed, Toast.LENGTH_LONG).show()
            return
        }

        updateUiState = UpdateUiState.READY_TO_INSTALL
        binding.updateButton.isEnabled = true
        binding.updateButton.setText(R.string.update_ready)
    }

    private fun resetUpdateButton() {
        updateUiState = UpdateUiState.READY_TO_DOWNLOAD
        binding.updateButton.isEnabled = true
        binding.updateButton.setText(R.string.update_download)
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
