package com.revc.game.update

import android.app.DownloadManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.Settings
import androidx.core.content.FileProvider
import java.io.File
import java.security.MessageDigest

/**
 * Downloads the release APK with the system DownloadManager (system
 * notification, no extra permissions needed), verifies it against the
 * manifest's sha256, and hands it to the package installer via FileProvider.
 *
 * Requires the REQUEST_INSTALL_PACKAGES permission (declared in the
 * manifest) on Android 8+; [canRequestInstalls] / [openInstallPermissionSettings]
 * take the user through the "install unknown apps" flow when it is missing.
 */
object UpdateInstaller {

    private const val APK_NAME = "revc-update.apk"

    fun apkFile(context: Context): File =
        File(context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), APK_NAME)

    /** Enqueues the download and returns the DownloadManager id for progress tracking. */
    fun download(context: Context, manifest: UpdateManifest): Long {
        apkFile(context).delete() // stale file from a previous attempt
        val request = DownloadManager.Request(Uri.parse(manifest.apkUrl)).apply {
            setTitle("reVC ${manifest.version}")
            setDescription("reVC update")
            setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE)
            setDestinationInExternalFilesDir(context, Environment.DIRECTORY_DOWNLOADS, APK_NAME)
            setAllowedOverMetered(true)
            setAllowedOverRoaming(true)
        }
        val dm = context.getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager
        return dm.enqueue(request)
    }

    /** Lowercase hex sha256 of a file, streamed (APKs are large). */
    fun sha256(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buf = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                digest.update(buf, 0, n)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    /** True when the download's hash matches the manifest (or no hash was published). */
    fun verify(file: File, manifest: UpdateManifest): Boolean {
        val expected = manifest.sha256 ?: return true
        return sha256(file) == expected.lowercase()
    }

    fun canRequestInstalls(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return true
        return context.packageManager.canRequestPackageInstalls()
    }

    /** Opens the system "install unknown apps" settings for this package. */
    fun openInstallPermissionSettings(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return true
        return try {
            val intent = Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:" + context.packageName)
            )
            context.startActivity(intent)
            true
        } catch (e: Exception) {
            try {
                context.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES))
                true
            } catch (e2: Exception) {
                false
            }
        }
    }

    /** Fires the package-installer intent for the downloaded APK. */
    fun install(context: Context): Boolean {
        val file = apkFile(context)
        if (!file.exists()) return false
        val uri = FileProvider.getUriForFile(context, "${context.packageName}.provider", file)
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        return try {
            context.startActivity(intent)
            true
        } catch (e: Exception) {
            false
        }
    }
}
