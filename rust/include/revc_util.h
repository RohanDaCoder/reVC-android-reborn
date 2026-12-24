/*
 * revc_util.h - C ABI of the revc-util crate (rust/crates/revc-util).
 *
 * Covers the small engine helpers ported to Rust: CDate comparisons,
 * CCurves math and the CRouteNode table. Rust is the source of truth:
 * rust/crates/revc-util/src/ffi.rs declares matching #[no_mangle] entry
 * points; any change here must be mirrored there.
 */
#ifndef REVC_UTIL_H
#define REVC_UTIL_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Layout-compatible with the C++ CDate (six plain ints, no vtable). */
typedef struct RevcDate {
	int32_t second;
	int32_t minute;
	int32_t hour;
	int32_t day;
	int32_t month;
	int32_t year;
} RevcDate;

/* CDate::operator> / < / == in one call: -1, 0 or 1. Null dates compare
 * equal instead of being dereferenced. */
int revc_rs_date_cmp(const RevcDate *a, const RevcDate *b);

/* CCurves::CalcSpeedScaleFactor. Null point triples read as zero. */
float revc_rs_curve_speed_scale(const float *p1, const float *p2,
                                float dir1_x, float dir1_y,
                                float dir2_x, float dir2_y);

/* CCurves::CalcCurvePoint; fix_bugs is nonzero for FIX_BUGS builds.
 * Writes out_pos/out_dir (z = 0), no-ops for null outputs. */
void revc_rs_curve_point(const float *pos1, const float *pos2,
                         const float *dir1, const float *dir2,
                         float between, int32_t time_on_curve, int8_t fix_bugs,
                         float *out_pos, float *out_dir);

/* CRouteNode table (200 slots). Out-of-range indices read as no
 * route / zero position instead of undefined behavior. */
void revc_rs_routes_initialise(void);
int16_t revc_rs_routes_get_route_this_point_is_on(int16_t point);
int16_t revc_rs_routes_get_route_start(int16_t route);
void revc_rs_routes_get_point_position(int16_t point, float *out_pos);
void revc_rs_routes_add_route_point(int16_t route, const float *pos);
void revc_rs_routes_remove_route(int16_t route);

#ifdef __cplusplus
}
#endif

#endif /* REVC_UTIL_H */
