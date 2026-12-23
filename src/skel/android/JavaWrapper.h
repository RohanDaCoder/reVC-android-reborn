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

    // static methods
    static JNIEnv* GetEnv();
};

extern CJavaWrapper* g_pJavaWrapper;
#endif

#endif //REVC_CJAVAWRAPPER_H
