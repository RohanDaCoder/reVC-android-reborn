//! The C ABI of revc-util (`rust/include/revc_util.h`).
//!
//! Every entry is infallible plain data in / data out; the functions
//! cannot panic (checked arithmetic and indexing only), so unlike the
//! loader's entry points no panic fence is needed. Raw pointers are
//! validated for null and given neutral values instead.

use std::os::raw::{c_char, c_int};

use crate::curves;
use crate::date::{self, RevcDate};
use crate::pedroutes;

/// Reads a `&[f32; 3]` from C or writes zeros when null.
///
/// # Safety
/// `p` must be null or point at three initialized `float`s.
unsafe fn vec3_in(p: *const f32) -> [f32; 3] {
    if p.is_null() {
        [0.0; 3]
    } else {
        // SAFETY: caller guarantees three initialized floats.
        [unsafe { *p }, unsafe { *p.add(1) }, unsafe { *p.add(2) }]
    }
}

/// Writes a `[f32; 3]` out to C when the pointer is non-null.
///
/// # Safety
/// `p` must be null or point at three writable `float`s.
unsafe fn vec3_out(p: *mut f32, v: [f32; 3]) {
    if !p.is_null() {
        // SAFETY: caller guarantees three writable floats.
        unsafe {
            *p = v[0];
            *p.add(1) = v[1];
            *p.add(2) = v[2];
        }
    }
}

