//! The C ABI of revc-touch (`rust/include/revc_touch.h`).
//!
//! House style of the revc-util crate: plain data in / plain data out, no
//! panics at the boundary (the only `expect` is lock poisoning, which
//! means the process already panicked inside the engine). State lives in
//! one `Mutex<Touch>` behind a `OnceLock`; `revc_touch_init` replaces its
//! contents, so an activity relaunch re-initializes cleanly.
//!
//! Thread model: the Kotlin UI thread pushes pointer events and pulls
//! frames; the engine thread pushes the context and reads the pad once
//! per frame. The mutex makes every operation atomic; all functions are
//! cheap (no allocation except the frame vector).

use std::ffi::CStr;
use std::os::raw::{c_char, c_int, c_uint};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::frame::Drawable;
use crate::layout::Context;
use crate::{PadState, Touch, MAX_DRAWABLES};

static TOUCH: OnceLock<Mutex<Touch>> = OnceLock::new();

fn touch() -> MutexGuard<'static, Touch> {
    let lock = TOUCH.get_or_init(|| Mutex::new(Touch::new(None, false)));
    lock.lock()
        .expect("touch state lock poisoned: the engine already panicked while holding it")
}

/// Reads the pad context index the engine pushes. Out-of-range values
/// read as on foot, like the old `nativeGetGameContext()` callers.
fn context_from(index: c_int) -> Context {
    Context::from_index(u8::try_from(index.max(0)).unwrap_or(1))
}

/// Configures (or reconfigures, on an activity relaunch) the overlay:
/// loads `touchhud.ini` next to the game data and remembers the edition.
///
/// # Safety
/// `config_path` must be null or a valid C string that stays valid for
/// the call.
#[no_mangle]
pub unsafe extern "C" fn revc_touch_init(config_path: *const c_char, long_night: c_int) {
    let path = if config_path.is_null() {
        None
    } else {
        Some(PathBuf::from(
            // SAFETY: caller guarantees a valid NUL-terminated string.
            unsafe { CStr::from_ptr(config_path) }
                .to_string_lossy()
                .into_owned(),
        ))
    };
    *touch() = Touch::new(path.as_deref(), long_night != 0);
}

/// Screen size plus display-cutout insets, from the view's layout pass.
#[no_mangle]
pub extern "C" fn revc_touch_set_screen(
    width: f32,
    height: f32,
    safe_left: f32,
    safe_top: f32,
    safe_right: f32,
    safe_bottom: f32,
) {
    touch().set_screen(width, height, safe_left, safe_top, safe_right, safe_bottom);
}

/// The engine's game context for this frame (0 menu, 1 on foot,
/// 2 vehicle, 3 cutscene).
#[no_mangle]
pub extern "C" fn revc_touch_set_context(context: c_int) {
    touch().set_context(context_from(context));
}

/// Mask (or unmask) the overlay while a physical gamepad drives pad 0.
#[no_mangle]
pub extern "C" fn revc_touch_set_suppressed(suppressed: c_int) {
    touch().set_suppressed(suppressed != 0);
}

/// A finger landed at (x, y).
#[no_mangle]
pub extern "C" fn revc_touch_pointer_down(pointer_id: c_int, x: f32, y: f32) {
    touch().pointer_down(pointer_id, x, y);
}

/// A finger moved to (x, y).
#[no_mangle]
pub extern "C" fn revc_touch_pointer_move(pointer_id: c_int, x: f32, y: f32) {
    touch().pointer_move(pointer_id, x, y);
}

/// A finger lifted.
#[no_mangle]
pub extern "C" fn revc_touch_pointer_up(pointer_id: c_int) {
    touch().pointer_up(pointer_id);
}

/// The system cancelled the gesture (focus loss etc.) - same semantics
/// as a lift for every role.
#[no_mangle]
pub extern "C" fn revc_touch_pointer_cancel(pointer_id: c_int) {
    touch().pointer_cancel(pointer_id);
}

/// Drops every finger and zeroes the pad (view detach, editor safety).
#[no_mangle]
pub extern "C" fn revc_touch_release_all() {
    touch().release_all();
}

/// The change counter the Kotlin poller compares to decide whether to
/// redraw.
#[no_mangle]
pub extern "C" fn revc_touch_generation() -> c_uint {
    touch().generation()
}

/// Writes the drawables of the current frame into `out`, at most
/// `capacity` of them, and returns how many were written. The buffer the
/// C side passes is always `REVC_TOUCH_MAX_DRAWABLES` large.
///
/// # Safety
/// `out` must be null or valid for `capacity` written `RevcTouchDrawable`s.
#[no_mangle]
pub unsafe extern "C" fn revc_touch_frame_write(out: *mut Drawable, capacity: c_uint) -> c_uint {
    if out.is_null() {
        return 0;
    }
    let frame = touch().frame();
    let n = frame.len().min(capacity as usize).min(MAX_DRAWABLES);
    // SAFETY: caller guarantees `capacity` writable drawables at `out`.
    unsafe {
        std::ptr::copy_nonoverlapping(frame.as_ptr(), out, n);
    }
    n as c_uint
}

