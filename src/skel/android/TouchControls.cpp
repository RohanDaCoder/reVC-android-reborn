//
// JNI bridge for the on-screen virtual gamepad: thin shims over the Rust
// revc-touch crate (rust/crates/revc-touch), per the Rust-first rule in
// AGENTS.md. All layout, gesture, camera-look and HUD-editor logic lives
// in Rust; this file only carries pointer events and the per-frame
// drawable list across the JNI boundary. The engine half of the same ABI
// is CaptureTouchPad() in skel/sdl2/sdl2.cpp, which pushes the game
// context and reads the pad state once per frame.
//
// Compiled only when the Rust crate is linked (REVC_RUST_TOUCH, set by
// cmake/RustLoader.cmake when cargo is available). Without it the JNI
// symbols don't exist and TouchControlsView hides itself on the first
// UnsatisfiedLinkError - the game runs, just without touch controls.
//

#if defined ANDROID && defined REVC_RUST_TOUCH

#include <jni.h>
#include "AndroidMain.h"
#include "rust/include/revc_touch.h"

extern "C" JNIEXPORT jboolean JNICALL
Java_com_revc_game_TouchControlsView_nativeTouchInit(JNIEnv *env, jobject obj, jstring configPath, jboolean longNight)
{
	const char *path = env->GetStringUTFChars(configPath, NULL);
	revc_touch_init(path, longNight != JNI_FALSE);
	env->ReleaseStringUTFChars(configPath, path);
	return JNI_TRUE;
}

JAVA_WRAPPER Java_com_revc_game_TouchControlsView_nativeSetScreen(JNIEnv *env, jobject obj, jfloat width, jfloat height, jfloat safeLeft, jfloat safeTop, jfloat safeRight, jfloat safeBottom)
{
	revc_touch_set_screen(width, height, safeLeft, safeTop, safeRight, safeBottom);
}

JAVA_WRAPPER Java_com_revc_game_TouchControlsView_nativeSetSuppressed(JNIEnv *env, jobject obj, jboolean suppressed)
{
	revc_touch_set_suppressed(suppressed != JNI_FALSE);
}

JAVA_WRAPPER Java_com_revc_game_TouchControlsView_nativePointerDown(JNIEnv *env, jobject obj, jint pointerId, jfloat x, jfloat y)
{
	revc_touch_pointer_down(pointerId, x, y);
}

JAVA_WRAPPER Java_com_revc_game_TouchControlsView_nativePointerMove(JNIEnv *env, jobject obj, jint pointerId, jfloat x, jfloat y)
{
	revc_touch_pointer_move(pointerId, x, y);
}

JAVA_WRAPPER Java_com_revc_game_TouchControlsView_nativePointerUp(JNIEnv *env, jobject obj, jint pointerId)
{
	revc_touch_pointer_up(pointerId);
}

JAVA_WRAPPER Java_com_revc_game_TouchControlsView_nativePointerCancel(JNIEnv *env, jobject obj, jint pointerId)
{
	revc_touch_pointer_cancel(pointerId);
}

JAVA_WRAPPER Java_com_revc_game_TouchControlsView_nativeReleaseAll(JNIEnv *env, jobject obj)
{
	revc_touch_release_all();
}

extern "C" JNIEXPORT jint JNICALL
Java_com_revc_game_TouchControlsView_nativeGeneration(JNIEnv *env, jobject obj)
{
	return (jint)revc_touch_generation();
}

// One drawable = 10 floats: kind, id, label, icon, flags
// (pressed=1 | dim=2), x, y, w, h, alpha. Kotlin reuses one buffer of
// REVC_TOUCH_MAX_DRAWABLES * 10 floats and re-reads it every frame.
extern "C" JNIEXPORT jint JNICALL
Java_com_revc_game_TouchControlsView_nativeFrameRead(JNIEnv *env, jobject obj, jfloatArray out)
{
	jsize capacity = env->GetArrayLength(out);
	if (capacity < REVC_TOUCH_MAX_DRAWABLES * 10)
		return 0;

	RevcTouchDrawable drawables[REVC_TOUCH_MAX_DRAWABLES];
	uint32_t n = revc_touch_frame_write(drawables, REVC_TOUCH_MAX_DRAWABLES);

	jfloat tmp[REVC_TOUCH_MAX_DRAWABLES * 10];
	for (uint32_t i = 0; i < n; i++) {
		jfloat *f = tmp + i * 10;
		f[0] = (jfloat)drawables[i].kind;
		f[1] = (jfloat)drawables[i].id;
		f[2] = (jfloat)drawables[i].label;
		f[3] = (jfloat)drawables[i].icon;
		f[4] = (jfloat)(drawables[i].pressed | (drawables[i].dim << 1));
		f[5] = drawables[i].x;
		f[6] = drawables[i].y;
		f[7] = drawables[i].w;
		f[8] = drawables[i].h;
		f[9] = drawables[i].alpha;
	}
	if (n > 0)
		env->SetFloatArrayRegion(out, 0, n * 10, tmp);
	return n;
}

#endif
