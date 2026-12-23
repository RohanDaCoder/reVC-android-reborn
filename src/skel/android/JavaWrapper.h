//
// Created by mrxenginner on 14/07/2025.
//

#ifndef REVC_CJAVAWRAPPER_H
#define REVC_CJAVAWRAPPER_H

#if defined ANDROID

#include <jni.h>
#include <string>

#define EXCEPTION_CHECK(env) \
        if ((env)->ExceptionCheck()) \
        { \
                (env)->ExceptionDescribe(); \
                (env)->ExceptionClear(); \
                return; \
        }

class CJavaWrapper
{
    jmethodID s_ExitGame;
    jmethodID s_FirstGameFrame;
    jmethodID s_LoadingProgress;
    jmethodID s_LoadingComplete;
    jmethodID s_EngineError;
public:
    jobject activity;
    // FirstGameFrame() fires once per CJavaWrapper instance (i.e. per
    // activity launch -- nativeSetupJNI creates a fresh wrapper), not once
    // per process: an activity relaunch in a still-alive process needs its
    // own loading-overlay dismissal.
    bool b_FirstFrameNotified;

    CJavaWrapper(JNIEnv* env, jobject activity);
    ~CJavaWrapper();

    void ExitGame();
    void FirstGameFrame();
    // Loading progress for the launcher overlay. percent < 0 means
    // "indeterminate" (a named milestone without a measurable total);
    // stage may be NULL only for a reset. All are safe to call from the
    // SDL thread: the Kotlin side hops to the UI thread.
    void LoadingProgress(int percent, const char* stage);
    // The current data load (CGame::Initialise) finished; hide the bar.
    void LoadingComplete();
    // Fatal engine-side boot error: show the reason on the overlay.
    void EngineError(const char* message);

    // static methods
    static JNIEnv* GetEnv();
};

// Set when the engine has finished booting far enough that it renders its
// own UI (frontend menu). The one-shot first-frame notification in
// psCameraShowRaster only fires after this, so early boot splash frames do
// not take the loading overlay down prematurely.
extern bool g_BootDone;

extern CJavaWrapper* g_pJavaWrapper;
#endif

#endif //REVC_CJAVAWRAPPER_H
