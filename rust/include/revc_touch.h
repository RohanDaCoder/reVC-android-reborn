/*
 * revc_touch.h - C ABI of the revc-touch crate (rust/crates/revc-touch).
 *
 * The touch overlay runtime: virtual gamepad state, the full-screen
 * camera look (the camera stick is gone - any finger on empty screen
 * steers the camera), and the HUD editor. Rust is the source of truth:
 * rust/crates/revc-touch/src/ffi.rs declares the matching #[no_mangle]
 * entry points, lib.rs/frame.rs the #[repr(C)] twins; any change here
 * must be mirrored there. Verify layouts with the probe pair:
 *
 *   gcc -I rust/include <probe.c> && cargo run -p revc-touch --example layout_probe
 *
 * Threading: the Kotlin UI thread pushes pointer events and pulls frames;
 * the engine thread pushes the context and reads the pad once per frame.
 */
#ifndef REVC_TOUCH_H
#define REVC_TOUCH_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* == Layout-verified structs ========================================= */

/* The virtual gamepad state the engine reads once per frame. Twin of
 * revc_touch::PadState. Buttons are uint8_t booleans; axes are -1..1 with
 * +y pointing down the screen, the same convention the old
 * TouchControls.h used. */
typedef struct RevcTouchPadState {
	float leftX, leftY;          /* movement stick */
	float rightX, rightY;        /* full-screen camera look */
	uint8_t circle;               /* fire */
	uint8_t cross;               /* accelerate / sprint / skip */
	uint8_t square;               /* brake / jump */
	uint8_t triangle;            /* enter / exit vehicle */
	uint8_t leftShoulder1;       /* L1 */
	uint8_t rightShoulder1;      /* R1 */
	uint8_t leftShoulder2;       /* L2 */
	uint8_t rightShoulder2;      /* R2 */
	uint8_t select;              /* camera view */
	uint8_t start;               /* pause */
	uint8_t leftStickClick;      /* L3 */
	uint8_t rightStickClick;     /* R3 */
	uint8_t dpadUp;
	uint8_t dpadDown;
	uint8_t dpadLeft;
	uint8_t dpadRight;
	float menuMouseX, menuMouseY; /* frontend hover while a menu is up */
	uint8_t menuMouseDown;        /* frontend click held */
	uint8_t skipCutscene;         /* one-shot request; each read consumes it */
} RevcTouchPadState;

/* One thing to draw, in frame order (back to front). Twin of
 * revc_touch::frame::Drawable. x/y is the center, w/h the bounding box
 * (a circle's diameter), alpha the per-control opacity multiplier the
 * HUD editor stores. */
typedef struct RevcTouchDrawable {
	uint32_t kind;    /* RevcTouchKind */
	uint32_t id;       /* control id (button 0..15, stick 16, toolbar >= 100) */
	uint32_t label;    /* RevcTouchLabel */
	uint32_t icon;     /* RevcTouchIcon, 0 = plain */
	uint32_t pressed;  /* held down */
	uint32_t dim;      /* toolbar item inactive */
	float x, y;
	float w, h;
	float alpha;       /* 0.2..1 opacity multiplier */
} RevcTouchDrawable;

/* Hard cap on drawables in one frame; matches
 * revc_touch::MAX_DRAWABLES. C-side buffers use this. */
#define REVC_TOUCH_MAX_DRAWABLES 40

/* Drawable kinds (revc_touch::frame::Kind). */
enum {
	REVC_TOUCH_CIRCLE_BUTTON = 0,
	REVC_TOUCH_RECT_BUTTON = 1,
	REVC_TOUCH_STICK_BASE = 2,
	REVC_TOUCH_STICK_KNOB = 3,
	REVC_TOUCH_TOOLBAR_BUTTON = 4,
	REVC_TOUCH_SELECTION_RING = 5,
};

/* Label ids (revc_touch::frame::Label). The strings live in the Kotlin
 * launcher; these numbers are the wire contract. */
