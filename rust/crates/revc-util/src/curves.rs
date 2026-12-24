//! Port of `src/control/Curves.cpp` - the car AI's path curve math.
//!
//! Pure functions, no engine state. `fix_bugs` mirrors the engine's
//! `FIX_BUGS` compile toggle (on by default in this fork): it only
//! changes two `<` vs `<=` comparisons inside the curve coefficient.
//! The float math is ported operation-for-operation, including the
//! original's `3.1415f` literal (not π).

/// `CCurves::CalcSpeedScaleFactor`.
///
/// # Panics
/// Never: plain `f32` arithmetic only.
pub fn speed_scale_factor(
    p1: &[f32; 3],
    p2: &[f32; 3],
    dir1_x: f32,
    dir1_y: f32,
    dir2_x: f32,
    dir2_y: f32,
) -> f32 {
    // CVector2D dir1(dir1X, dir1Y);
    let distance = magnitude2d(p1[0] - p2[0], p1[1] - p2[1]);
    let dp = dir1_x * dir2_x + dir1_y * dir2_y;
    if dp > 0.9 {
        distance + ((p1[0] * dir1_y - p1[1] * dir1_x) - (p2[0] * dir1_y - p2[1] * dir1_x)).abs()
    } else {
        ((1.0 - dp) * 0.25 + 1.0) * distance
    }
}

/// `CCurves::CalcCurvePoint`: writes the interpolated position and
/// direction into `out_pos` / `out_dir` (their z is set to zero, like the
/// original).
///
/// # Panics
/// Never: plain `f32` arithmetic only.
// The parameter count mirrors the C++ call the engine makes, and the
// 3.1415f below is the original's literal (not π) - keep both exactly.
#[expect(
    clippy::too_many_arguments,
    clippy::approx_constant,
    reason = "ABI mirrors CCurves::CalcCurvePoint; the literal is the engine's"
)]
pub fn curve_point(
    pos1: &[f32; 3],
    pos2: &[f32; 3],
    dir1: &[f32; 3],
    dir2: &[f32; 3],
    between: f32,
    time_on_curve: i32,
    fix_bugs: bool,
    out_pos: &mut [f32; 3],
    out_dir: &mut [f32; 3],
) {
    let actual_factor = speed_scale_factor(pos1, pos2, dir1[0], dir1[1], dir2[0], dir2[1]);
    // CVector2D dir1 = *pDir1 * actualFactor;
    let dir1x = dir1[0] * actual_factor;
    let dir1y = dir1[1] * actual_factor;
    let dir2x = dir2[0] * actual_factor;
    let dir2y = dir2[1] * actual_factor;
    let t1 = ((pos2[0] - pos1[0]) * dir1[0] + (pos2[1] - pos1[1]) * dir1[1]).abs();
    let t2 = ((pos1[0] - pos2[0]) * dir2[0] + (pos1[1] - pos2[1]) * dir2[1]).abs();
    let curve_coef = if t1 > t2 {
        let coef = (t1 - t2) / (t1 + t2);
        let before_curve = if fix_bugs {
            between <= coef
        } else {
            between < coef
        };
        if before_curve {
            0.0
        } else {
            0.5 - 0.5 * (3.1415f32 * (between - coef) * (t1 + t2) / (2.0 * t2)).cos()
        }
    } else {
        let coef = 2.0 * t1 / (t1 + t2);
        let past_curve = if fix_bugs {
            coef <= between
        } else {
            coef < between
        };
        if past_curve {
            1.0
        } else {
            0.5 - 0.5 * (3.1415f32 * between * (t1 + t2) / (2.0 * t1)).cos()
        }
    };
    out_pos[0] = (pos1[0] + between * dir1x) * (1.0 - curve_coef)
        + (pos2[0] - (1.0 - between) * dir2x) * curve_coef;
    out_pos[1] = (pos1[1] + between * dir1y) * (1.0 - curve_coef)
        + (pos2[1] - (1.0 - between) * dir2y) * curve_coef;
    out_pos[2] = 0.0;
    out_dir[0] = (dir1x * (1.0 - curve_coef) + dir2x * curve_coef) / (time_on_curve as f32 * 0.001);
    out_dir[1] = (dir1y * (1.0 - curve_coef) + dir2y * curve_coef) / (time_on_curve as f32 * 0.001);
    out_dir[2] = 0.0;
}

