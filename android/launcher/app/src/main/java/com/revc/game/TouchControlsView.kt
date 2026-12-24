package com.revc.game

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.DisplayCutout
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import java.io.File
import kotlin.math.max
import kotlin.math.min

/**
 * On-screen virtual gamepad, drawn over the SDL surface.
 *
 * This view is deliberately dumb (the Rust-first rule in AGENTS.md): every
 * piece of layout, gesture, camera-look and HUD-editor logic lives in the
 * Rust revc-touch crate (rust/crates/revc-touch), reached through the JNI
 * shims in src/skel/android/TouchControls.cpp. Kotlin here only:
 *
 *  - forwards raw multitouch pointers to Rust,
 *  - asks Rust for the drawable list (nativeFrameRead) and draws it,
 *  - polls a change counter (nativeGeneration) to know when to redraw,
 *  - hides itself while a physical gamepad drives pad 0, or when the
 *    native side has no touch shims (a build without the Rust crate:
 *    the game runs, there are just no touch controls).
 *
 * The camera has no joystick any more: a drag anywhere on empty screen
 * steers the camera directly - decided in Rust, invisible here.
 */
class TouchControlsView(context: Context, gameDir: String) : View(context) {

    private external fun nativeTouchInit(configPath: String, longNightEdition: Boolean): Boolean
    private external fun nativeSetScreen(
        width: Float, height: Float,
        safeLeft: Float, safeTop: Float, safeRight: Float, safeBottom: Float
    )
    private external fun nativeSetSuppressed(suppressed: Boolean)
    private external fun nativePointerDown(pointerId: Int, x: Float, y: Float)
    private external fun nativePointerMove(pointerId: Int, x: Float, y: Float)
    private external fun nativePointerUp(pointerId: Int)
    private external fun nativePointerCancel(pointerId: Int)
    private external fun nativeReleaseAll()
    private external fun nativeGeneration(): Int
    private external fun nativeFrameRead(out: FloatArray): Int
    private external fun nativeIsControllerConnected(): Boolean

    companion object {
        // One drawable = 10 floats (see TouchControls.cpp): kind, id,
        // label, icon, flags (pressed=1 | dim=2), x, y, w, h, alpha.
        private const val FRAME_STRIDE = 10
        private const val MAX_DRAWABLES = 40
        private const val FRAME_BUFFER_SIZE = FRAME_STRIDE * MAX_DRAWABLES

        // Drawable kinds (revc_touch.h).
        private const val KIND_CIRCLE_BUTTON = 0
        private const val KIND_RECT_BUTTON = 1
        private const val KIND_STICK_BASE = 2
        private const val KIND_STICK_KNOB = 3
        private const val KIND_TOOLBAR_BUTTON = 4
        private const val KIND_SELECTION_RING = 5

        // Flag bits packed into the drawable's flags word.
        private const val FLAG_PRESSED = 1
        private const val FLAG_DIM = 2

        // Label ids (revc_touch.h) -> strings, 0..40. Multi-line labels
        // use \n; drawFittedLabel shrinks the font until every line fits.
        private val LABELS = arrayOf(
            "", "OK", "BACK", "RUN", "JUMP", "SHOOT", "ENTER", "EXIT", "GAS",
            "BRAKE", "PHONE", "AIM", "CAM", "CROUCH", "LOOK\nBEHIND",
            "SIDE\nMISSION", "HORN", "RADIO", "HANDBRAKE", "SHOOT\nLEFT",
            "SHOOT\nRIGHT", "\u2191", "\u2193", "\u2190", "\u2192", "\u2261",
            "SKIP", "\u2699", "DONE", "-", "+", "A-", "A+", "GRID", "GRID",
            "RESET", "ALL", "SURE?", "FOOT", "VEH", "MENU"
        )

        // Icon ids (revc_touch.h) -> launcher drawables; each icon is a
        // complete button graphic, drawn INSTEAD of the plain circle and
        // label (see drawIconButton).
        private val ICONS = intArrayOf(
            0, R.drawable.ic_run, R.drawable.ic_jump, R.drawable.ic_shoot,
            R.drawable.ic_enter_vehicle, R.drawable.ic_exit_vehicle,
            R.drawable.ic_phone, R.drawable.ic_aim, R.drawable.ic_camera,
            R.drawable.ic_accelerate, R.drawable.ic_brake,
            R.drawable.ic_handbrake, R.drawable.ic_radio, R.drawable.ic_horn
        )

        private const val POLL_INTERVAL_MS = 120L
    }

    /** True when the native lib has no touch shims (built without Rust). */
    private var unavailable = false

    /** True while a physical gamepad drives pad 0 and the overlay is hidden. */
    private var suppressed = false

    private var lastGeneration = -1
    private val frameBuffer = FloatArray(FRAME_BUFFER_SIZE)

    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val iconPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val iconSrcRect = Rect()
    private val iconDstRect = RectF()
    private val iconBitmaps: Array<Bitmap?>

    // Notch/cutout safe area, in pixels; pushed to Rust with the size.
    private var safeLeft = 0
    private var safeTop = 0
    private var safeRight = 0
    private var safeBottom = 0

