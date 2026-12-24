package com.revc.game

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.provider.Settings
import android.util.Log
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.Toast
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import com.revc.game.crash.CrashGuard
import org.libsdl.app.SDLActivity
import java.io.File
import java.io.FileOutputStream
import java.io.IOException

/**
 * Main game activity.
 *
 * Tells the native engine (via the "--dir" argument, which it already supports on
 * every platform) to look for the game files (data/, models/, audio/, anim/, etc.)
 * in a simple folder that is visible in any file manager: the device's internal
 * storage, folder "reVC" (e.g. "Internal Storage/reVC").
 *
 * This avoids depending on Android/data/com.revc.game/files or an OBB, folders
 * most users cannot find or manage.
 */
class GameActivity : SDLActivity() {

    private var loadingOverlay: LoadingOverlayView? = null

    companion object {
        private const val TAG = "reVC"
        /**
         * Name of the folder holding the game files, in the root of internal
         * storage. Comes from BuildConfig (see app/build.gradle.kts) so each
         * edition (standard, longnight, ...) could use its own folder without
         * touching the others' -- they are separately installed apps.
         */
        val GAME_FOLDER_NAME: String = BuildConfig.GAME_FOLDER_NAME

        private const val REQUEST_LEGACY_STORAGE_PERMISSION = 1001

        fun getGameDir(): File = File(Environment.getExternalStorageDirectory(), GAME_FOLDER_NAME)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        // Before super.onCreate(): SDLActivity.onCreate() loads the native
        // libraries, and an UnsatisfiedLinkError there is the very first
        // crash this handler exists for.
        CrashGuard.install(this)

        // Android requires super.onCreate() to be called no matter which branch we
        // take afterwards (otherwise ActivityThread throws SuperNotCalledException
        // and the app crashes before showing anything). SDLActivity.onCreate() loads
        // the native libraries and prepares the surface, but the native thread
        // (SDLThread, where the engine actually starts) is not launched there -- it
        // only starts in handleNativeState() once the surface is ready AND onResume()
        // has been called. So if the permission is missing, calling finish() before
        // the activity reaches onResume() is enough: the surface never becomes valid
        // and the engine never tries to read files it cannot access.
        super.onCreate(savedInstanceState)

        val gameDir = getGameDir()
        if (!gameDir.exists()) {
            gameDir.mkdirs()
        }

        if (!hasFullStorageAccess()) {
            requestFullStorageAccess()
            // The user reopens the app after granting the permission.
            finish()
            return
        }

        // Bind the engine's JNI callback wrapper to this activity. The
        // engine (AndroidMain.cpp) cannot get it from SDL's nativeSetupJNI:
        // that symbol resolves to the prebuilt libSDL2.so (loaded first), so
        // without this call g_pJavaWrapper stays null and neither
        // onFirstGameFrame() (loading overlay dismissal) nor exitGame()
        // would ever fire -- the loading screen would hang forever. libreVC
        // is already loaded at this point (loadLibraries() ran inside
        // super.onCreate()).
        nativeInitJavaWrapper()

        ensureGameControllerDb(gameDir)

        // Draw the game (and our touch controls) behind the camera cutout
        // consistently in landscape, instead of the system letterboxing around it --
        // our TouchControlsView forwards the actual safe-area insets to the Rust
        // touch layer, which keeps controls clear of it either way, but the game view
        // itself should still fill the whole screen.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes.layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }

        // libreVC.so is already loaded at this point (loadLibraries(), called from
        // within super.onCreate(), just did it), so TouchControlsView's native
        // methods resolve fine without a separate System.loadLibrary. The game dir
        // is where the Rust touch layer finds/saves touchhud.ini (HUD editor
        // layout persistence).
        mLayout.addView(
            TouchControlsView(this, gameDir.absolutePath),
            ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        )

        // On top of everything: the boot-time loading screen. It covers the
        // black gap between the surface appearing and the engine presenting
        // its first frame (see onFirstGameFrame()).
        showLoadingOverlay()
    }

    override fun getArguments(): Array<String> {
        return arrayOf("--dir", getGameDir().absolutePath)
    }

    override fun getLibraries(): Array<String> {
        // The CMake target is called "reVC" (uppercase included, see
        // /CMakeLists.txt), so the resulting binary is "libreVC.so". The name here
        // must match EXACTLY: Android is case-sensitive and
        // System.loadLibrary("revc") would never find "libreVC.so".
        return arrayOf("SDL2", "openal", "mpg123", "reVC")
    }

    /**
     * Creates the engine-side CJavaWrapper bound to this activity. Looked up
     * by symbol name in libreVC.so (AndroidMain.cpp), so it must keep this
     * exact name. See the call site for why it exists at all.
     */
    private external fun nativeInitJavaWrapper()