enum {
	REVC_TOUCH_LBL_NONE = 0,
	REVC_TOUCH_LBL_OK = 1,
	REVC_TOUCH_LBL_BACK = 2,
	REVC_TOUCH_LBL_RUN = 3,
	REVC_TOUCH_LBL_JUMP = 4,
	REVC_TOUCH_LBL_SHOOT = 5,
	REVC_TOUCH_LBL_ENTER = 6,
	REVC_TOUCH_LBL_EXIT = 7,
	REVC_TOUCH_LBL_GAS = 8,
	REVC_TOUCH_LBL_BRAKE = 9,
	REVC_TOUCH_LBL_PHONE = 10,
	REVC_TOUCH_LBL_AIM = 11,
	REVC_TOUCH_LBL_CAMERA = 12,
	REVC_TOUCH_LBL_CROUCH = 13,
	REVC_TOUCH_LBL_LOOK_BEHIND = 14,
	REVC_TOUCH_LBL_SIDE_MISSION = 15,
	REVC_TOUCH_LBL_HORN = 16,
	REVC_TOUCH_LBL_RADIO = 17,
	REVC_TOUCH_LBL_HANDBRAKE = 18,
	REVC_TOUCH_LBL_SHOOT_LEFT = 19,
	REVC_TOUCH_LBL_SHOOT_RIGHT = 20,
	REVC_TOUCH_LBL_ARROW_UP = 21,
	REVC_TOUCH_LBL_ARROW_DOWN = 22,
	REVC_TOUCH_LBL_ARROW_LEFT = 23,
	REVC_TOUCH_LBL_ARROW_RIGHT = 24,
	REVC_TOUCH_LBL_PAUSE = 25,
	REVC_TOUCH_LBL_SKIP = 26,
	REVC_TOUCH_LBL_GEAR = 27,
	REVC_TOUCH_LBL_DONE = 28,
	REVC_TOUCH_LBL_MINUS = 29,
	REVC_TOUCH_LBL_PLUS = 30,
	REVC_TOUCH_LBL_ALPHA_DOWN = 31,
	REVC_TOUCH_LBL_ALPHA_UP = 32,
	REVC_TOUCH_LBL_GRID = 33,
	REVC_TOUCH_LBL_GRID_OFF = 34,
	REVC_TOUCH_LBL_RESET = 35,
	REVC_TOUCH_LBL_RESET_ALL = 36,
	REVC_TOUCH_LBL_SURE = 37,
	REVC_TOUCH_LBL_TAB_ON_FOOT = 38,
	REVC_TOUCH_LBL_TAB_VEHICLE = 39,
	REVC_TOUCH_LBL_TAB_MENU = 40,
};

/* Icon ids (revc_touch::frame::Icon), mapped to the launcher's
 * R.drawable.ic_* bitmaps. */
enum {
	REVC_TOUCH_ICON_NONE = 0,
	REVC_TOUCH_ICON_RUN = 1,
	REVC_TOUCH_ICON_JUMP = 2,
	REVC_TOUCH_ICON_SHOOT = 3,
	REVC_TOUCH_ICON_ENTER_VEHICLE = 4,
	REVC_TOUCH_ICON_EXIT_VEHICLE = 5,
	REVC_TOUCH_ICON_PHONE = 6,
	REVC_TOUCH_ICON_AIM = 7,
	REVC_TOUCH_ICON_CAMERA = 8,
	REVC_TOUCH_ICON_ACCELERATE = 9,
	REVC_TOUCH_ICON_BRAKE = 10,
	REVC_TOUCH_ICON_HANDBRAKE = 11,
	REVC_TOUCH_ICON_RADIO = 12,
	REVC_TOUCH_ICON_HORN = 13,
};

/* Toolbar ids (revc_touch::frame::toolbar): 100+, past every gamepad
 * control id, so a toolbar tap never shadows a button. */
enum {
	REVC_TOUCH_TB_GEAR = 100,
	REVC_TOUCH_TB_SHRINK = 101,
	REVC_TOUCH_TB_GROW = 102,
	REVC_TOUCH_TB_ALPHA_DOWN = 103,
	REVC_TOUCH_TB_ALPHA_UP = 104,
	REVC_TOUCH_TB_GRID = 105,
	REVC_TOUCH_TB_RESET = 106,
	REVC_TOUCH_TB_RESET_ALL = 107,
	REVC_TOUCH_TB_TAB_ON_FOOT = 110,
	REVC_TOUCH_TB_TAB_VEHICLE = 111,
	REVC_TOUCH_TB_TAB_MENU = 112,
};

/* == The ABI ========================================================= */

/* (Re)configures the overlay: loads <config_path>/touchhud.ini layout
 * edits and the Long Night edition flag. Call before anything else; an
 * activity relaunch may call it again. A null path disables
 * persistence. Idempotent, resets all input state. */
void revc_touch_init(const char *config_path, int32_t long_night_edition);

/* View size plus display-cutout safe insets, from the layout pass. */
void revc_touch_set_screen(float width, float height,
                           float safe_left, float safe_top,
                           float safe_right, float safe_bottom);

/* The engine's game context: 0 menu, 1 on foot, 2 vehicle, 3 cutscene.
 * Pushed once per frame by CaptureTouchPad(); a change releases all
 * held input. */
void revc_touch_set_context(int32_t context);

/* Mask the overlay while a physical gamepad drives pad 0 (the Kotlin
 * view is hidden then). Zeroes the pad output and closes the editor. */
void revc_touch_set_suppressed(int32_t suppressed);

/* Raw pointer events, in Android's coordinate space. */
void revc_touch_pointer_down(int32_t pointer_id, float x, float y);
void revc_touch_pointer_move(int32_t pointer_id, float x, float y);
void revc_touch_pointer_up(int32_t pointer_id);
void revc_touch_pointer_cancel(int32_t pointer_id);

/* Drops every finger and zeroes the pad (view detach). */
void revc_touch_release_all(void);

/* Monotonic change counter for the Kotlin redraw poll; wraps. */
uint32_t revc_touch_generation(void);

/* Writes at most `capacity` drawables of the current frame into `out`
 * and returns how many were written. `out` may be null (returns 0). */
uint32_t revc_touch_frame_write(RevcTouchDrawable *out, uint32_t capacity);

/* Reads the pad state for this frame; consumes the one-shot cutscene
 * skip request. `out` may be null (no-op). */
void revc_touch_read_pad(RevcTouchPadState *out);

#ifdef __cplusplus
}
#endif

#endif /* REVC_TOUCH_H */
