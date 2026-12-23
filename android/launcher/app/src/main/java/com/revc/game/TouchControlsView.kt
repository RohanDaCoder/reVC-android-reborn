package com.revc.game

import android.content.Context
import android.content.SharedPreferences
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PointF
import android.graphics.Rect
import android.graphics.RectF
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.view.DisplayCutout
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * On-screen virtual gamepad, drawn directly over the SDL surface.
 *
 * Feeds everything into the native side (TouchControls.cpp) exactly as a
 * real SDL_GameController would -- a left stick, a right stick, and the
 * standard PS2-style face/shoulder/dpad buttons -- using the game's own
 * default bindings (see CControllerConfigManager::MapIdToButtonId() in
 * ControllerConfig.cpp, the actual source of truth this mirrors):
 *   Circle = fire, Cross = accelerate/sprint, Square = brake/jump,
 *   Triangle = enter/exit vehicle, R1 = handbrake/target, L1 = radio/phone,
 *   L2/R2 = cycle weapon or look left/right, Select = change camera,
 *   L3 = horn/duck, D-Pad = frontend navigation.
 *
 * The frontend menu is entirely D-Pad + Cross/Circle + Start driven (no
 * mouse), so the layout adapts to what nativeGetGameContext() reports:
 * menu, on foot, or in a vehicle.
 */
class TouchControlsView(context: Context) : View(context) {

    // JNI bridge to the native side (src/skel/android/TouchControls.cpp).
    // Declared as instance external funs: the name-based JNI symbols
    // (Java_com_revc_game_TouchControlsView_*) are identical for static and
    // instance natives, and TouchControls.cpp takes the second parameter as
    // jobject either way, so the binding is unchanged from the Java version.
    private external fun nativeSetStick(stick: Int, x: Float, y: Float)
    private external fun nativeSetButton(button: Int, pressed: Boolean)
    private external fun nativeSetMenuMouse(x: Float, y: Float, down: Boolean)
    private external fun nativeSkipCutscene()
    private external fun nativeGetGameContext(): Int // 0 = menu, 1 = on foot, 2 = in vehicle
    private external fun nativeIsControllerConnected(): Boolean
    private external fun nativeSetRenderScale(percent: Int)
    private external fun nativeGetRenderScale(): Int

