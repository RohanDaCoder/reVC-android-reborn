package com.revc.game

import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import com.revc.game.databinding.ActivityMainBinding
import java.io.File

/**
 * Launcher screen (Material 3).
 *
 * A calm front door before the game: shows where the game files must live and
 * whether they were found, starts the game, and (wired up by the in-app
 * updater) offers new versions as they appear on the update feed.
 *
 * Replaces the old flow where tapping the icon dropped the user straight into
 * SDL -- and, without the storage permission, straight back out of it with
 * only a toast to explain why.
 */
class MainActivity : AppCompatActivity() {

    private lateinit var binding: ActivityMainBinding

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        binding = ActivityMainBinding.inflate(layoutInflater)
        setContentView(binding.root)

        binding.playButton.setOnClickListener {
            startActivity(Intent(this, GameActivity::class.java))
        }

        binding.versionText.text = getString(R.string.launcher_version, currentVersionName())
    }

    override fun onResume() {
        super.onResume()
        // Coming back from the storage-permission settings screen or from the
        // game itself -- cheap enough to re-check on every resume.
        refreshGameFolderStatus()
    }

    private fun refreshGameFolderStatus() {
        val dir = GameActivity.getGameDir()
        val hasGameFiles = looksLikeGameDir(dir)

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

    private fun currentVersionName(): String {
        return try {
            @Suppress("DEPRECATION")
            packageManager.getPackageInfo(packageName, 0).versionName ?: "?"
        } catch (e: PackageManager.NameNotFoundException) {
            "?"
        }
    }
}
