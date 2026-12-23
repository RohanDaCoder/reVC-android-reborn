//
// Created by mrxenginner on 11/05/2025.
//

#if defined ANDROID

#include "SignalHandler.h"
#include "../logger/log.h"
#include "StackTrace.h"

#include <csignal>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <ucontext.h>

extern int16 g_usLastProcessedModelIndexAutomobile;
extern int g_iLastProcessedModelIndexAutoEnt;

extern int g_iLastProcessedSkinCollision;
extern int g_iLastProcessedEntityCollision;
extern char lastFile[123];
extern int g_iLastRenderedObject;
extern int lastNvEvent;
extern CVector lastPos;
extern char* StorageRootBuffer; // set from "--dir" in src/skel/sdl2/sdl2.cpp main()
char g_iLastBlock[123];
char streamimgState[255];

namespace CrashHandler {
    static struct sigaction oldHandlers[4]; // 0: SEGV, 1: ABRT, 2: FPE, 3: BUS

    // Minimal, async-signal-safe crash report: raw open/write, no stdio, no
    // malloc, no locks. Runs FIRST in the signal handler so a report exists
    // on disk even when the richer CrashLog() writes below deadlock in the
    // very locks the crash interrupted (the reason the popup was moved first
    // in the first place). The launcher shows this report on the next start
    // when the instant popup cannot come up.
    //
    // Lines start with "==== reVC native crash" and "signal:" so the Kotlin
    // side (CrashGuard.pendingNativeReport) can find the last report.
    void WriteMinimalCrashReport(const char* signalName, int signum, siginfo_t* info, ucontext_t* context)
    {
        uintptr_t pc;
#if ANDROID_x32
        pc = context->uc_mcontext.arm_pc;
#else
        pc = context->uc_mcontext.pc;
#endif

        char path[512];
        if (Logger::GetCrashLogPath(path, sizeof(path)) == nullptr)
            return; // no storage root known (yet); logcat still has the signal

        int fd = open(path, O_WRONLY | O_APPEND | O_CREAT, 0644);
        if (fd < 0)
            return;

        char line[256];
        int len;

        len = snprintf(line, sizeof(line),
                      "==== reVC native crash ====\n");
        if (len > 0) write(fd, line, len);

        len = snprintf(line, sizeof(line),
                      "signal: %s (%d) at 0x%llX\n",
                      signalName, signum,
                      (unsigned long long)(uintptr_t)info->si_addr);
        if (len > 0) write(fd, line, len);

        len = snprintf(line, sizeof(line),
                      "pc: libreVC.so + 0x%llX\n",
                      (unsigned long long)(pc - g_libREVC));
        if (len > 0) write(fd, line, len);

        len = snprintf(line, sizeof(line),
                      "build: %s %s, ABI: %s\n\n",
                      __TIME__, __DATE__,
                      (ANDROID_x32 ? "armeabi-v7a" : "arm64-v8a"));
        if (len > 0) write(fd, line, len);

        close(fd);
    }

    void PrintBuildCrashInfo()
    {
        time_t currentTime = time(nullptr);
        tm* timeInfo = localtime(&currentTime);

        Logger::CrashLog("Crash time: %d:%d:%d %d:%d:%d", timeInfo->tm_mday, timeInfo->tm_mon, timeInfo->tm_year, timeInfo->tm_hour, timeInfo->tm_min, timeInfo->tm_sec);
        Logger::CrashLog("Build times: %s %s. ABI: %s", __TIME__, __DATE__, (ANDROID_x32 ? "armeabi-v7a" : "arm64-v8a"));
        Logger::CrashLog("Last processed auto and entity: %d %d", g_usLastProcessedModelIndexAutomobile, g_iLastProcessedModelIndexAutoEnt);
        Logger::CrashLog("Last rendered object: %d", g_iLastRenderedObject);
    }

