package com.revc.game

import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity
import com.revc.game.crash.CrashGuard
import com.revc.game.databinding.ActivityMainBinding
import com.revc.game.update.UpdateActivity
import com.revc.game.update.UpdateChecker
import com.revc.game.update.UpdateManifest
import java.io.File

/**
 * Launcher screen.
 *
 * A calm front door before the game: shows where the game files must live
 * and whether they were found, starts the game, and offers new versions as
 * they appear on the update feed (revc_update.json, see com.revc.game.update).
 *
 * The update card opens the dedicated UpdateActivity, which owns the whole
 * download / verify / install flow with live progress.
 */
class MainActivity : AppCompatActivity() {

    private lateinit var binding: ActivityMainBinding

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
        binding.updateButton.setOnClickListener {
            startActivity(Intent(this, UpdateActivity::class.java))
        }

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
        // install-permission settings screen, the update screen, or the game
        // itself -- cheap enough to re-check on every resume.
        refreshGameFolderStatus()
    }

    // --- Game files card ------------------------------------------------------

    private fun refreshGameFolderStatus() {
        val dir = GameActivity.getGameDir()
        val hasGameFiles = looksLikeGameDir(dir)
        ReVcLog.v("launcher: game files ${if (hasGameFiles) "found" else "missing"} in ${dir.absolutePath}")

        binding.gameStatusText.text =
            getString(if (hasGameFiles) R.string.game_files_found else R.string.game_files_missing)
        binding.gameStatusText.setTextColor(
            androidx.core.content.ContextCompat.getColor(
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
        binding.updateCard.visibility = android.view.View.VISIBLE
        binding.updateTitle.text = getString(R.string.update_available, manifest.version)
        binding.updateNotes.text = manifest.notes ?: ""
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
