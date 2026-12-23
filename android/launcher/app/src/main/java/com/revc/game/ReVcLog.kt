package com.revc.game

import android.util.Log

/**
 * Single-tag logcat front end for the launcher. The engine's native logger
 * (src/skel/android/logger/log.cpp) writes under the same "reVC" tag, so
 * `adb logcat -s reVC reVC-DEBUG reVC-CRASH` shows the entire boot story:
 * launcher events, every loading milestone with its percentage, and the
 * engine's own debug() output.
 *
 * Note proguard-rules.pro deliberately does NOT strip these calls from
 * release builds: verbose logs are a support tool, and bug reports from
 * release installs are where they matter most.
 */
object ReVcLog {

    private const val TAG = "reVC"

    fun v(msg: String) {
        Log.v(TAG, msg)
    }

    fun d(msg: String) {
        Log.d(TAG, msg)
    }

    fun i(msg: String) {
        Log.i(TAG, msg)
    }

    fun w(msg: String, tr: Throwable? = null) {
        if (tr != null) Log.w(TAG, msg, tr) else Log.w(TAG, msg)
    }

    fun e(msg: String, tr: Throwable? = null) {
        if (tr != null) Log.e(TAG, msg, tr) else Log.e(TAG, msg)
    }
}
