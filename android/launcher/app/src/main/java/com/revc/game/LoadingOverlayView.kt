package com.revc.game

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.os.SystemClock
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.util.AttributeSet
import android.view.View
import android.view.animation.LinearInterpolator
import kotlin.math.max
import kotlin.math.min

/**
 * Full-screen boot/loading overlay, drawn directly on a Canvas (no layout
 * XML, no Compose: this lives inside SDLActivity's view tree above the game
 * surface, and is driven by JNI callbacks from the engine's SDL thread --
 * a plain View keeps that wiring trivial and its footprint tiny).
 *
 * What it shows:
 *  - boot: Vice-City-night gradient, the wordmark, the current engine
 *    milestone ("Starting engine", "Initialising game systems", ...);
 *  - data load: a real progress bar with a percentage and the name of the
 *    file/stage the engine is currently working on (the engine reports
 *    every per-file chunk, see LoadingScreen() in src/core/main.cpp);
 *  - stall watchdog: after [IDLE_HINT_MS] without progress, a hint that
 *    names the folder the game files must live in (what "stuck on loading"
 *    almost always is);
 *  - fatal engine errors (e.g. invalid game data): the reason, and a tap
 *    anywhere closes the app.
 */
class LoadingOverlayView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null,
) : View(context, attrs) {

    /** Path shown in the stall hint; set by GameActivity before use. */
    var gameDirHint: String = ""

    /** Fired on a tap while an error is displayed (GameActivity: finish()). */
    var onTapInError: (() -> Unit)? = null

    /** -1 = indeterminate (milestone without a total). */
    private var percent = INDETERMINATE
    private var stage: String? = null
    private var error: String? = null

    private var lastEventUptimeMs = SystemClock.uptimeMillis()
    private var sweepPhase = 0f

    private val nightTop = 0xFF0B0714.toInt()
    private val nightMid = 0xFF1A1030.toInt()
    private val nightBottom = 0xFF2A1445.toInt()
    private val pink = 0xFFFF4E8E.toInt()
    private val pinkSoft = 0xFFFF7AB8.toInt()
    private val teal = 0xFF26C6DA.toInt()
    private val sunset = 0xFFFFB86B.toInt()
    private val bad = 0xFFFF5A6E.toInt()
    private val white = 0xFFF5EDFF.toInt()

    private val bgPaint = Paint()
    private val glowPaint = Paint()
    private val titlePaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
    }
    private val subtitlePaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        color = teal
        letterSpacing = 0.25f
    }
    private val stagePaint = TextPaint(Paint.ANTI_ALIAS_FLAG)
    private val percentPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        color = teal
    }
    private val hintPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { color = sunset }
    private val trackPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x2EF5EDFF }
    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val errorTitlePaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
        color = bad
        letterSpacing = 0.08f
    }
    private val tapPaint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        color = teal
        letterSpacing = 0.15f
    }

    // Rebuilt in onSizeChanged so onDraw stays allocation-free.
    private var barRect = RectF()
    private var sweepRect = RectF()
    private var hintLayout: StaticLayout? = null
    private var errorLayout: StaticLayout? = null

    private val sweepAnimator = ValueAnimator.ofFloat(0f, 1f).apply {
        duration = SWEEP_MS
        interpolator = LinearInterpolator()
        repeatCount = ValueAnimator.INFINITE
        addUpdateListener {
            sweepPhase = it.animatedValue as Float
            invalidate()
        }
    }

    init {
        // Swallow touches so nothing reaches the game surface behind.
        isClickable = true
        isFocusable = true
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (w <= 0 || h <= 0) return
        val wf = w.toFloat()
        val hf = h.toFloat()
        // The bar's fill gradient spans the full width.
        fillPaint.shader = LinearGradient(
            0f, 0f, wf, 0f, pink, teal, Shader.TileMode.CLAMP
        )
        // Wordmark: size the font and its gradient to this exact screen.
        titlePaint.textSize = min(wf * 0.22f, hf * 0.17f)
        titlePaint.shader = LinearGradient(
            0f, 0f, titlePaint.measureText(TITLE), 0f, pinkSoft, teal, Shader.TileMode.CLAMP
        )
        subtitlePaint.textSize = max(11f, hf * 0.024f)
        stagePaint.textSize = max(13f, hf * 0.026f)
        percentPaint.textSize = max(12f, hf * 0.022f)
        hintPaint.textSize = max(11f, hf * 0.02f)
        errorTitlePaint.textSize = max(18f, hf * 0.038f)
        tapPaint.textSize = max(11f, hf * 0.02f)
        hintLayout = null
        errorLayout = null
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        lastEventUptimeMs = SystemClock.uptimeMillis()
        sweepAnimator.start()
    }

    override fun onDetachedFromWindow() {
        sweepAnimator.cancel()
        super.onDetachedFromWindow()
    }

    /** New milestone or file progress; percent < 0 for indeterminate. */
    fun setProgress(newPercent: Int, newStage: String?) {
        percent = newPercent
        if (newStage != null) stage = newStage
        lastEventUptimeMs = SystemClock.uptimeMillis()
        contentDescription = "${stage ?: ""} ${newPercent.takeIf { it >= 0 }?.let { "$it%" } ?: ""}"
        invalidate()
    }

    /** Fatal engine-side error: replaces the whole screen content. */
    fun setError(message: String) {
        error = message
        errorLayout = null
        lastEventUptimeMs = SystemClock.uptimeMillis()
        contentDescription = message
        invalidate()
    }

    override fun onTouchEvent(event: android.view.MotionEvent): Boolean {
        if (event.action == android.view.MotionEvent.ACTION_DOWN && error != null) {
            onTapInError?.invoke()
            return true
        }
        return true // swallow everything: the surface is not ready for input
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        drawBackground(canvas, w, h)

        val err = error
        if (err != null) {
            drawError(canvas, w, h, err)
        } else {
            drawWordmark(canvas, w, h)
            drawProgressArea(canvas, w, h)
        }
    }

    // --- background: Vice City night with a horizon glow -----------------------

    private fun drawBackground(canvas: Canvas, w: Float, h: Float) {
        bgPaint.shader = LinearGradient(
            0f, 0f, 0f, h, intArrayOf(nightTop, nightMid, nightBottom),
            floatArrayOf(0f, 0.55f, 1f), Shader.TileMode.CLAMP
        )
        canvas.drawRect(0f, 0f, w, h, bgPaint)

        glowPaint.shader = RadialGradient(
            w * 0.5f, h * 1.02f, w * 0.55f,
            (sunset and 0x00FFFFFF) or 0x33000000, (pink and 0x00FFFFFF) or 0x11000000,
            Shader.TileMode.CLAMP
        )
        canvas.drawRect(0f, h * 0.72f, w, h, glowPaint)
    }

    // --- wordmark ----------------------------------------------------------------

    private fun drawWordmark(canvas: Canvas, w: Float, h: Float) {
        val titleY = h * 0.40f
        val titleX = (w - titlePaint.measureText(TITLE)) / 2f
        canvas.drawText(TITLE, titleX, titleY, titlePaint)

        val subtitle = context.getString(R.string.launcher_subtitle)
        val subX = (w - subtitlePaint.measureText(subtitle)) / 2f
        canvas.drawText(subtitle, subX, titleY + subtitlePaint.textSize * 2.2f, subtitlePaint)
    }

    // --- stage + progress bar -----------------------------------------------------

    private fun drawProgressArea(canvas: Canvas, w: Float, h: Float) {
        val margin = w * 0.12f
        val barW = w - 2f * margin
        val barH = max(5f, h * 0.009f)
        val barY = h * 0.84f
        barRect.set(margin, barY, margin + barW, barY + barH)

        // What is being computed right now.
        stagePaint.color = (white and 0x00FFFFFF) or 0xB3F5EDFF.toInt()
        val stageText = stage
            ?: context.getString(R.string.loading_game)
        val ellipsized = android.text.TextUtils.ellipsize(
            stageText, stagePaint, barW, android.text.TextUtils.TruncateAt.END
        ).toString()
        canvas.drawText(ellipsized, 0, ellipsized.length, margin, barY - barH * 2.5f, stagePaint)

        if (percent >= 0) {
            val label = "$percent%"
            canvas.drawText(
                label, margin + barW - percentPaint.measureText(label),
                barY - barH * 2.5f, percentPaint
            )
        }

        // Track.
        canvas.drawRoundRect(barRect, barH, barH, trackPaint)

        if (percent < 0) {
            // Indeterminate: a gradient segment sweeping across the track.
            val segW = barW * 0.28f
            val x = margin - segW + (barW + 2f * segW) * sweepPhase
            sweepRect.set(x, barY, x + segW, barY + barH)
            sweepRect.left = max(sweepRect.left, margin)
            sweepRect.right = min(sweepRect.right, margin + barW)
            if (sweepRect.right > sweepRect.left) {
                fillPaint.alpha = 230
                canvas.drawRoundRect(sweepRect, barH, barH, fillPaint)
                fillPaint.alpha = 255
            }
        } else {
            val fillW = barW * (percent / 100f)
            if (fillW > 0f) {
                sweepRect.set(margin, barY, margin + fillW, barY + barH)
                canvas.drawRoundRect(sweepRect, barH, barH, fillPaint)
            }
        }

        // Stall watchdog: no engine event for a while and no error yet.
        val idleMs = SystemClock.uptimeMillis() - lastEventUptimeMs
        if (idleMs > IDLE_HINT_MS) {
            val layout = hintLayout ?: StaticLayout.Builder
                .obtain(
                    context.getString(R.string.loading_stuck_hint, gameDirHint),
                    0, context.getString(R.string.loading_stuck_hint, gameDirHint).length,
                    hintPaint, (w * 0.76f).toInt()
                )
                .setAlignment(Layout.Alignment.ALIGN_CENTER)
                .setLineSpacing(0f, 1.25f)
                .build()
                .also { hintLayout = it }
            canvas.save()
            canvas.translate((w - layout.width) / 2f, barRect.bottom + h * 0.022f)
            layout.draw(canvas)
            canvas.restore()
        }
    }

    // --- fatal error ---------------------------------------------------------------

    private fun drawError(canvas: Canvas, w: Float, h: Float, message: String) {
        val title = context.getString(R.string.loading_error_title)
        val titleX = (w - errorTitlePaint.measureText(title)) / 2f
        canvas.drawText(title, titleX, h * 0.34f, errorTitlePaint)

        stagePaint.color = white
        val layout = errorLayout ?: StaticLayout.Builder
            .obtain(message, 0, message.length, stagePaint, (w * 0.8f).toInt())
            .setAlignment(Layout.Alignment.ALIGN_CENTER)
            .setLineSpacing(0f, 1.35f)
            .build()
            .also { errorLayout = it }
        canvas.save()
        canvas.translate((w - layout.width) / 2f, h * 0.40f)
        layout.draw(canvas)
        canvas.restore()

        val tap = context.getString(R.string.loading_tap_to_close)
        canvas.drawText(
            tap, (w - tapPaint.measureText(tap)) / 2f, h * 0.68f, tapPaint
        )
    }

    companion object {
        private const val TITLE = "reVC"
        private const val INDETERMINATE = -1
        private const val SWEEP_MS = 1500L
        private const val IDLE_HINT_MS = 15_000L
    }
}