    companion object {
        private const val STICK_LEFT = 0
        private const val STICK_RIGHT = 1

        private const val BTN_CIRCLE = 0
        private const val BTN_CROSS = 1
        private const val BTN_SQUARE = 2
        private const val BTN_TRIANGLE = 3
        private const val BTN_L1 = 4
        private const val BTN_R1 = 5
        private const val BTN_L2 = 6
        private const val BTN_R2 = 7
        private const val BTN_SELECT = 8
        private const val BTN_START = 9
        private const val BTN_L3 = 10
        private const val BTN_R3 = 11
        private const val BTN_DPAD_UP = 12
        private const val BTN_DPAD_DOWN = 13
        private const val BTN_DPAD_LEFT = 14
        private const val BTN_DPAD_RIGHT = 15

        private const val CONTEXT_MENU = 0
        private const val CONTEXT_ON_FOOT = 1
        private const val CONTEXT_VEHICLE = 2
        private const val CONTEXT_CUTSCENE = 3

        private const val MIN_SCALE = 0.5f
        private const val MAX_SCALE = 1.8f

        // Internal render resolution (see DEVICE{GET,SET}RENDERSCALE, wired up
        // through librw's GL3/SDL2 backend): a performance/sharpness tradeoff,
        // independent of everything else here. 100 = native. Persisted globally
        // (not per-context like the layout customization above).
        //
        // UI disabled for now: on-device testing showed visible flicker when
        // changing it (still not root-caused -- possibly MIUI's Game Turbo
        // overlay fighting for the same top-right corner, possibly something
        // in our own blit path; needs to be reproduced without that overlay in
        // the way before it's trusted). The native engine plumbing stays in
        // (dead code, only reachable from here) so it doesn't need re-doing
        // once it's actually root-caused -- just flip this back to true.
        private const val RENDER_SCALE_UI_ENABLED = false
        private const val PREF_RENDER_SCALE = "render_scale_percent"
        private const val RENDER_SCALE_MIN = 25
        private const val RENDER_SCALE_MAX = 100
        private const val RENDER_SCALE_STEP = 5
    }

    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG)

    private class Stick(val id: Int, val prefKey: String) {
        var baseRadius = 0f
        var knobRadius = 0f
        var center = PointF()
        var knob = PointF()
        var pointerId = -1
        var visible = true

        // Camera stick only: a "floating" look pad instead of a fixed-center
        // joystick -- a finger placed *anywhere* in a wide zone spawns the
        // stick right there (mobile-style camera drag, e.g. Free Fire/PUBG
        // Mobile), instead of requiring you to precisely find the small
        // resting circle. Deflection from that point still behaves exactly
        // like a normal analog stick (proportional, clamped, held = keeps
        // turning), just anchored wherever the drag started.
        var isLookPad = false
        var grabZone = RectF() // where a finger may land to grab this pad
        var dragOrigin = PointF() // this drag's floating center, set on touch-down
    }

    private class Button(val id: Int, var label: String) {
        var icon: Bitmap? = null // when set, drawn instead of the plain circle+label (see onDraw)
        var hitRect = RectF()
        var roundedRect = false // vs circle
        var pointerId = -1
        var pressed = false
        var visible = true
    }

    private val leftStick = Stick(STICK_LEFT, "L")
    private val rightStick = Stick(STICK_RIGHT, "R")

    init {
        rightStick.isLookPad = true
    }

    // A finger that landed on empty menu space (not on the D-Pad/OK/Back/Start)
    // acts as a direct pointer: menus support real mouse hover/click already,
    // this just feeds it. Independent of the D-Pad, both work at the same time.
    private var menuMousePointerId = -1

    private val buttons = arrayOf(
        Button(BTN_CIRCLE, "O"),
        Button(BTN_CROSS, "X"),
        Button(BTN_SQUARE, "□"), // square
        Button(BTN_TRIANGLE, "△"), // triangle
        Button(BTN_L1, "L1"),
        Button(BTN_R1, "R1"),
        Button(BTN_L2, "L2"),
        Button(BTN_R2, "R2"),
        Button(BTN_SELECT, "SELECT"),
        Button(BTN_START, "START"),
        Button(BTN_L3, "L3"),
        Button(BTN_R3, "R3"),
        Button(BTN_DPAD_UP, "↑"),
        Button(BTN_DPAD_DOWN, "↓"),
        Button(BTN_DPAD_LEFT, "←"),
        Button(BTN_DPAD_RIGHT, "→"),
    )

    // Renamed from the Java fields width/height: Kotlin unifies fields and
    // accessors, so a property named "width" would collide with View.getWidth().
    private var viewWidth = 0
    private var viewHeight = 0
    private var currentContext = CONTEXT_ON_FOOT
    private var baseLabelSize = 0f

    // Punch-hole/notch safe area, in sensorLandscape this can land on either
    // the left or right edge depending on which way the phone is rotated --
    // controls need to steer clear of it or a real camera cutout eats them.
    private var safeLeft = 0
    private var safeTop = 0
    private var safeRight = 0
    private var safeBottom = 0

    // Usable area after the safe insets above -- every layout*() method
    // anchors to these instead of raw 0/width/height.
    private var areaLeft = 0f
    private var areaTop = 0f
    private var areaRight = 0f
    private var areaBottom = 0f

    // Per-control, per-context position offset and size scale, so a control
    // dragged/resized in the on-foot layout doesn't affect the vehicle one
    // (they mostly share the same button IDs but different default spots).
    private val layoutPrefs: SharedPreferences =
        context.getSharedPreferences("touch_controls_layout", Context.MODE_PRIVATE)
    private var editMode = false
    private var selectedButton: Button? = null
    private var selectedStick: Stick? = null
    private val editToggleRect = RectF()
    private val shrinkRect = RectF()
    private val growRect = RectF()
    private val resetRect = RectF()

    private var renderScalePercent =
        if (RENDER_SCALE_UI_ENABLED) layoutPrefs.getInt(PREF_RENDER_SCALE, RENDER_SCALE_MAX)
        else RENDER_SCALE_MAX
    // The native engine may still be mid-init when this view first attaches
    // (it runs on its own thread) -- nativeSetRenderScale() itself is safe
    // to call any time (see Engine::setRenderScale's own guard), so we just
    // keep re-applying the saved value on every poll tick until it reads
    // back correctly, then stop.
    private var renderScaleApplied = false
    private var showRenderScalePanel = false
    private val renderScaleBadgeRect = RectF()
    private val renderScaleCloseRect = RectF()
    private val renderScalePlusRect = RectF()
    private val renderScaleMinusRect = RectF()

    private val contextPoller = Handler(Looper.getMainLooper())
    private val pollContext = object : Runnable {
        override fun run() {
            var ctx = currentContext
            var controllerConnected = false
            try {
                ctx = nativeGetGameContext()
                controllerConnected = nativeIsControllerConnected()
                if (RENDER_SCALE_UI_ENABLED && !renderScaleApplied) {
                    nativeSetRenderScale(renderScalePercent)
                    if (nativeGetRenderScale() == renderScalePercent) renderScaleApplied = true
                }
            } catch (e: UnsatisfiedLinkError) {
                // native lib not ready yet, keep current layout
            }

            // A real gamepad drives pad 0 directly the moment it's connected
            // (see CapturePad() in sdl2.cpp) -- the virtual controls would
            // just be redundant clutter on screen, or worse, fight the
            // physical stick if a finger is still resting on one.
            val shouldShow = !controllerConnected
            if (shouldShow != (visibility == View.VISIBLE)) {
                if (!shouldShow) {
                    releaseAllInput()
                    editMode = false
                    selectedButton = null
                    selectedStick = null
                }
                visibility = if (shouldShow) View.VISIBLE else View.GONE
            }

            if (ctx != currentContext) {
                currentContext = ctx
                releaseAllInput()
                layoutControls()
                invalidate()
            }
            contextPoller.postDelayed(this, 200)
        }
    }

    // Custom artwork for the buttons that used to show just a Spanish word --
    // each one is a complete button graphic (its own glossy circle/bezel),
    // so it's drawn in place of our usual fillPaint+strokePaint circle and
    // label, not on top of it (see onDraw). Loaded once here; Button.icon
    // just points at whichever of these applies for the current context.
    private val icRun: Bitmap = loadIcon(context, R.drawable.ic_run)
    private val icJump: Bitmap = loadIcon(context, R.drawable.ic_jump)
    private val icShoot: Bitmap = loadIcon(context, R.drawable.ic_shoot)
    private val icEnterVehicle: Bitmap = loadIcon(context, R.drawable.ic_enter_vehicle)
    private val icExitVehicle: Bitmap = loadIcon(context, R.drawable.ic_exit_vehicle)
    private val icPhone: Bitmap = loadIcon(context, R.drawable.ic_phone)
    private val icAim: Bitmap = loadIcon(context, R.drawable.ic_aim)
    private val icCamera: Bitmap = loadIcon(context, R.drawable.ic_camera)
    private val icAccelerate: Bitmap = loadIcon(context, R.drawable.ic_accelerate)
    private val icBrake: Bitmap = loadIcon(context, R.drawable.ic_brake)
    private val icHandbrake: Bitmap = loadIcon(context, R.drawable.ic_handbrake)
    private val icRadio: Bitmap = loadIcon(context, R.drawable.ic_radio)
    private val icHorn: Bitmap = loadIcon(context, R.drawable.ic_horn)

    private fun loadIcon(context: Context, resId: Int): Bitmap =
        BitmapFactory.decodeResource(context.resources, resId)!!

    // Set while a finger drags the currently selected control in edit mode.
    private var editDragPointerId = -1
    private var dragLastX = 0f
    private var dragLastY = 0f

    init {
        setWillNotDraw(false)

        fillPaint.color = Color.WHITE
        strokePaint.color = Color.WHITE
        strokePaint.alpha = 160
        strokePaint.style = Paint.Style.STROKE
        strokePaint.strokeWidth = 3f
        labelPaint.color = Color.WHITE
        labelPaint.textAlign = Paint.Align.CENTER

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            setOnApplyWindowInsetsListener { _, insets ->
                applyCutoutInsets(insets)
                insets
            }
        }
    }

    private fun applyCutoutInsets(insets: WindowInsets) {
        val cutout: DisplayCutout? = insets.displayCutout
        var left = 0
        var top = 0
        var right = 0
        var bottom = 0
        if (cutout != null) {
            left = cutout.safeInsetLeft
            top = cutout.safeInsetTop
            right = cutout.safeInsetRight
            bottom = cutout.safeInsetBottom
        }
        if (left != safeLeft || top != safeTop || right != safeRight || bottom != safeBottom) {
            safeLeft = left
            safeTop = top
            safeRight = right
            safeBottom = bottom
            layoutControls()
            invalidate()
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        contextPoller.postDelayed(pollContext, 500)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val insets = rootWindowInsets
            if (insets != null) applyCutoutInsets(insets)
        }
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        contextPoller.removeCallbacks(pollContext)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        viewWidth = w
        viewHeight = h
        layoutControls()
    }

    private fun b(id: Int): Button = buttons.first { it.id == id }

    private fun layoutControls() {
        if (viewWidth == 0 || viewHeight == 0) return

        areaLeft = safeLeft.toFloat()
        areaTop = safeTop.toFloat()
        areaRight = viewWidth - safeRight.toFloat()
        areaBottom = viewHeight - safeBottom.toFloat()

        val margin = min(viewWidth, viewHeight) * 0.06f
        val baseRadius = min(viewWidth, viewHeight) * 0.15f

        leftStick.baseRadius = baseRadius
        leftStick.knobRadius = baseRadius * 0.45f
        leftStick.center.set(areaLeft + margin + baseRadius, areaBottom - margin - baseRadius)
        applyStickCustomization(leftStick)

        rightStick.baseRadius = baseRadius
        rightStick.knobRadius = baseRadius * 0.45f
        rightStick.center.set(areaRight - margin - baseRadius, areaBottom - margin - baseRadius)
        applyStickCustomization(rightStick)
        // Grab zone for the look pad: the whole right half of the screen, not
        // just the small visual circle -- a finger can land anywhere there to
        // start dragging. Buttons still win ties (checked first in
        // handleDown), so this doesn't steal taps meant for them.
        val midX = (areaLeft + areaRight) / 2f
        rightStick.grabZone.set(midX, areaTop, areaRight, areaBottom)

        baseLabelSize = baseRadius * 0.3f
        labelPaint.textSize = baseLabelSize

        for (btn in buttons) {
            btn.visible = false
            btn.roundedRect = false
            btn.icon = null // each context re-sets whichever buttons it wants iconified
        }

        when (currentContext) {
            CONTEXT_MENU -> layoutMenu(margin, baseRadius)
            CONTEXT_VEHICLE -> layoutVehicle(margin, baseRadius)
            CONTEXT_CUTSCENE -> layoutCutscene()
            else -> layoutOnFoot(margin, baseRadius)
        }

        layoutEditToolbar(baseRadius)
        layoutRenderScalePanel(baseRadius)
    }

    /** Small badge, top-right, in every context -- tap to reveal +/- steppers. */
    private fun layoutRenderScalePanel(baseRadius: Float) {
        if (!RENDER_SCALE_UI_ENABLED) return
        val h = baseRadius * 0.32f
        val badgeW = baseRadius * 0.6f
        val right = areaRight - 6f
        val y = areaTop + 6f
        renderScaleBadgeRect.set(right - badgeW, y, right, y + h)

        if (!showRenderScalePanel) return

        val gap = h * 0.25f
        val sideW = h * 1.3f
        renderScaleCloseRect.set(renderScaleBadgeRect.left - gap - sideW, y, renderScaleBadgeRect.left - gap, y + h)
        renderScalePlusRect.set(renderScaleCloseRect.left - gap - sideW, y, renderScaleCloseRect.left - gap, y + h)
        renderScaleMinusRect.set(renderScalePlusRect.left - gap - sideW, y, renderScalePlusRect.left - gap, y + h)
    }

    /** Small always-on-top toolbar, bottom-center -- clear of every context's own controls. */
    private fun layoutEditToolbar(baseRadius: Float) {
        val midX = (areaLeft + areaRight) / 2f
        val toggleH = baseRadius * 0.4f
        val toggleW = baseRadius * (if (editMode) 0.75f else 0.55f)
        val y = areaBottom - toggleH - 6f
        editToggleRect.set(midX - toggleW / 2f, y, midX + toggleW / 2f, y + toggleH)

        if (editMode) {
            val gap = toggleW * 0.35f
            val sideW = toggleH * 1.3f
            shrinkRect.set(editToggleRect.left - gap - sideW, y, editToggleRect.left - gap, y + toggleH)
            growRect.set(editToggleRect.right + gap, y, editToggleRect.right + gap + sideW, y + toggleH)
            resetRect.set(growRect.right + gap, y, growRect.right + gap + sideW * 1.6f, y + toggleH)
        }
    }

    /** Cutscenes take control away entirely -- just one big, unmistakable skip button. */
    private fun layoutCutscene() {
        leftStick.visible = false
        rightStick.visible = false

        val w = viewWidth * 0.2f
        val h = viewHeight * 0.09f
        placeRect(BTN_CROSS, areaRight - w - viewWidth * 0.04f, areaBottom - h - viewHeight * 0.05f, areaRight - viewWidth * 0.04f, areaBottom - viewHeight * 0.05f)
        b(BTN_CROSS).label = "SKIP"
    }

    /** Frontend menus are D-Pad + confirm/cancel + Start driven -- no mouse, no sticks. */
    private fun layoutMenu(margin: Float, baseRadius: Float) {
        leftStick.visible = false
        rightStick.visible = false

        // D-Pad cross, bottom-left. In a "+" layout the diagonal neighbors
        // (e.g. UP and LEFT) are the tight fit, not the opposite pair (UP and
        // DOWN) -- their center distance is spread*sqrt(2), so spread needs
        // to clear dR*sqrt(2) (~1.41*dR) for the circles not to overlap.
        val dCx = areaLeft + margin + baseRadius * 1.1f
        val dCy = areaBottom - margin - baseRadius * 1.1f
        val dR = baseRadius * 0.36f
        val spread = dR * 1.75f
        placeCircle(BTN_DPAD_UP, dCx, dCy - spread, dR)
        placeCircle(BTN_DPAD_DOWN, dCx, dCy + spread, dR)
        placeCircle(BTN_DPAD_LEFT, dCx - spread, dCy, dR)
        placeCircle(BTN_DPAD_RIGHT, dCx + spread, dCy, dR)

        // Confirm / cancel, bottom-right. Cancel is Triangle here, not
        // Circle: this game binds "back" to Triangle (TRIANGLE_BACK_BUTTON
        // in config.h), a Circle press does nothing in the frontend.
        val fCx = areaRight - margin - baseRadius
        val fCy = areaBottom - margin - baseRadius
        placeCircle(BTN_CROSS, fCx, fCy + dR * 1.9f, dR * 1.3f)
        placeCircle(BTN_TRIANGLE, fCx, fCy - dR * 1.9f, dR * 1.3f)

        val midX = (areaLeft + areaRight) / 2f
        placeRect(BTN_START, midX - baseRadius * 0.6f, areaTop + margin, midX + baseRadius * 0.6f, areaTop + margin + baseRadius * 0.5f)

        b(BTN_CROSS).label = "OK"
        b(BTN_TRIANGLE).label = "BACK"
    }

    private fun layoutOnFoot(margin: Float, baseRadius: Float) {
        leftStick.visible = true
        rightStick.visible = true

        b(BTN_CROSS).label = "RUN"
        b(BTN_CROSS).icon = icRun
        b(BTN_SQUARE).label = "JUMP"
        b(BTN_SQUARE).icon = icJump
        b(BTN_CIRCLE).label = "SHOOT"
        b(BTN_CIRCLE).icon = icShoot
        b(BTN_TRIANGLE).label = "ENTER"
        b(BTN_TRIANGLE).icon = icEnterVehicle

        // Face buttons, diamond above the right stick.
        val faceCx = rightStick.center.x
        val faceCy = rightStick.center.y - baseRadius * 2.0f
        val btnR = baseRadius * 0.34f
        val spread = btnR * 1.7f
        placeCircle(BTN_TRIANGLE, faceCx, faceCy - spread, btnR)
        placeCircle(BTN_CROSS, faceCx, faceCy + spread, btnR)
        placeCircle(BTN_SQUARE, faceCx - spread, faceCy, btnR)
        placeCircle(BTN_CIRCLE, faceCx + spread, faceCy, btnR)

        // L1/L2/R1/R2, in a row above the left stick. Centers need to be at
        // least 2*shR apart or the circles themselves overlap -- give them a
        // clear gap on top of that.
        val shR = baseRadius * 0.3f
        val shGap = shR * 2.5f
        val rowY = leftStick.center.y - baseRadius * 2.05f
        placeCircle(BTN_L2, leftStick.center.x - shGap * 1.5f, rowY, shR)
        placeCircle(BTN_L1, leftStick.center.x - shGap * 0.5f, rowY, shR)
        placeCircle(BTN_R1, leftStick.center.x + shGap * 0.5f, rowY, shR)
        placeCircle(BTN_R2, leftStick.center.x + shGap * 1.5f, rowY, shR)

        b(BTN_L1).label = "PHONE"
        b(BTN_L1).icon = icPhone
        b(BTN_R1).label = "AIM"
        b(BTN_R1).icon = icAim

        // Duck (L3 -- CPad::DuckJustDown() reads LeftShock, the left stick
        // click). Was never placed on foot at all, so there was no way to
        // crouch. Same spot layoutVehicle() already uses for L3/horn:
        // centered above the L1/L2/R1/R2 row.
        placeCircle(BTN_L3, leftStick.center.x, rowY - shR * 2.2f, shR)
        b(BTN_L3).label = "CROUCH"

        // D-Pad Left/Right, flanking L3 -- Long Night edition only. Its NPC
        // dialogue prompts (e.g. talking to the SWAT character) read a
        // keyboard-bound yes/no choice that the PS2 build auto-detects as
        // D-Pad Left/Right (confirmed by a modder who works on Long Night's
        // scripting) -- left = yes, right = no. Not a vanilla VC mechanic,
        // so this stays out of the standard edition's layout. Arrows instead
        // of "YES"/"NO" text so it reads the same regardless of the player's
        // language.
        if (BuildConfig.IS_LONG_NIGHT_EDITION) {
            placeCircle(BTN_DPAD_LEFT, leftStick.center.x - shR * 2.6f, rowY - shR * 2.2f, shR)
            placeCircle(BTN_DPAD_RIGHT, leftStick.center.x + shR * 2.6f, rowY - shR * 2.2f, shR)
            b(BTN_DPAD_LEFT).label = "←"
            b(BTN_DPAD_RIGHT).label = "→"
        }

        // Look behind (R3 -- CPad::GetLookBehindForPed() reads RightShock,
        // the right stick click). BTN_R3 was never placed in ANY context at
        // all -- not just missing here, genuinely unreachable by touch.
        // Mods that read a raw pad button via IS_BUTTON_PRESSED/
        // GET_PAD_STATE (button id 19 = RightShock, see
        // CRunningScript::GetPadState) for their own custom prompts --
        // e.g. a yes/no choice -- would be just as stuck.
        placeCircle(BTN_R3, faceCx, faceCy - spread - btnR * 1.9f, shR)
        b(BTN_R3).label = "LOOK\nBEHIND"

        // Select (camera view), top area but clear of the radar (top-left,
        // see RADAR_LEFT/TOP/WIDTH/HEIGHT in Radar.h -- roughly the left 21%
        // of the screen). Round, like every other icon button now, instead
        // of a wide rect the round artwork would get squashed into.
        val camR = baseRadius * 0.32f
        val camCx = max(areaLeft + margin + camR, areaLeft + (areaRight - areaLeft) * 0.24f)
        placeCircle(BTN_SELECT, camCx, areaTop + margin + camR, camR)
        b(BTN_SELECT).label = "CAM"
        b(BTN_SELECT).icon = icCamera

        // Start (pause), top-right corner.
        placeRect(BTN_START, areaRight - margin - baseRadius * 0.7f, areaTop + margin, areaRight - margin, areaTop + margin + baseRadius * 0.35f)
        b(BTN_START).label = "≡"
    }

    private fun layoutVehicle(margin: Float, baseRadius: Float) {
        leftStick.visible = true  // steering
        rightStick.visible = true // camera

        // Big gas/brake pedals, stacked to the right of the right stick area,
        // large enough to hit reliably without looking.
        val pedalW = baseRadius * 0.9f
        val pedalH = baseRadius * 1.0f
        val px = rightStick.center.x - baseRadius * 2.1f
        placeRect(BTN_CROSS, px - pedalW / 2, areaBottom - margin - pedalH, px + pedalW / 2, areaBottom - margin)
        placeRect(BTN_SQUARE, px - pedalW / 2, areaBottom - margin - pedalH * 2.1f, px + pedalW / 2, areaBottom - margin - pedalH * 1.1f)
        b(BTN_CROSS).label = "GAS"
        b(BTN_CROSS).icon = icAccelerate
        b(BTN_SQUARE).label = "BRAKE"
        b(BTN_SQUARE).icon = icBrake

        val btnR = baseRadius * 0.32f
        val faceCx = rightStick.center.x
        val faceCy = rightStick.center.y - baseRadius * 2.1f
        placeCircle(BTN_TRIANGLE, faceCx, faceCy - btnR * 1.6f, btnR)
        placeCircle(BTN_CIRCLE, faceCx, faceCy + btnR * 1.6f, btnR)
        b(BTN_TRIANGLE).label = "EXIT"
        b(BTN_TRIANGLE).icon = icExitVehicle
        b(BTN_CIRCLE).label = "SHOOT"
        b(BTN_CIRCLE).icon = icShoot

        val shR = baseRadius * 0.3f
        val rowY = leftStick.center.y - baseRadius * 1.9f
        placeCircle(BTN_L1, leftStick.center.x - shR * 1.2f, rowY, shR)
        placeCircle(BTN_R1, leftStick.center.x + shR * 1.2f, rowY, shR)
        b(BTN_L1).label = "RADIO"
        b(BTN_L1).icon = icRadio
        b(BTN_R1).label = "HANDBRAKE"
        b(BTN_R1).icon = icHandbrake

        // Drive-by (L2/R2 -- CPad::GetLookLeft()/GetLookRight(), read
        // straight off LeftShoulder2/RightShoulder2). These were never
        // placed in the vehicle context at all, so there was no way to
        // shoot out either side while driving. Flanking L1/R1, same
        // shGap-style spacing layoutOnFoot() uses for its L1/L2/R1/R2 row.
        val shGap = shR * 2.5f
        placeCircle(BTN_L2, leftStick.center.x - shGap * 1.5f, rowY, shR)
        placeCircle(BTN_R2, leftStick.center.x + shGap * 1.5f, rowY, shR)
        b(BTN_L2).label = "SHOOT\nLEFT"
        b(BTN_R2).label = "SHOOT\nRIGHT"

        placeCircle(BTN_L3, leftStick.center.x, rowY - shR * 2.2f, shR)
        b(BTN_L3).label = "HORN"
        b(BTN_L3).icon = icHorn

        // Sub-missions (R3 -- also CPad::GetLookBehindForPed()'s button on
        // foot, but in a vehicle this same physical button is what
        // CONTROLLER_BUTTONS binds to TOGGLE_SUBMISSIONS: entering a
        // Police/Ambulance/Firetruck/Taxi and pressing R3 starts the
        // Vigilante/Paramedic/Firefighter/Taxi Driver side missions (needed
        // for 100%). Was only ever placed on foot, never here, so there was
        // no way to start any of them by touch.
        placeCircle(BTN_R3, faceCx, faceCy - btnR * 1.6f - shR * 2.2f, shR)
        b(BTN_R3).label = "SIDE\nMISSION"

        val camR = baseRadius * 0.32f
        val camCx = max(areaLeft + margin + camR, areaLeft + (areaRight - areaLeft) * 0.24f)
        placeCircle(BTN_SELECT, camCx, areaTop + margin + camR, camR)
        b(BTN_SELECT).label = "CAM"
        b(BTN_SELECT).icon = icCamera

        // Start (pause) -- was never placed in this context at all, so there
        // was simply no way to pause while driving. Same top-right spot as
        // on foot.
        placeRect(BTN_START, areaRight - margin - baseRadius * 0.7f, areaTop + margin, areaRight - margin, areaTop + margin + baseRadius * 0.35f)
        b(BTN_START).label = "≡"
    }

    private fun placeCircle(id: Int, cx: Float, cy: Float, radius: Float) {
        val btn = b(id)
        btn.visible = true
        btn.roundedRect = false
        btn.hitRect.set(cx - radius, cy - radius, cx + radius, cy + radius)
        applyButtonCustomization(btn)
    }

    private fun placeRect(id: Int, left: Float, top: Float, right: Float, bottom: Float) {
        val btn = b(id)
        btn.visible = true
        btn.roundedRect = true
        btn.hitRect.set(left, top, right, bottom)
        applyButtonCustomization(btn)
    }

    // --- Layout customization (edit mode) ------------------------------------

    private fun prefKeyBase(controlKey: String): String {
        return "${currentContext}_$controlKey"
    }

    private fun applyButtonCustomization(btn: Button) {
        val key = prefKeyBase("btn${btn.id}")
        val dx = layoutPrefs.getFloat(key + "_dx", 0f)
        val dy = layoutPrefs.getFloat(key + "_dy", 0f)
        val scale = layoutPrefs.getFloat(key + "_scale", 1f)
        if (dx == 0f && dy == 0f && scale == 1f) return

        val cx = btn.hitRect.centerX() + dx
        val cy = btn.hitRect.centerY() + dy
        val w = btn.hitRect.width() * scale
        val h = btn.hitRect.height() * scale
        btn.hitRect.set(cx - w / 2f, cy - h / 2f, cx + w / 2f, cy + h / 2f)
    }

    private fun applyStickCustomization(s: Stick) {
        val key = prefKeyBase("stick${s.prefKey}")
        val dx = layoutPrefs.getFloat(key + "_dx", 0f)
        val dy = layoutPrefs.getFloat(key + "_dy", 0f)
        val scale = layoutPrefs.getFloat(key + "_scale", 1f)
        s.center.offset(dx, dy)
        s.baseRadius *= scale
        s.knobRadius *= scale
        s.knob.set(s.center.x, s.center.y)
    }

    private fun saveButtonOffset(btn: Button, dx: Float, dy: Float) {
        val key = prefKeyBase("btn${btn.id}")
        val prevDx = layoutPrefs.getFloat(key + "_dx", 0f)
        val prevDy = layoutPrefs.getFloat(key + "_dy", 0f)
        layoutPrefs.edit().putFloat(key + "_dx", prevDx + dx).putFloat(key + "_dy", prevDy + dy).apply()
    }

    private fun saveStickOffset(s: Stick, dx: Float, dy: Float) {
        val key = prefKeyBase("stick${s.prefKey}")
        val prevDx = layoutPrefs.getFloat(key + "_dx", 0f)
        val prevDy = layoutPrefs.getFloat(key + "_dy", 0f)
        layoutPrefs.edit().putFloat(key + "_dx", prevDx + dx).putFloat(key + "_dy", prevDy + dy).apply()
    }

    private fun adjustSelectedScale(delta: Float) {
        if (selectedButton != null) {
            val key = prefKeyBase("btn${selectedButton!!.id}")
            val scale = clampScale(layoutPrefs.getFloat(key + "_scale", 1f) + delta)
            layoutPrefs.edit().putFloat(key + "_scale", scale).apply()
        } else if (selectedStick != null) {
            val key = prefKeyBase("stick${selectedStick!!.prefKey}")
            val scale = clampScale(layoutPrefs.getFloat(key + "_scale", 1f) + delta)
            layoutPrefs.edit().putFloat(key + "_scale", scale).apply()
        } else {
            return
        }
        layoutControls()
        invalidate()
    }

    private fun clampScale(scale: Float): Float {
        return max(MIN_SCALE, min(MAX_SCALE, scale))
    }

    private fun resetCurrentContextLayout() {
        val editor = layoutPrefs.edit()
        val prefix = "${currentContext}_"
        for (k in layoutPrefs.all.keys) {
            if (k.startsWith(prefix)) editor.remove(k)
        }
        editor.apply()
        selectedButton = null
        selectedStick = null
        layoutControls()
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        if (leftStick.visible) drawStick(canvas, leftStick)
        if (rightStick.visible) drawStick(canvas, rightStick)

        for (btn in buttons) {
            if (!btn.visible) continue

            if (btn.icon != null) {
                drawIconButton(canvas, btn)
            } else {
                // No icon art exists for these (CROUCH, LOOK BEHIND, SIDE
                // MISSION, the D-Pad arrows, L2/R2...), so they fall back to a
                // plain circle+label. 70/255 alpha made that fallback read
                // as a near-invisible ghost outline next to the fully-opaque
                // icon buttons -- easy to miss mid-gameplay, which is what
                // was actually behind reports of "the R3 button is missing"
                // (it was there, just impossible to see). Bumped closer to
                // the icon buttons' visual weight; drawIconButton()'s own
                // pressed-state circle uses 90, so 130/190 keeps the same
                // roughly 1.4x jump on press.
                fillPaint.alpha = if (btn.pressed) 190 else 130
                if (btn.roundedRect) {
                    canvas.drawRoundRect(btn.hitRect, 14f, 14f, fillPaint)
                    canvas.drawRoundRect(btn.hitRect, 14f, 14f, strokePaint)
                } else {
                    val r = btn.hitRect.width() / 2f
                    canvas.drawCircle(btn.hitRect.centerX(), btn.hitRect.centerY(), r, fillPaint)
                    canvas.drawCircle(btn.hitRect.centerX(), btn.hitRect.centerY(), r, strokePaint)
                }
                val maxWidth = (if (btn.roundedRect) btn.hitRect.width() else btn.hitRect.width() * 0.82f) - 8f
                drawFittedLabel(canvas, btn.label, btn.hitRect.centerX(), btn.hitRect.centerY(), maxWidth, baseLabelSize)
            }

            if (editMode && btn === selectedButton) {
                drawSelectionRing(
                    canvas, btn.hitRect.centerX(), btn.hitRect.centerY(),
                    btn.hitRect.width() / 2f + 10f
                )
            }
        }

        if (editMode) {
            if (leftStick.visible && selectedStick === leftStick)
                drawSelectionRing(canvas, leftStick.center.x, leftStick.center.y, leftStick.baseRadius + 12f)
            if (rightStick.visible && selectedStick === rightStick)
                drawSelectionRing(canvas, rightStick.center.x, rightStick.center.y, rightStick.baseRadius + 12f)
        }

        drawEditToolbar(canvas)
        drawRenderScalePanel(canvas)
    }

    private fun drawRenderScalePanel(canvas: Canvas) {
        if (!RENDER_SCALE_UI_ENABLED) return
        fillPaint.alpha = if (showRenderScalePanel) 160 else 90
        canvas.drawRoundRect(renderScaleBadgeRect, 10f, 10f, fillPaint)
        canvas.drawRoundRect(renderScaleBadgeRect, 10f, 10f, strokePaint)
        drawFittedLabel(canvas, "$renderScalePercent%", renderScaleBadgeRect.centerX(), renderScaleBadgeRect.centerY(),
            renderScaleBadgeRect.width() - 6f, baseLabelSize * 0.7f)

        if (!showRenderScalePanel) return

        fillPaint.alpha = 140
        canvas.drawRoundRect(renderScaleCloseRect, 10f, 10f, fillPaint)
        canvas.drawRoundRect(renderScaleCloseRect, 10f, 10f, strokePaint)
        drawFittedLabel(canvas, "✕", renderScaleCloseRect.centerX(), renderScaleCloseRect.centerY(),
            renderScaleCloseRect.width() - 6f, baseLabelSize * 0.7f)

        fillPaint.alpha = if (renderScalePercent < RENDER_SCALE_MAX) 140 else 60
        canvas.drawRoundRect(renderScalePlusRect, 10f, 10f, fillPaint)
        canvas.drawRoundRect(renderScalePlusRect, 10f, 10f, strokePaint)
        drawFittedLabel(canvas, "+", renderScalePlusRect.centerX(), renderScalePlusRect.centerY(),
            renderScalePlusRect.width() - 6f, baseLabelSize * 0.7f)

        fillPaint.alpha = if (renderScalePercent > RENDER_SCALE_MIN) 140 else 60
        canvas.drawRoundRect(renderScaleMinusRect, 10f, 10f, fillPaint)
        canvas.drawRoundRect(renderScaleMinusRect, 10f, 10f, strokePaint)
        drawFittedLabel(canvas, "-", renderScaleMinusRect.centerX(), renderScaleMinusRect.centerY(),
            renderScaleMinusRect.width() - 6f, baseLabelSize * 0.7f)
    }

    // Reused every frame instead of allocated per button, same as the paints above.
    private val iconSrcRect = Rect()
    private val iconDstRect = RectF()
    private val iconPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)

    /**
     * Custom-art buttons (see icRun etc.) are complete button graphics with
     * their own circular bezel baked in, so this draws the bitmap in place
     * of the usual fillPaint circle + strokePaint ring + text label -- not
     * on top of them.
     */
    private fun drawIconButton(canvas: Canvas, btn: Button) {
        val icon = btn.icon ?: return
        val r = btn.hitRect
        // The art is a complete round button, so it's always drawn as a
        // square -- sized to the hit area's smaller dimension, a hair over
        // so the art's own ring lines up with where a thumb actually expects
        // the edge to be -- never stretched to a non-square hitRect's own
        // aspect ratio (e.g. GAS/BRAKE's pedal rects), which would squash it.
        val size = min(r.width(), r.height()) * 1.08f
        val cx = r.centerX()
        val cy = r.centerY()
        iconDstRect.set(cx - size / 2f, cy - size / 2f, cx + size / 2f, cy + size / 2f)
        iconSrcRect.set(0, 0, icon.width, icon.height)
        canvas.drawBitmap(icon, iconSrcRect, iconDstRect, iconPaint)

        if (btn.pressed) {
            fillPaint.alpha = 90
            val cr = max(iconDstRect.width(), iconDstRect.height()) / 2f
            canvas.drawCircle(iconDstRect.centerX(), iconDstRect.centerY(), cr, fillPaint)
        }
    }

    private fun drawSelectionRing(canvas: Canvas, cx: Float, cy: Float, radius: Float) {
        val prevColor = strokePaint.color
        val prevWidth = strokePaint.strokeWidth
        strokePaint.color = Color.YELLOW
        strokePaint.strokeWidth = 5f
        canvas.drawCircle(cx, cy, radius, strokePaint)
        strokePaint.color = prevColor
        strokePaint.strokeWidth = prevWidth
    }

    private fun drawEditToolbar(canvas: Canvas) {
        fillPaint.alpha = if (editMode) 160 else 90
        canvas.drawRoundRect(editToggleRect, 10f, 10f, fillPaint)
        canvas.drawRoundRect(editToggleRect, 10f, 10f, strokePaint)
        drawFittedLabel(canvas, if (editMode) "DONE" else "⚙", editToggleRect.centerX(), editToggleRect.centerY(),
            editToggleRect.width() - 8f, baseLabelSize * 0.8f)

        if (!editMode) return

        val hasSelection = selectedButton != null || selectedStick != null
        fillPaint.alpha = if (hasSelection) 140 else 60
        canvas.drawRoundRect(shrinkRect, 10f, 10f, fillPaint)
        canvas.drawRoundRect(shrinkRect, 10f, 10f, strokePaint)
        drawFittedLabel(canvas, "-", shrinkRect.centerX(), shrinkRect.centerY(), shrinkRect.width() - 8f, baseLabelSize)

        canvas.drawRoundRect(growRect, 10f, 10f, fillPaint)
        canvas.drawRoundRect(growRect, 10f, 10f, strokePaint)
        drawFittedLabel(canvas, "+", growRect.centerX(), growRect.centerY(), growRect.width() - 8f, baseLabelSize)

        fillPaint.alpha = 110
        canvas.drawRoundRect(resetRect, 10f, 10f, fillPaint)
        canvas.drawRoundRect(resetRect, 10f, 10f, strokePaint)
        drawFittedLabel(canvas, "RESET", resetRect.centerX(), resetRect.centerY(), resetRect.width() - 8f, baseLabelSize * 0.8f)
    }

    /**
     * Draws (possibly multi-line, via "\n") text centered at (cx, cy), shrinking
     * the font until every line fits within maxWidth -- long words like
     * "SHOOT" or "HANDBRAKE" would otherwise spill out of a small button and
     * overlap its neighbors.
     */
    private fun drawFittedLabel(canvas: Canvas, label: String, cx: Float, cy: Float, maxWidth: Float, startSize: Float) {
        val lines = label.split("\n")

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

        labelPaint.textSize = startSize // restore for the next button
    }

    private fun drawStick(canvas: Canvas, s: Stick) {
        val active = s.pointerId != -1
        // A look pad's base "appears" where the drag started while active,
        // instead of always sitting at its resting spot -- that resting
        // circle is just a hint of where to put your thumb.
        val base = if (s.isLookPad && active) s.dragOrigin else s.center

        fillPaint.alpha = 50
        canvas.drawCircle(base.x, base.y, s.baseRadius, fillPaint)
        canvas.drawCircle(base.x, base.y, s.baseRadius, strokePaint)
        fillPaint.alpha = if (active) 150 else 90
        canvas.drawCircle(s.knob.x, s.knob.y, s.knobRadius, fillPaint)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val action = event.actionMasked
        val index = event.actionIndex
        val pointerId = event.getPointerId(index)

        when (action) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN ->
                handleDown(pointerId, event.getX(index), event.getY(index))

            MotionEvent.ACTION_MOVE ->
                for (i in 0 until event.pointerCount) {
                    handleMove(event.getPointerId(i), event.getX(i), event.getY(i))
                }

            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_CANCEL ->
                handleUp(pointerId)
        }

        invalidate()
        return true
    }

    private fun setRenderScalePercent(percent: Int) {
        val clamped = percent.coerceIn(RENDER_SCALE_MIN, RENDER_SCALE_MAX)
        if (clamped == renderScalePercent) return
        renderScalePercent = clamped
        layoutPrefs.edit().putInt(PREF_RENDER_SCALE, renderScalePercent).apply()
        try {
            nativeSetRenderScale(renderScalePercent)
        } catch (ignored: UnsatisfiedLinkError) {
        }
    }

    private fun handleDown(pointerId: Int, x: Float, y: Float) {
        if (RENDER_SCALE_UI_ENABLED && renderScaleBadgeRect.contains(x, y)) {
            showRenderScalePanel = !showRenderScalePanel
            layoutControls()
            return
        }
        if (RENDER_SCALE_UI_ENABLED && showRenderScalePanel) {
            if (renderScaleCloseRect.contains(x, y)) {
                showRenderScalePanel = false
                layoutControls()
                return
            }
            if (renderScalePlusRect.contains(x, y)) {
                setRenderScalePercent(renderScalePercent + RENDER_SCALE_STEP)
                return
            }
            if (renderScaleMinusRect.contains(x, y)) {
                setRenderScalePercent(renderScalePercent - RENDER_SCALE_STEP)
                return
            }
        }

        if (editToggleRect.contains(x, y)) {
            editMode = !editMode
            releaseAllInput()
            if (!editMode) {
                selectedButton = null
                selectedStick = null
            }
            layoutControls()
            return
        }

        if (editMode) {
            if (shrinkRect.contains(x, y)) {
                adjustSelectedScale(-0.1f)
                return
            }
            if (growRect.contains(x, y)) {
                adjustSelectedScale(0.1f)
                return
            }
            if (resetRect.contains(x, y)) {
                resetCurrentContextLayout()
                return
            }
            for (btn in buttons) {
                if (btn.visible && btn.hitRect.contains(x, y)) {
                    selectedButton = btn
                    selectedStick = null
                    editDragPointerId = pointerId
                    dragLastX = x
                    dragLastY = y
                    return
                }
            }
            if (leftStick.visible && within(leftStick, x, y)) {
                selectedStick = leftStick
                selectedButton = null
                editDragPointerId = pointerId
                dragLastX = x
                dragLastY = y
                return
            }
            if (rightStick.visible && within(rightStick, x, y)) {
                selectedStick = rightStick
                selectedButton = null
                editDragPointerId = pointerId
                dragLastX = x
                dragLastY = y
                return
            }
            // Tapped empty space in edit mode -- don't fall through to normal
            // gameplay press/menu-mouse handling below.
            return
        }

        // Buttons win ties: a stick's "easy to grab" radius is deliberately
        // bigger than its drawn circle and can reach into a nearby button's
        // hitRect, but landing an exact tap inside a button should always
        // hit that button, not the stick behind it.
        for (btn in buttons) {
            if (btn.visible && btn.pointerId == -1 && btn.hitRect.contains(x, y)) {
                btn.pointerId = pointerId
                setPressed(btn, true)
                if (currentContext == CONTEXT_CUTSCENE && btn.id == BTN_CROSS) {
                    // Skip is a one-shot action -- call it directly instead of
                    // relying on a synthesized Cross press making it through
                    // CPad's edge detection on the right frame (see
                    // TouchControls.cpp for why that was unreliable).
                    nativeSkipCutscene()
                }
                return
            }
        }
        if (leftStick.visible && leftStick.pointerId == -1 && within(leftStick, x, y)) {
            leftStick.pointerId = pointerId
            updateStick(leftStick, x, y)
            return
        }
        if (rightStick.visible && rightStick.pointerId == -1 && within(rightStick, x, y)) {
            rightStick.pointerId = pointerId
            if (rightStick.isLookPad) {
                beginLookPad(rightStick, x, y)
            } else {
                updateStick(rightStick, x, y)
            }
            return
        }
        if (currentContext == CONTEXT_MENU && menuMousePointerId == -1) {
            menuMousePointerId = pointerId
            nativeSetMenuMouse(x, y, true)
        }
    }

    private fun handleMove(pointerId: Int, x: Float, y: Float) {
        if (editDragPointerId == pointerId) {
            val dx = x - dragLastX
            val dy = y - dragLastY
            dragLastX = x
            dragLastY = y
            if (selectedButton != null) {
                selectedButton!!.hitRect.offset(dx, dy)
                saveButtonOffset(selectedButton!!, dx, dy)
            } else if (selectedStick != null) {
                selectedStick!!.center.offset(dx, dy)
                selectedStick!!.knob.set(selectedStick!!.center.x, selectedStick!!.center.y)
                saveStickOffset(selectedStick!!, dx, dy)
            }
            return
        }
        if (leftStick.pointerId == pointerId) {
            updateStick(leftStick, x, y)
        } else if (rightStick.pointerId == pointerId) {
            updateStick(rightStick, x, y)
        } else if (menuMousePointerId == pointerId) {
            nativeSetMenuMouse(x, y, true)
        }
    }

    private fun handleUp(pointerId: Int) {
        if (editDragPointerId == pointerId) {
            editDragPointerId = -1
            return
        }
        if (leftStick.pointerId == pointerId) {
            leftStick.pointerId = -1
            leftStick.knob.set(leftStick.center.x, leftStick.center.y)
            nativeSetStick(STICK_LEFT, 0f, 0f)
        }
        if (rightStick.pointerId == pointerId) {
            rightStick.pointerId = -1
            rightStick.knob.set(rightStick.center.x, rightStick.center.y)
            nativeSetStick(STICK_RIGHT, 0f, 0f)
        }
        for (btn in buttons) {
            if (btn.pointerId == pointerId) {
                btn.pointerId = -1
                setPressed(btn, false)
            }
        }
        if (menuMousePointerId == pointerId) {
            menuMousePointerId = -1
            nativeSetMenuMouse(0f, 0f, false)
        }
    }

    /** Called on a context switch so nothing is left "stuck" pressed from the old layout. */
    private fun releaseAllInput() {
        if (leftStick.pointerId != -1) {
            leftStick.pointerId = -1
            leftStick.knob.set(leftStick.center.x, leftStick.center.y)
            nativeSetStick(STICK_LEFT, 0f, 0f)
        }
        if (rightStick.pointerId != -1) {
            rightStick.pointerId = -1
            rightStick.knob.set(rightStick.center.x, rightStick.center.y)
            nativeSetStick(STICK_RIGHT, 0f, 0f)
        }
        for (btn in buttons) {
            if (btn.pointerId != -1 || btn.pressed) {
                btn.pointerId = -1
                setPressed(btn, false)
            }
        }
        if (menuMousePointerId != -1) {
            menuMousePointerId = -1
            nativeSetMenuMouse(0f, 0f, false)
        }
    }

    private fun setPressed(btn: Button, pressed: Boolean) {
        btn.pressed = pressed
        nativeSetButton(btn.id, pressed)
    }

    private fun within(s: Stick, x: Float, y: Float): Boolean {
        if (s.isLookPad) {
            return s.grabZone.contains(x, y)
        }
        val dx = x - s.center.x
        val dy = y - s.center.y
        val r = s.baseRadius * 1.25f // generous, but buttons above now win ties anyway (see handleDown)
        return dx * dx + dy * dy <= r * r
    }

    /** Look pads only: called once, on touch-down, to spawn the floating stick at the touch point. */
    private fun beginLookPad(s: Stick, x: Float, y: Float) {
        s.dragOrigin.set(x, y)
        s.knob.set(x, y)
        nativeSetStick(s.id, 0f, 0f)
    }

    private fun updateStick(s: Stick, x: Float, y: Float) {
        val origin = if (s.isLookPad) s.dragOrigin else s.center
        var dx = x - origin.x
        var dy = y - origin.y
        val dist = sqrt(dx * dx + dy * dy)
        val max = s.baseRadius

        if (dist > max) {
            dx = dx / dist * max
            dy = dy / dist * max
        }

        s.knob.set(origin.x + dx, origin.y + dy)
        nativeSetStick(s.id, dx / max, dy / max)
    }
}