    /**
     * Called from native code (CJavaWrapper::ExitGame in src/skel/android/JavaWrapper.cpp)
     * when the engine wants to quit. It is looked up via JNI by name, so keep this
     * exact signature. Before the Kotlin migration no Java-side exitGame() existed
     * at all, so an engine-initiated quit would have hit a null method id and
     * crashed instead of exiting cleanly.
     */
    fun exitGame() {
        finish()
    }

    /**
     * Called from native code (CJavaWrapper::FirstGameFrame, hooked into
     * psCameraShowRaster in src/skel/sdl2/sdl2.cpp and into the frontend-menu
     * state transition) when the engine is up and presenting its own UI: the
     * boot-time loading overlay is no longer needed. Looked up via JNI by
     * name, so keep this exact signature.
     */
    fun onFirstGameFrame() {
        runOnUiThread {
            Log.i(TAG, "engine presented its first frame; boot overlay down")
            hideLoadingOverlay()
        }
    }

    /**
     * Called from native code on every loading milestone (LoadingScreen() in
     * src/core/main.cpp, including the per-file chunks of CGame::Initialise).
     * percent < 0 means indeterminate; stage names what is being computed.
     * Looked up via JNI by name, so keep this exact signature.
     */
    fun onLoadingProgress(percent: Int, stage: String?) {
        runOnUiThread {
            Log.d(TAG, "loading: $percent% ${stage ?: ""}")
            ensureLoadingOverlay().setProgress(percent, stage)
        }
    }

    /**
     * Called from native code when a data load (CGame::Initialise) finished:
     * the loading overlay can go. Looked up via JNI by name.
     */
    fun onLoadingComplete() {
        runOnUiThread {
            Log.i(TAG, "loading: complete")
            hideLoadingOverlay()
        }
    }

    /**
     * Called from native code on a fatal boot error (e.g. ValidateVersion()
     * finding missing/invalid game data): the overlay switches to an error
     * screen with the reason; the native thread parks itself, so the UI (and
     * this screen) keep working. Looked up via JNI by name.
     */
    fun onEngineError(message: String?) {
        runOnUiThread {
            Log.e(TAG, "engine error: $message")
            ensureLoadingOverlay().setError(
                message ?: getString(R.string.crash_unknown_reason)
            )
        }
    }

    private fun showLoadingOverlay(): LoadingOverlayView {
        val overlay = LoadingOverlayView(this).apply {
            gameDirHint = getGameDir().absolutePath
            onTapInError = { finish() }
        }
        // Same pattern as the TouchControlsView add above: RelativeLayout
        // (SDLActivity's root) accepts plain MATCH_PARENT ViewGroup params.
        mLayout.addView(
            overlay,
            ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        )
        loadingOverlay = overlay
        return overlay
    }

    private fun ensureLoadingOverlay(): LoadingOverlayView =
        loadingOverlay ?: showLoadingOverlay()

    private fun hideLoadingOverlay() {
        val overlay = loadingOverlay ?: return
        loadingOverlay = null
        overlay
            .animate()
            .alpha(0f)
            .setDuration(250L)
            .withEndAction { (overlay.parent as? ViewGroup)?.removeView(overlay) }
            .start()
    }

    /**
     * gamecontrollerdb.txt is SDL2's mapping database for recognizing physical
     * gamepads (especially generic Bluetooth ones that Android does not identify as
     * a "GameController" by itself -- without this database SDL2 does not know which
     * physical button corresponds to which logical button, D-Pad included). It is
     * not game content -- it is SDL's open-source database
     * (https://github.com/mdqinc/SDL_GameControllerDB, MIT license), so we bundle it
     * with the app and copy it to the game folder if it is not there yet, instead of
     * relying on the user to bring it along with their own files.
     */
    private fun ensureGameControllerDb(gameDir: File) {
        val dst = File(gameDir, "gamecontrollerdb.txt")
        if (dst.exists()) return
        try {
            assets.open("gamecontrollerdb.txt").use { input ->
                FileOutputStream(dst).use { output ->
                    input.copyTo(output)
                }
            }
        } catch (e: IOException) {
            // Not critical: without it some generic controllers are not recognized,
            // but the game keeps working with the ones that are (and with the touch
            // controls) regardless.
        }
    }

    private fun hasFullStorageAccess(): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            return Environment.isExternalStorageManager()
        }
        return ContextCompat.checkSelfPermission(this, Manifest.permission.WRITE_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED
    }

    private fun requestFullStorageAccess() {
        Toast.makeText(
            this,
            "Grant the \"All files\" permission and reopen reVC.\n" +
                    "Copy your game files to: Internal Storage/$GAME_FOLDER_NAME",
            Toast.LENGTH_LONG
        ).show()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            try {
                val intent = Intent(
                    Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                    Uri.parse("package:$packageName")
                )
                startActivity(intent)
            } catch (e: Exception) {
                startActivity(Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))
            }
        } else {
            ActivityCompat.requestPermissions(
                this,
                arrayOf(
                    Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE
                ),
                REQUEST_LEGACY_STORAGE_PERMISSION
            )
        }

        finish()
    }
}
