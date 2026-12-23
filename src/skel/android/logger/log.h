//
// Created by mrxenginner on 11/05/2025.
//

#ifndef REVC_LOGGER_H
#define REVC_LOGGER_H

#if defined ANDROID

namespace Logger {
    // Leveled logcat output, all under the single "reVC" tag so
    // `adb logcat -s reVC` (or -s reVC-DEBUG / reVC-CRASH for the engine's
    // own debug()/trace and crash channels) shows the whole boot story.
    void LogV(const char* fmt, ...);    // ANDROID_LOG_VERBOSE
    void LogD(const char* fmt, ...);    // ANDROID_LOG_DEBUG
    void Log(const char* fmt, ...);     // ANDROID_LOG_INFO (legacy name)
    void LogW(const char* fmt, ...);    // ANDROID_LOG_WARN
    void LogE(const char* fmt, ...);    // ANDROID_LOG_ERROR
    void CrashLog(const char* fmt, ...); // ANDROID_LOG_FATAL, "reVC-CRASH"
}
#endif

#endif
