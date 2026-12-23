package com.revc.game.update

import org.json.JSONException
import org.json.JSONObject

/**
 * Parsed revc_update.json — the update-feed manifest the release workflow
 * publishes on the 'update-feed' branch. See docs/RELEASES.md for the spec:
 *
 * {
 *   "version":     "1.1.0",                       // tag without the leading v
 *   "versionCode": 10100,                          // must increase monotonically
 *   "apkUrl":      "https://github.com/…/reVC-android-v1.1.0.apk",
 *   "sha256":      "…",                            // hex digest of the APK
 *   "size":        12345678,                       // bytes
 *   "releaseUrl":  "https://github.com/…/tag/v1.1.0",
 *   "notes":       "…",                            // short release notes
 *   "timestamp":   "2026-12-23T14:00:00Z"
 * }
 */
data class UpdateManifest(
    val version: String,
    val versionCode: Long,
    val apkUrl: String,
    val sha256: String?,
    val size: Long?,
    val releaseUrl: String?,
    val notes: String?,
    val timestamp: String?,
) {
    companion object {
        fun parse(json: String): UpdateManifest? {
            return try {
                val o = JSONObject(json)
                val version = o.optString("version")
                val apkUrl = o.optString("apkUrl")
                val versionCode = o.optLong("versionCode", -1L)
                if (version.isBlank() || apkUrl.isBlank() || versionCode < 0) {
                    null
                } else {
                    UpdateManifest(
                        version = version,
                        versionCode = versionCode,
                        apkUrl = apkUrl,
                        sha256 = o.optString("sha256").ifBlank { null },
                        size = if (o.has("size") && !o.isNull("size")) o.getLong("size") else null,
                        releaseUrl = o.optString("releaseUrl").ifBlank { null },
                        notes = o.optString("notes").ifBlank { null },
                        timestamp = o.optString("timestamp").ifBlank { null },
                    )
                }
            } catch (e: JSONException) {
                null
            }
        }
    }
}
