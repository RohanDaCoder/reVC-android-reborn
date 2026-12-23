//
// Created by mrxenginner on 11/05/2025.
//

#if defined ANDROID

#include "common.h"
#include "log.h"
#include "AndroidMain.h"

#include <android/log.h>
#include <stdarg.h>
#include <string.h>
#include <stdio.h>

extern char* StorageRootBuffer;

#define LOG_TAG_REVC   "reVC"
#define LOG_TAG_CRASH  "reVC-CRASH"
#define LOG_BUF_SIZE   1024

// Writes the formatted message to logcat (level/tag) and, when USE_FILE_LOG
// is compiled in, appends it to the named file next to the game files
// ("log.txt" for the leveled logs, "crash_log.txt" for CrashLog).
static void revc_log(int level, const char* tag, const char* file_name, const char* fmt, va_list arg)
{
    static char buffer[LOG_BUF_SIZE]{};

    vsnprintf(buffer, sizeof(buffer), fmt, arg);
    __android_log_print(level, tag, "%s", buffer);

#ifdef USE_FILE_LOG
    static FILE* flLog = nullptr;

    if (flLog == nullptr && StorageRootBuffer != nullptr) {
            char path[LOG_BUF_SIZE];
            snprintf(path, sizeof(path), "%s%s", StorageRootBuffer, file_name);
            flLog = fopen(path, "ab");
    }

    if (flLog == nullptr) return;
    fprintf(flLog, "%s\n", buffer);
    fflush(flLog);
#endif
}

void Logger::LogV(const char *fmt, ...)
{
    va_list arg;
    va_start(arg, fmt);
    revc_log(ANDROID_LOG_VERBOSE, LOG_TAG_REVC, "log.txt", fmt, arg);
    va_end(arg);
}

void Logger::LogD(const char *fmt, ...)
{
    va_list arg;
    va_start(arg, fmt);
    revc_log(ANDROID_LOG_DEBUG, LOG_TAG_REVC, "log.txt", fmt, arg);
    va_end(arg);
}

void Logger::Log(const char *fmt, ...)
{
    va_list arg;
    va_start(arg, fmt);
    revc_log(ANDROID_LOG_INFO, LOG_TAG_REVC, "log.txt", fmt, arg);
    va_end(arg);
}

void Logger::LogW(const char *fmt, ...)
{
    va_list arg;
    va_start(arg, fmt);
    revc_log(ANDROID_LOG_WARN, LOG_TAG_REVC, "log.txt", fmt, arg);
    va_end(arg);
}

void Logger::LogE(const char *fmt, ...)
{
    va_list arg;
    va_start(arg, fmt);
    revc_log(ANDROID_LOG_ERROR, LOG_TAG_REVC, "log.txt", fmt, arg);
    va_end(arg);
}

void Logger::CrashLog(const char *fmt, ...)
{
    va_list arg;
    va_start(arg, fmt);
    revc_log(ANDROID_LOG_FATAL, LOG_TAG_CRASH, "crash_log.txt", fmt, arg);
    va_end(arg);
}
#endif