/// Reads the virtual gamepad state for this frame and consumes the
/// one-shot cutscene skip request it may carry.
///
/// # Safety
/// `out` must be null or point at a writable `RevcTouchPadState`.
#[no_mangle]
pub unsafe extern "C" fn revc_touch_read_pad(out: *mut PadState) {
    if out.is_null() {
        return;
    }
    // SAFETY: caller guarantees a valid PadState at `out`.
    unsafe { *out = touch().read_pad() };
}

#[cfg(test)]
mod tests {
    // The whole suite is one test function on purpose: the FFI state is a
    // process-wide static and cargo runs test functions in parallel, so
    // separate tests would race on it. The scenarios run in sequence.

    use super::*;
    use crate::frame::Kind;

    fn temp_ini() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("revc-touch-ffi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("touchhud.ini")
    }

    #[test]
    fn the_c_abi_round_trip() {
        let ini = temp_ini();
        let path = std::ffi::CString::new(ini.to_string_lossy().as_bytes()).unwrap();

        // Scenario 1: configure, then reconfigure (an activity relaunch).
        // SAFETY: path is a valid C string for the call.
        unsafe { revc_touch_init(path.as_ptr(), 0) };
        revc_touch_set_screen(1280.0, 720.0, 10.0, 0.0, 0.0, 20.0);
        revc_touch_set_context(2);
        let mut pad = PadState::default();
        // SAFETY: valid out pointer.
        unsafe { revc_touch_read_pad(&mut pad) };
        assert_eq!(pad, PadState::default());
        // Re-init is clean: nothing leaks from the previous instance.
        // SAFETY: same valid path.
        unsafe { revc_touch_init(path.as_ptr(), 0) };
        revc_touch_set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);

        // Scenario 2: a full-screen look drag, then release.
        revc_touch_set_context(1);
        revc_touch_pointer_down(0, 900.0, 100.0);
        revc_touch_pointer_move(0, 900.0 + 108.0, 100.0); // one base radius = full deflection
                                                          // SAFETY: valid out pointer.
        unsafe { revc_touch_read_pad(&mut pad) };
        assert!((pad.right_x - 1.0).abs() < 1e-4, "right_x {}", pad.right_x);
        revc_touch_pointer_up(0);
        // SAFETY: valid out pointer.
        unsafe { revc_touch_read_pad(&mut pad) };
        assert_eq!(pad.right_x, 0.0);

        // Scenario 3: the cutscene skip arrives as a consumed one-shot.
        revc_touch_set_context(3);
        revc_touch_pointer_down(0, 1150.0, 660.0);
        // SAFETY: valid out pointer.
        unsafe { revc_touch_read_pad(&mut pad) };
        assert_eq!(pad.skip_cutscene, 1);
        // SAFETY: valid out pointer.
        unsafe { revc_touch_read_pad(&mut pad) };
        assert_eq!(pad.skip_cutscene, 0);
        revc_touch_pointer_up(0);

        // Scenario 4: frames, generation, clamping, null tolerance.
        let before = revc_touch_generation();
        revc_touch_set_context(1);
        assert!(revc_touch_generation() >= before.wrapping_add(1));

        let mut buffer = [Drawable {
            kind: u32::MAX,
            id: 0,
            label: 0,
            icon: 0,
            pressed: 0,
            dim: 0,
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            alpha: 0.0,
        }; MAX_DRAWABLES];
        // SAFETY: buffer holds MAX_DRAWABLES valid drawables.
        let n = unsafe { revc_touch_frame_write(buffer.as_mut_ptr(), MAX_DRAWABLES as c_uint) };
        assert!(n > 0);
        assert!(n as usize <= MAX_DRAWABLES);
        assert_eq!(buffer[0].kind, Kind::StickBase.as_value());
        // SAFETY: one valid drawable slot.
        let one = unsafe { revc_touch_frame_write(buffer.as_mut_ptr(), 1) };
        assert_eq!(one, 1);

        // Null pointers degrade to no-ops.
        // SAFETY: null is explicitly handled inside.
        let zero = unsafe { revc_touch_frame_write(std::ptr::null_mut(), 10) };
        assert_eq!(zero, 0);
        // SAFETY: null is explicitly handled inside.
        unsafe { revc_touch_read_pad(std::ptr::null_mut()) };
        // SAFETY: null is explicitly handled inside.
        unsafe { revc_touch_init(std::ptr::null(), 0) };
    }
}