/// `CVector::Magnitude2D`.
fn magnitude2d(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_direction_uses_the_cross_term() {
        // dp == 1 > 0.9: distance plus the cross-distance between the
        // lines through each point (their offset difference).
        let a = [0.0, 0.0, 0.0];
        let b = [100.0, 0.0, 0.0];
        let s = speed_scale_factor(&a, &b, 1.0, 0.0, 1.0, 0.0);
        assert_eq!(s, 100.0);
        // Same heading, but the endpoints sit on lines offset by 4:
        // distance along the road (~100.08) plus the 4 of cross offset.
        let a0 = [0.0, 0.0, 0.0];
        let b4 = [100.0, 4.0, 0.0];
        let s = speed_scale_factor(&a0, &b4, 1.0, 0.0, 1.0, 0.0);
        let expected = 100.0f32.mul_add(100.0, 4.0 * 4.0).sqrt() + 4.0;
        assert!((s - expected).abs() < 1e-4, "got {s}, want {expected}");
    }

    #[test]
    fn perpendicular_directions_use_the_dot_term() {
        // dp == 0: (1 - 0) * 0.25 + 1) * distance
        let a = [0.0, 0.0, 0.0];
        let b = [10.0, 0.0, 0.0];
        let s = speed_scale_factor(&a, &b, 1.0, 0.0, 0.0, 1.0);
        assert_eq!(s, 1.25 * 10.0);
    }

    #[test]
    fn curve_point_interpolates_between_the_endpoints() {
        // A straight 100m road, both directions +x, 10 seconds of curve.
        let p1 = [0.0, 0.0, 0.0];
        let p2 = [100.0, 0.0, 0.0];
        let d1 = [1.0, 0.0, 0.0];
        let d2 = [1.0, 0.0, 0.0];
        let mut out_pos = [0.0f32; 3];
        let mut out_dir = [0.0f32; 3];
        for between in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            curve_point(
                &p1,
                &p2,
                &d1,
                &d2,
                between,
                10_000,
                true,
                &mut out_pos,
                &mut out_dir,
            );
            // On a straight road the interpolation must be linear.
            assert!(
                (out_pos[0] - between * 100.0).abs() < 1e-4,
                "between {between}: got {}",
                out_pos[0]
            );
            assert!(out_pos[1].abs() < 1e-5);
            assert_eq!(out_pos[2], 0.0, "z is written as zero");
            // The out "direction" is a speed: distance over time, so a
            // 100m straight road over 10 seconds yields 10 m/s.
            assert!((out_dir[0] - 10.0).abs() < 1e-4, "got {}", out_dir[0]);
        }
    }

    #[test]
    fn fix_bugs_only_moves_the_boundary() {
        let p1 = [0.0, 0.0, 0.0];
        let p2 = [40.0, 30.0, 0.0];
        let d1 = [1.0, 0.0, 0.0];
        let d2 = [0.0, 1.0, 0.0];
        let mut pos_fix = [0.0f32; 3];
        let mut dir_fix = [0.0f32; 3];
        let mut pos_raw = [0.0f32; 3];
        let mut dir_raw = [0.0f32; 3];
        // At most inputs the two toggles agree; where they differ it is
        // only at the exact boundary (coef), by construction.
        for between in [0.1f32, 0.3, 0.5, 0.7, 0.9] {
            curve_point(
                &p1,
                &p2,
                &d1,
                &d2,
                between,
                8000,
                true,
                &mut pos_fix,
                &mut dir_fix,
            );
            curve_point(
                &p1,
                &p2,
                &d1,
                &d2,
                between,
                8000,
                false,
                &mut pos_raw,
                &mut dir_raw,
            );
            let dpos = (pos_fix[0] - pos_raw[0])
                .abs()
                .max((pos_fix[1] - pos_raw[1]).abs());
            assert!(dpos < 5.0, "between {between} diverged by {dpos}");
        }
    }
}
