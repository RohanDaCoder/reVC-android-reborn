package com.revc.game.update

import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import com.revc.game.ReVcLog
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

/**
 * Checks the update feed for a newer release.
 *
 * Rate-limit strategy: the manifest is fetched from mirrors in order, so no
 * single flaky host breaks updates, and NO GitHub API calls are made at all —
 * the APK URL inside the manifest points straight at the release asset
 * (browser_download_url), which is a plain download without per-request
 * quotas:
 *
 *  1. jsDelivr's CDN — aggressively cached copy of the file on the
 *     update-feed branch, no meaningful rate limits
 *  2. raw.githubusercontent.com — the source of truth, mild rate limits
 */
object UpdateChecker {

    private const val OWNER = "RohanDaCoder"
    private const val REPO = "reVC-android-reborn"
    private const val FEED_BRANCH = "update-feed"
    private const val FEED_FILE = "revc_update.json"

    private val manifestUrls = listOf(
        "https://cdn.jsdelivr.net/gh/$OWNER/$REPO@$FEED_BRANCH/$FEED_FILE",
        "https://raw.githubusercontent.com/$OWNER/$REPO/$FEED_BRANCH/$FEED_FILE",
    )

    private const val CONNECT_TIMEOUT_MS = 8000
    private const val READ_TIMEOUT_MS = 8000

    sealed interface Result {
        data class UpdateAvailable(val manifest: UpdateManifest) : Result
        data object UpToDate : Result
        data class Failed(val reason: String) : Result
    }

    /** Runs the check on a worker thread, delivers the result on the main thread. */
    fun checkAsync(context: Context, callback: (Result) -> Unit) {
        val currentVersionCode = currentVersionCode(context)
        ReVcLog.v("update check: start (installed versionCode $currentVersionCode)")
        thread(name = "revc-update-check") {
            val result = checkNow(currentVersionCode)
            ReVcLog.v("update check: $result")
            Handler(Looper.getMainLooper()).post { callback(result) }
        }
    }

    /** Synchronous check for callers already on a worker thread (UpdateActivity). */
    fun checkSync(context: Context): Result = checkNow(currentVersionCode(context))

    fun checkNow(currentVersionCode: Long): Result {
        var lastError: String? = null
        for (url in manifestUrls) {
            try {
                val started = System.currentTimeMillis()
                val body = fetchText(url)
                if (body != null) {
                    val manifest = UpdateManifest.parse(body)
                    ReVcLog.d("update check: manifest from $url in ${System.currentTimeMillis() - started} ms")
                    if (manifest != null) {
                        return if (manifest.versionCode > currentVersionCode) {
                            Result.UpdateAvailable(manifest)
                        } else {
                            Result.UpToDate
                        }
                    }
                    lastError = "malformed manifest from $url"
                    ReVcLog.w("update check: malformed manifest from $url")
                } else {
                    lastError = "non-200 response from $url"
                    ReVcLog.w("update check: non-200 response from $url")
                }
            } catch (e: Exception) {
                lastError = "${e.javaClass.simpleName}: ${e.message}"
                ReVcLog.w("update check: $url failed", e)
            }
        }
        ReVcLog.w("update check: no mirror reachable ($lastError)")
        return Result.Failed(lastError ?: "no mirror reachable")
    }

    private fun fetchText(url: String): String? {
        val conn = URL(url).openConnection() as HttpURLConnection
        try {
            conn.connectTimeout = CONNECT_TIMEOUT_MS
            conn.readTimeout = READ_TIMEOUT_MS
            conn.instanceFollowRedirects = true
            conn.setRequestProperty("Cache-Control", "no-cache")
            if (conn.responseCode != 200) return null
            return conn.inputStream.bufferedReader().use { it.readText() }
        } finally {
            conn.disconnect()
        }
    }

    fun currentVersionCode(context: Context): Long = try {
        @Suppress("DEPRECATION")
        val info = context.packageManager.getPackageInfo(context.packageName, 0)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) info.longVersionCode
        else info.versionCode.toLong()
    } catch (e: PackageManager.NameNotFoundException) {
        -1L
    }
}
