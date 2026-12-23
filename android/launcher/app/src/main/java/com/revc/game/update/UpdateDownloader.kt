package com.revc.game.update

import android.content.Context
import com.revc.game.ReVcLog
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL

/**
 * Streams the release APK with HttpURLConnection and reports live progress:
 * percentage, transfer speed (sliding window) and ETA. This replaces the
 * system DownloadManager for in-app updates, whose progress could only be
 * polled coarsely -- here every state is ours to show.
 *
 * The caller runs [download] on a worker thread/coroutine; [onProgress] is
 * invoked on that same thread (hop to the UI thread yourself, e.g. with
 * withContext(Dispatchers.Main)).
 */
class UpdateDownloader(private val onProgress: (Progress) -> Unit) {

    /** Live transfer snapshot; totalBytes null when the server sends no length. */
    data class Progress(
        val bytesRead: Long,
        val totalBytes: Long?,
        val speedBps: Long,
    ) {
        val percent: Int?
            get() = totalBytes?.takeIf { it > 0 }?.let { (bytesRead * 100 / it).toInt() }

        val etaSeconds: Long?
            get() {
                if (totalBytes == null || speedBps <= 0) return null
                val remaining = totalBytes - bytesRead
                return if (remaining <= 0) 0L else remaining / speedBps
            }
    }

    sealed interface Result {
        data class Success(val file: File) : Result
        data class Failure(val reason: String) : Result
        data object Cancelled : Result
    }

    @Volatile
    private var cancelled = false

    /** Abort the running download (if any); safe to call from any thread. */
    fun cancel() {
        cancelled = true
    }

    fun download(context: Context, manifest: UpdateManifest): Result {
        cancelled = false
        val target = UpdateInstaller.apkFile(context)
        val part = File(target.parentFile, target.name + ".part")
        part.delete()
        target.delete()

        ReVcLog.i("update download: starting ${manifest.apkUrl}")
        val started = System.currentTimeMillis()
        var bytesRead = 0L
        try {
            val conn = URL(manifest.apkUrl).openConnection() as HttpURLConnection
            try {
                conn.connectTimeout = CONNECT_TIMEOUT_MS
                conn.readTimeout = READ_TIMEOUT_MS
                conn.instanceFollowRedirects = true
                conn.setRequestProperty("Cache-Control", "no-cache")

                val code = conn.responseCode
                if (code != 200) {
                    ReVcLog.w("update download: HTTP $code")
                    return Result.Failure("HTTP $code")
                }

                val declaredTotal = conn.contentLengthLong
                val total = when {
                    declaredTotal > 0 -> declaredTotal
                    (manifest.size ?: 0) > 0 -> manifest.size
                    else -> null
                }

                var lastReport = 0L
                val samples = ArrayDeque<Sample>() // (tMs, bytesRead)

                conn.inputStream.use { input ->
                    part.outputStream().use { output ->
                        val buffer = ByteArray(BUFFER_BYTES)
                        while (true) {
                            if (cancelled) {
                                part.delete()
                                ReVcLog.i("update download: cancelled at $bytesRead bytes")
                                return Result.Cancelled
                            }
                            val n = input.read(buffer)
                            if (n < 0) break
                            output.write(buffer, 0, n)
                            bytesRead += n

                            val now = System.currentTimeMillis()
                            samples.addLast(Sample(now, bytesRead))
                            while (samples.size > 2 && now - samples.first().tMs > SPEED_WINDOW_MS) {
                                samples.removeFirst()
                            }

                            // Throttle progress reports to ~4 Hz.
                            if (now - lastReport >= REPORT_INTERVAL_MS) {
                                lastReport = now
                                val speed = speedOf(samples, now, bytesRead)
                                onProgress(Progress(bytesRead, total, speed))
                            }
                        }
                    }
                }

                if (!part.renameTo(target)) {
                    part.delete()
                    ReVcLog.w("update download: could not move ${part.name} into place")
                    return Result.Failure("could not finalize download")
                }

                val speed = speedOf(samples, System.currentTimeMillis(), bytesRead)
                onProgress(Progress(bytesRead, if (total != null && total < bytesRead) bytesRead else total, speed))
                ReVcLog.i(
                    "update download: finished ${bytesRead} bytes in " +
                            "${(System.currentTimeMillis() - started) / 1000.0} s " +
                            "(~${speed / 1024} KiB/s)"
                )
                return Result.Success(target)
            } finally {
                conn.disconnect()
            }
        } catch (e: SecurityException) {
            part.delete()
            ReVcLog.w("update download: blocked", e)
            return Result.Failure("network blocked: ${e.message}")
        } catch (e: IOException) {
            part.delete()
            ReVcLog.w("update download: failed at $bytesRead bytes", e)
            return Result.Failure(e.message ?: e.javaClass.simpleName)
        }
    }

    private fun speedOf(
        samples: ArrayDeque<Sample>,
        now: Long,
        bytesRead: Long,
    ): Long {
        val first = samples.firstOrNull() ?: return 0
        val elapsedMs = now - first.tMs
        if (elapsedMs < 250 || bytesRead <= first.bytes) return 0
        return (bytesRead - first.bytes) * 1000 / elapsedMs
    }

    private data class Sample(val tMs: Long, val bytes: Long)

    companion object {
        private const val CONNECT_TIMEOUT_MS = 15_000
        private const val READ_TIMEOUT_MS = 15_000
        private const val BUFFER_BYTES = 64 * 1024
        private const val SPEED_WINDOW_MS = 3_000
        private const val REPORT_INTERVAL_MS = 250
    }
}