    private var baseLabelSize = 12f

    init {
        setWillNotDraw(false)

        fillPaint.color = Color.WHITE
        strokePaint.color = Color.WHITE
        strokePaint.alpha = 160
        strokePaint.style = Paint.Style.STROKE
        strokePaint.strokeWidth = 3f
        labelPaint.color = Color.WHITE
        labelPaint.textAlign = Paint.Align.CENTER

        iconBitmaps = Array(ICONS.size) { i ->
            if (i == 0) null
            else BitmapFactory.decodeResource(context.resources, ICONS[i])
        }

        try {
            // The layout the HUD editor writes - next to the game data,
            // so it survives reinstalls and can be shared by hand.
            nativeTouchInit(
                File(gameDir, "touchhud.ini").absolutePath,
                BuildConfig.IS_LONG_NIGHT_EDITION
            )
        } catch (e: UnsatisfiedLinkError) {
            // Built without the Rust crate: no touch controls at all.
            unavailable = true
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            setOnApplyWindowInsetsListener { _, insets ->
                applyCutoutInsets(insets)
                insets
            }
        }
    }

    private val contextPoller = Handler(Looper.getMainLooper())
    private val pollState = object : Runnable {
        override fun run() {
            if (unavailable) {
                visibility = View.GONE
                return
            }
            try {
                // A real gamepad drives pad 0 directly (see CapturePad()
                // in sdl2.cpp) - hide the virtual controls rather than
                // let them fight the physical stick.
                val connected = nativeIsControllerConnected()
                if (connected != suppressed) {
                    suppressed = connected
                    nativeSetSuppressed(suppressed)
                    visibility = if (suppressed) View.GONE else View.VISIBLE
                }

                val generation = nativeGeneration()
                if (generation != lastGeneration) {
                    lastGeneration = generation
                    invalidate()
                }
            } catch (e: UnsatisfiedLinkError) {
                unavailable = true
                visibility = View.GONE
                return
            }
            contextPoller.postDelayed(this, POLL_INTERVAL_MS)
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (!unavailable) contextPoller.postDelayed(pollState, POLL_INTERVAL_MS)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val insets = rootWindowInsets
            if (insets != null) applyCutoutInsets(insets)
        }
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        contextPoller.removeCallbacks(pollState)
        if (!unavailable) {
            try {
                nativeReleaseAll()
            } catch (ignored: UnsatisfiedLinkError) {
            }
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        // Every control scales off the smaller edge, like the Rust
        // base_radius (15% of min(w, h)); labels scale with it.
        baseLabelSize = min(w, h) * 0.15f * 0.3f
        pushScreen()
    }

    private fun applyCutoutInsets(insets: WindowInsets) {
        val cutout: DisplayCutout? = insets.displayCutout
        val left = cutout?.safeInsetLeft ?: 0
        val top = cutout?.safeInsetTop ?: 0
        val right = cutout?.safeInsetRight ?: 0
        val bottom = cutout?.safeInsetBottom ?: 0
        if (left != safeLeft || top != safeTop || right != safeRight || bottom != safeBottom) {
            safeLeft = left
            safeTop = top
            safeRight = right
            safeBottom = bottom
            pushScreen()
            invalidate()
        }
    }

    private fun pushScreen() {
        if (unavailable || width == 0 || height == 0) return
        try {
            nativeSetScreen(
                width.toFloat(), height.toFloat(),
                safeLeft.toFloat(), safeTop.toFloat(),
                safeRight.toFloat(), safeBottom.toFloat()
            )
        } catch (ignored: UnsatisfiedLinkError) {
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (unavailable || suppressed) return super.onTouchEvent(event)

        val action = event.actionMasked
        val index = event.actionIndex
        val pointerId = event.getPointerId(index)

        when (action) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN ->
                nativePointerDown(pointerId, event.getX(index), event.getY(index))

            MotionEvent.ACTION_MOVE ->
                for (i in 0 until event.pointerCount) {
                    nativePointerMove(event.getPointerId(i), event.getX(i), event.getY(i))
                }

            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP ->
                nativePointerUp(pointerId)

            MotionEvent.ACTION_CANCEL ->
                // The system cancelled the whole gesture: drop every
                // finger Rust is tracking, not just the action's one.
                nativeReleaseAll()
        }

        invalidate()
        return true
    }

    override fun onDraw(canvas: Canvas) {
        if (unavailable || suppressed) return

        val count: Int
        try {
            count = nativeFrameRead(frameBuffer)
        } catch (e: UnsatisfiedLinkError) {
            unavailable = true
            return
        }

        for (i in 0 until count) {
            val o = i * FRAME_STRIDE
            val kind = frameBuffer[o].toInt()
            val label = frameBuffer[o + 2].toInt()
            val icon = frameBuffer[o + 3].toInt()
            val flags = frameBuffer[o + 4].toInt()
            val x = frameBuffer[o + 5]
            val y = frameBuffer[o + 6]
            val w = frameBuffer[o + 7]
            val h = frameBuffer[o + 8]
            val alpha = frameBuffer[o + 9]
            val pressed = flags and FLAG_PRESSED != 0
            val dim = flags and FLAG_DIM != 0

            when (kind) {
                KIND_CIRCLE_BUTTON -> {
                    val iconBitmap = if (icon in iconBitmaps.indices) iconBitmaps[icon] else null
                    if (iconBitmap != null) {
                        drawIconButton(canvas, x, y, w, h, iconBitmap, pressed)
                    } else {
                        fillPaint.alpha = fillAlpha(if (pressed) 190 else 130, alpha)
                        canvas.drawCircle(x, y, w / 2f, fillPaint)
                        canvas.drawCircle(x, y, w / 2f, strokePaint)
                        drawFittedLabel(canvas, labelText(label), x, y, w * 0.82f - 8f, baseLabelSize)
                    }
                }

                KIND_RECT_BUTTON -> {
                    fillPaint.alpha = fillAlpha(if (pressed) 190 else 130, alpha)
                    val rect = RectF(x - w / 2f, y - h / 2f, x + w / 2f, y + h / 2f)
                    canvas.drawRoundRect(rect, 14f, 14f, fillPaint)
                    canvas.drawRoundRect(rect, 14f, 14f, strokePaint)
                    drawFittedLabel(canvas, labelText(label), x, y, w - 8f, baseLabelSize)
                }

                KIND_STICK_BASE -> {
                    fillPaint.alpha = fillAlpha(50, alpha)
                    canvas.drawCircle(x, y, w / 2f, fillPaint)
                    canvas.drawCircle(x, y, w / 2f, strokePaint)
                }

                KIND_STICK_KNOB -> {
                    fillPaint.alpha = fillAlpha(if (pressed) 150 else 90, alpha)
                    canvas.drawCircle(x, y, w / 2f, fillPaint)
                }

                KIND_TOOLBAR_BUTTON -> {
                    fillPaint.alpha = if (dim) 60 else if (pressed) 160 else 140
                    val rect = RectF(x - w / 2f, y - h / 2f, x + w / 2f, y + h / 2f)
                    canvas.drawRoundRect(rect, 10f, 10f, fillPaint)
                    canvas.drawRoundRect(rect, 10f, 10f, strokePaint)
                    drawFittedLabel(canvas, labelText(label), x, y, w - 8f, baseLabelSize * 0.8f)
                }

                KIND_SELECTION_RING -> {
                    val prevColor = strokePaint.color
                    val prevWidth = strokePaint.strokeWidth
                    strokePaint.color = Color.YELLOW
                    strokePaint.strokeWidth = 5f
                    canvas.drawCircle(x, y, w / 2f, strokePaint)
                    strokePaint.color = prevColor
                    strokePaint.strokeWidth = prevWidth
                }
            }
        }
    }

    private fun fillAlpha(base: Int, multiplier: Float): Int =
        (base * multiplier).toInt().coerceAtMost(255)

    private fun labelText(id: Int): String =
        if (id in LABELS.indices) LABELS[id] else ""

    /**
     * Icon buttons: complete round artwork with the bezel baked in, drawn
     * as a square sized to the hit area's smaller dimension (never
     * stretched into the pedal rects' aspect), with a pressed overlay.
     */
    private fun drawIconButton(
        canvas: Canvas, x: Float, y: Float, w: Float, h: Float,
        icon: Bitmap, pressed: Boolean
    ) {
        val size = min(w, h) * 1.08f
        iconDstRect.set(x - size / 2f, y - size / 2f, x + size / 2f, y + size / 2f)
        iconSrcRect.set(0, 0, icon.width, icon.height)
        canvas.drawBitmap(icon, iconSrcRect, iconDstRect, iconPaint)
        if (pressed) {
            fillPaint.alpha = 90
            canvas.drawCircle(x, y, max(iconDstRect.width(), iconDstRect.height()) / 2f, fillPaint)
        }
    }

    /**
     * Draws (possibly multi-line, via "\n") text centered at (cx, cy),
     * shrinking the font until every line fits within maxWidth - long
     * words like "HANDBRAKE" would otherwise spill over their button.
     */
    private fun drawFittedLabel(
        canvas: Canvas, text: String, cx: Float, cy: Float,
        maxWidth: Float, startSize: Float
    ) {
        val lines = text.split("\n")

        var size = startSize
        labelPaint.textSize = size
        var widest = 0f
        for (line in lines) widest = max(widest, labelPaint.measureText(line))

        val minSize = startSize * 0.4f
        while (widest > maxWidth && size > minSize) {
            size -= 2f
            labelPaint.textSize = size
            widest = 0f
            for (line in lines) widest = max(widest, labelPaint.measureText(line))
        }

        val lineHeight = labelPaint.descent() - labelPaint.ascent()
        val totalHeight = lineHeight * lines.size
        var y = cy - totalHeight / 2f - labelPaint.ascent()
        for (line in lines) {
            canvas.drawText(line, cx, y, labelPaint)
            y += lineHeight
        }

        labelPaint.textSize = startSize // restore for the next drawable
    }
}