/// `CDate::operator>` / `<` / `==` in one call: -1, 0 or 1.
///
/// # Safety
/// `a` and `b` must be null or valid `RevcDate`s (a C++ `CDate`).
#[no_mangle]
pub unsafe extern "C" fn revc_rs_date_cmp(a: *const RevcDate, b: *const RevcDate) -> c_int {
    if a.is_null() || b.is_null() {
        return 0;
    }
    // SAFETY: checked non-null above.
    match date::cmp(unsafe { &*a }, unsafe { &*b }) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// `CCurves::CalcSpeedScaleFactor`.
///
/// # Safety
/// `p1`/`p2` must be null or point at three initialized `float`s.
#[no_mangle]
pub unsafe extern "C" fn revc_rs_curve_speed_scale(
    p1: *const f32,
    p2: *const f32,
    dir1_x: f32,
    dir1_y: f32,
    dir2_x: f32,
    dir2_y: f32,
) -> f32 {
    // SAFETY: vec3_in validates each pointer for null.
    let (p1, p2) = unsafe { (vec3_in(p1), vec3_in(p2)) };
    curves::speed_scale_factor(&p1, &p2, dir1_x, dir1_y, dir2_x, dir2_y)
}

/// `CCurves::CalcCurvePoint`. `fix_bugs` is nonzero when the engine was
/// built with `FIX_BUGS`.
///
/// # Safety
/// Every pointer must be null or point at three valid `float`s;
/// `out_pos`/`out_dir` must be writable.
#[no_mangle]
pub unsafe extern "C" fn revc_rs_curve_point(
    pos1: *const f32,
    pos2: *const f32,
    dir1: *const f32,
    dir2: *const f32,
    between: f32,
    time_on_curve: c_int,
    fix_bugs: c_char,
    out_pos: *mut f32,
    out_dir: *mut f32,
) {
    // SAFETY: vec3_in validates each pointer for null.
    let (pos1, pos2, dir1, dir2) =
        unsafe { (vec3_in(pos1), vec3_in(pos2), vec3_in(dir1), vec3_in(dir2)) };
    let mut pos_out = [0.0f32; 3];
    let mut dir_out = [0.0f32; 3];
    curves::curve_point(
        &pos1,
        &pos2,
        &dir1,
        &dir2,
        between,
        time_on_curve,
        fix_bugs != 0,
        &mut pos_out,
        &mut dir_out,
    );
    // SAFETY: vec3_out validates the pointers.
    unsafe {
        vec3_out(out_pos, pos_out);
        vec3_out(out_dir, dir_out);
    }
}

/// `CRouteNode::Initialise`.
#[no_mangle]
pub extern "C" fn revc_rs_routes_initialise() {
    pedroutes::initialise();
}

/// `CRouteNode::GetRouteThisPointIsOn`.
#[no_mangle]
pub extern "C" fn revc_rs_routes_get_route_this_point_is_on(point: i16) -> i16 {
    pedroutes::get_route_this_point_is_on(point)
}

/// `CRouteNode::GetRouteStart`.
#[no_mangle]
pub extern "C" fn revc_rs_routes_get_route_start(route: i16) -> i16 {
    pedroutes::get_route_start(route)
}

/// `CRouteNode::GetPointPosition`, written into `out_pos`.
///
/// # Safety
/// `out_pos` must be null or point at three writable `float`s.
#[no_mangle]
pub unsafe extern "C" fn revc_rs_routes_get_point_position(point: i16, out_pos: *mut f32) {
    // SAFETY: vec3_out validates the pointer.
    unsafe { vec3_out(out_pos, pedroutes::get_point_position(point)) };
}

/// `CRouteNode::AddRoutePoint`. (`FIX_BUGS` only guarded a table-full
/// overflow; the Rust side always returns.)
///
/// # Safety
/// `pos` must be null or point at three initialized `float`s.
#[no_mangle]
pub unsafe extern "C" fn revc_rs_routes_add_route_point(route: i16, pos: *const f32) {
    // SAFETY: vec3_in validates the pointer.
    let pos = unsafe { vec3_in(pos) };
    pedroutes::add_route_point(route, pos);
}

/// `CRouteNode::RemoveRoute` (the `FIX_BUGS` shift semantics).
#[no_mangle]
pub extern "C" fn revc_rs_routes_remove_route(route: i16) {
    pedroutes::remove_route(route);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_cmp_through_the_abi() {
        let a = RevcDate {
            second: 0,
            minute: 0,
            hour: 0,
            day: 0,
            month: 0,
            year: 1992,
        };
        let mut b = a;
        b.month = 1;
        let cmp = |a: &RevcDate, b: &RevcDate| -> c_int {
            // SAFETY: both references point at valid values.
            unsafe { revc_rs_date_cmp(a, b) }
        };
        assert_eq!(cmp(&a, &b), -1);
        assert_eq!(cmp(&b, &a), 1);
        assert_eq!(cmp(&a, &a), 0);
        // Null inputs degrade to equal instead of UB.
        let cmp_null = |b: &RevcDate| -> c_int {
            // SAFETY: null is explicitly handled inside.
            unsafe { revc_rs_date_cmp(std::ptr::null(), b) }
        };
        assert_eq!(cmp_null(&b), 0);
    }

    #[test]
    fn curves_through_the_abi() {
        let p1 = [0.0f32, 0.0, 0.0];
        let p2 = [100.0f32, 0.0, 0.0];
        let d1 = [1.0f32, 0.0, 0.0];
        let d2 = [1.0f32, 0.0, 0.0];
        // SAFETY: all pointers point at valid float triples.
        let scale =
            unsafe { revc_rs_curve_speed_scale(p1.as_ptr(), p2.as_ptr(), 1.0, 0.0, 1.0, 0.0) };
        assert_eq!(scale, 100.0);
        let mut pos = [0.0f32; 3];
        let mut dir = [0.0f32; 3];
        // SAFETY: valid input triples and writable output triples.
        unsafe {
            revc_rs_curve_point(
                p1.as_ptr(),
                p2.as_ptr(),
                d1.as_ptr(),
                d2.as_ptr(),
                0.5,
                10_000,
                1,
                pos.as_mut_ptr(),
                dir.as_mut_ptr(),
            );
        }
        assert!((pos[0] - 50.0).abs() < 1e-4);
        // The out "direction" is a speed: 100m over 10s = 10 m/s.
        assert!((dir[0] - 10.0).abs() < 1e-4);
    }

    #[test]
    fn routes_through_the_abi() {
        revc_rs_routes_initialise();
        let pos = [1.0f32, 2.0, 3.0];
        // SAFETY: pos points at a valid float triple.
        unsafe { revc_rs_routes_add_route_point(7, pos.as_ptr()) };
        assert_eq!(revc_rs_routes_get_route_start(7), 0);
        let mut out = [0.0f32; 3];
        // SAFETY: out points at a writable float triple.
        unsafe { revc_rs_routes_get_point_position(0, out.as_mut_ptr()) };
        assert_eq!(out, [1.0, 2.0, 3.0]);
        revc_rs_routes_remove_route(7);
        assert_eq!(revc_rs_routes_get_route_start(7), -1);
    }
}