    // Show the Java-side crash popup (com.revc.game.crash.CrashDialogActivity)
    // with a one-line reason for this crash. Done from a fork()ed child that
    // exec()s the "am" command: the child is a separate process, so even if
    // the crashing process deadlocks on the way out (inside malloc/ART locks,
    // the very thing that may have killed it), the popup still comes up.
    void LaunchCrashDialog(const char* signalName, siginfo_t* info, ucontext_t* context)
    {
        uintptr_t pc;
#if ANDROID_x32
        pc = context->uc_mcontext.arm_pc;
#else
        pc = context->uc_mcontext.pc;
#endif

        static char reason[256];
        snprintf(reason, sizeof(reason), "%s at 0x%llX (libreVC.so + 0x%llX)",
                 signalName,
                 (unsigned long long)(uintptr_t)info->si_addr,
                 (unsigned long long)(pc - g_libREVC));

        static char file[512];
        if (Logger::GetCrashLogPath(file, sizeof(file)) == nullptr) {
            file[0] = '\0';
        }

        pid_t pid = fork();
        if (pid == 0) {
            int devnull = open("/dev/null", O_WRONLY);
            if (devnull >= 0) {
                dup2(devnull, STDOUT_FILENO);
                dup2(devnull, STDERR_FILENO);
                close(devnull);
            }
            execl("/system/bin/am", "am", "start",
                  "-n", "com.revc.game/com.revc.game.crash.CrashDialogActivity",
                  "--es", "reason", reason,
                  "--es", "file", file,
                  (char*)NULL);
            _exit(127);
        }
    }

    void SignalHandler(int signum, siginfo_t* info, void* contextPtr) {
        auto* context = static_cast<ucontext_t*>(contextPtr);

        struct sigaction* oldHandler = nullptr;
        const char* signalName = nullptr;

        switch (signum) {
            case SIGSEGV:
                oldHandler = &oldHandlers[0];
                signalName = "SIGSEGV";
                Logger::CrashLog(" ");
                break;
            case SIGABRT:
                oldHandler = &oldHandlers[1];
                signalName = "SIGABRT";
                Logger::CrashLog(" ");
                break;
            case SIGFPE:
                oldHandler = &oldHandlers[2];
                signalName = "SIGFPE";
                break;
            case SIGBUS:
                oldHandler = &oldHandlers[3];
                signalName = "SIGBUS";
                break;
            default:
                Logger::CrashLog("Unhandled signal: %d", signum);
                return;
        }

        // Report order: (1) the raw minimal report above (open/write only,
        // needs data already in memory); (2) the fork/exec popup below (also
        // only in-memory data, and a separate process, so even if the
        // crashing process deadlocks on the way out the popup still comes
        // up); (3) the stdio-based CrashLog writes and the backtrace (can
        // deadlock inside malloc/ART locks); (4) chain to the previous
        // handler so debuggerd still gets its tombstone. -- before this
        // ordering the chain ran first, so the crash log entries below it
        // never actually made it to the file.
        WriteMinimalCrashReport(signalName, signum, info, context);
        LaunchCrashDialog(signalName, info, context);

        PrintBuildCrashInfo();
        Logger::CrashLog("%s | Fault address: 0x%llX", signalName, (unsigned long long)(uintptr_t)info->si_addr);
        PRINT_CRASH_STATES(context);
        CStackTrace::printBacktrace();

        if (oldHandler && oldHandler->sa_sigaction) {
            oldHandler->sa_sigaction(signum, info, contextPtr);
        }

        // If the previous handler returned (not the usual case), fall back to
        // the default disposition so the process dies instead of limping on.
        struct sigaction dfl;
        memset(&dfl, 0, sizeof(dfl));
        dfl.sa_handler = SIG_DFL;
        sigemptyset(&dfl.sa_mask);
        sigaction(signum, &dfl, NULL);
        raise(signum);
    }

    void SetupSignalHandlers() {
        static bool installed = false;
        if (installed) return;
        installed = true;
        struct {
            int signal;
            int index;
        } signals[] = {
                { SIGSEGV, 0 },
                { SIGABRT, 1 },
                { SIGFPE,  2 },
                { SIGBUS,  3 },
        };

        for (const auto& s : signals) {
            struct sigaction act {};
            act.sa_sigaction = SignalHandler;
            sigemptyset(&act.sa_mask);
            act.sa_flags = SA_SIGINFO;
            sigaction(s.signal, &act, &oldHandlers[s.index]);
        }
    }
}
#endif