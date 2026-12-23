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

// "<storage root>/<file_name>" into out. The root comes from "--dir" without
// a trailing separator, and every other consumer (FileMgr, CrashGuard on the
// Java side) expects the slash -- so add it here when it is missing.
static void BuildStoragePath(char* out, size_t outSize, const char* fileName)
{
    const char* root = StorageRootBuffer;
    if (root == nullptr || root[0] == '\0') {
        out[0] = '\0';
        return;
    }
    size_t rootLen = strlen(root);
    bool needsSlash = root[rootLen - 1] != '/';
    snprintf(out, outSize, "%s%s%s",
             root, needsSlash ? "/" : "", fileName);
}

const char* Logger::GetCrashLogPath(char* buf, size_t bufSize)
{
    BuildStoragePath(buf, bufSize, "crash_log.txt");
    return buf[0] != '\0' ? buf : nullptr;
}

static void revc_log(int level, const char* tag, const char* file_name, const char* fmt, va_list arg)
{
    static char buffer[LOG_BUF_SIZE]{};

    vsnprintf(buffer, sizeof(buffer), fmt, arg);
    __android_log_print(level, tag, "%s", buffer);

#ifdef USE_FILE_LOG
    // One handle per target file: a single shared FILE* opened the first time
    // Logger::Log ran ("log.txt") used to swallow every CrashLog line too --
    // crash_log.txt never received anything from this path.
    static FILE* flLog = nullptr;
    static FILE* flCrash = nullptr;
    FILE** handle = strcmp(file_name, "crash_log.txt") == 0 ? &flCrash : &flLog;

    if (*handle == nullptr && StorageRootBuffer != nullptr) {
            char path[LOG_BUF_SIZE];
            BuildStoragePath(path, sizeof(path), file_name);
            *handle = fopen(path, "ab");
    }

    if (*handle == nullptr) return;
    fprintf(*handle, "%s\n", buffer);
    fflush(*handle);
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
