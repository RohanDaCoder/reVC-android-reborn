//
// Created by mrxenginner on 14/07/2025.
//

#include "common.h"
#include "JavaWrapper.h"

#if defined ANDROID

extern "C" JavaVM *javaVM;

JNIEnv* CJavaWrapper::GetEnv() {

    JNIEnv* env = NULL;

    int getEnvStat = javaVM->GetEnv((void**)&env, JNI_VERSION_1_6);

    if (getEnvStat == JNI_EDETACHED) {
        debug("GetEnv: not attached");
        if (javaVM->AttachCurrentThread(&env, NULL) != 0) {
            debug("Failed to attach");
            return NULL;
        }
    }

    if (getEnvStat == JNI_EVERSION) {
        debug("GetEnv: version not supported");
        return NULL;
    }

    if (getEnvStat == JNI_ERR) {
        debug("GetEnv: JNI_ERR");
        return NULL;
    }
    return env;
}

void CJavaWrapper::FirstGameFrame() {

    if (b_FirstFrameNotified)
        return;
    b_FirstFrameNotified = true;

    JNIEnv* env = GetEnv();

    if (!env) {
        debug("No env");
        return;
    }

    if (s_FirstGameFrame == NULL)
        return;

    env->CallVoidMethod(this->activity, this->s_FirstGameFrame);
}

void CJavaWrapper::LoadingProgress(int percent, const char* stage) {

    JNIEnv* env = GetEnv();

    if (!env) {
        debug("No env");
        return;
    }

    if (s_LoadingProgress == NULL)
        return;

    jstring jStage = NULL;
    if (stage != NULL)
        jStage = env->NewStringUTF(stage);

    env->CallVoidMethod(this->activity, this->s_LoadingProgress,
        (jint)percent, jStage);

    if (jStage != NULL)
        env->DeleteLocalRef(jStage);
}

void CJavaWrapper::LoadingComplete() {

    JNIEnv* env = GetEnv();

    if (!env) {
        debug("No env");
        return;
    }

    if (s_LoadingComplete == NULL)
        return;

    env->CallVoidMethod(this->activity, this->s_LoadingComplete);
}

void CJavaWrapper::EngineError(const char* message) {

    JNIEnv* env = GetEnv();

    if (!env) {
        debug("No env");
        return;
    }

    if (s_EngineError == NULL)
        return;

    jstring jMessage = env->NewStringUTF(message);
    env->CallVoidMethod(this->activity, this->s_EngineError, jMessage);
    env->DeleteLocalRef(jMessage);
}

void CJavaWrapper::ExitGame() {

    JNIEnv* env = GetEnv();

    if (!env) {
        debug("No env");
        return;
    }

    env->CallVoidMethod(this->activity, this->s_ExitGame);
}

CJavaWrapper::CJavaWrapper(JNIEnv *env, jobject activity) {
    this->activity = env->NewGlobalRef(activity);
    b_FirstFrameNotified = false;

    jclass nvEventClass = env->GetObjectClass(activity);

    if (!nvEventClass) {
        debug("nvEventClass null");
        return;
    }

    s_ExitGame = env->GetMethodID(nvEventClass, "exitGame", "()V");
    s_FirstGameFrame = env->GetMethodID(nvEventClass, "onFirstGameFrame", "()V");
    s_LoadingProgress = env->GetMethodID(nvEventClass, "onLoadingProgress", "(ILjava/lang/String;)V");
    s_LoadingComplete = env->GetMethodID(nvEventClass, "onLoadingComplete", "()V");
    s_EngineError = env->GetMethodID(nvEventClass, "onEngineError", "(Ljava/lang/String;)V");
    env->DeleteLocalRef(nvEventClass);
    env->DeleteLocalRef(activity);
}

CJavaWrapper::~CJavaWrapper() {
    JNIEnv* pEnv = GetEnv();
    if (pEnv) {
        pEnv->DeleteGlobalRef(this->activity);
    }
}

CJavaWrapper* g_pJavaWrapper = nullptr;
bool g_BootDone = false;
#endif