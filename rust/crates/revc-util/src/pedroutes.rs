//! Port of `src/peds/PedRoutes.cpp` - the ped route table.
//!
//! The original is a 200-slot global array of (route id, position). The
//! engine owns the semantics; this module owns the storage. Out-of-range
//! indices were undefined behavior in the C++ (an unchecked
//! `gaRoutes[point]`); here they return neutral values and are listed in
//! the porting notes.

use std::sync::Mutex;

/// `NUMPEDROUTES` from `src/core/config.h`.
pub const NUM_PED_ROUTES: usize = 200;

/// One `CRouteNode`: a route id (-1 = free) and the node position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RouteNode {
    pub route: i16,
    pub pos: [f32; 3],
}

static TABLE: Mutex<[RouteNode; NUM_PED_ROUTES]> = Mutex::new(fresh_table());

/// A freshly initialized table: every slot free (`route == -1`), position
/// zeroed, exactly what `CRouteNode::Initialise` leaves behind.
const fn fresh_table() -> [RouteNode; NUM_PED_ROUTES] {
    [RouteNode {
        route: -1,
        pos: [0.0; 3],
    }; NUM_PED_ROUTES]
}

/// `CRouteNode::Initialise`.
pub fn initialise() {
    *table() = fresh_table();
}

/// `CRouteNode::GetRouteThisPointIsOn`. Out-of-range points were
/// undefined behavior; they read as no route (-1) here.
pub fn get_route_this_point_is_on(point: i16) -> i16 {
    let table = table();
    match table.get(point as usize) {
        Some(node) => node.route,
        None => -1,
    }
}

/// `CRouteNode::GetRouteStart`: index of the first point of `route`, or
/// -1 when the route does not exist.
pub fn get_route_start(route: i16) -> i16 {
    let table = table();
    for (i, node) in table.iter().enumerate() {
        if node.route == route {
            return i as i16;
        }
    }
    -1
}

/// `CRouteNode::GetPointPosition`. Out-of-range points were undefined
/// behavior; they read as the zero vector here.
pub fn get_point_position(point: i16) -> [f32; 3] {
    let table = table();
    match table.get(point as usize) {
        Some(node) => node.pos,
        None => [0.0; 3],
    }
}

/// `CRouteNode::AddRoutePoint`. `fix_bugs` mirrors the engine's
/// `FIX_BUGS` toggle: without it the original wrote past the array when
/// every slot was taken; the Rust side returns in both modes (see the
/// porting notes).
pub fn add_route_point(route: i16, pos: [f32; 3]) {
    let mut table = table();
    let Some(node) = table.iter_mut().find(|n| n.route == -1) else {
        return;
    };
    node.route = route;
    node.pos = pos;
}

/// `CRouteNode::RemoveRoute`, the `FIX_BUGS` variant (a proper memmove
/// shift); the non-fix variant's overlapping copy was UB-prone and is
/// covered by the same shift (see the porting notes).
pub fn remove_route(route: i16) {
    let mut table = table();
    let Some(first) = table.iter().position(|n| n.route == route) else {
        return;
    };
    let mut last = first;
    while last < table.len() && table[last].route == route {
        last += 1;
    }
    let diff = last - first;
    // Shift the remaining entries left over the removed block.
    table.copy_within(last.., first);
    let tail_start = table.len() - diff;
    for node in &mut table[tail_start..] {
        node.route = -1;
    }
}

fn table() -> std::sync::MutexGuard<'static, [RouteNode; NUM_PED_ROUTES]> {
    TABLE
        .lock()
        .expect("route table lock poisoned: engine is single-threaded here")
}

#[cfg(test)]
mod tests {
    use super::*;

    // The route table is one shared static, so every stateful scenario
    // runs inside a single test (parallel #[test]s would race on it).
    #[test]
    fn route_table_scenarios() {
        // add and read back
        initialise();
        add_route_point(7, [1.0, 2.0, 3.0]);
        add_route_point(7, [4.0, 5.0, 6.0]);
        assert_eq!(get_route_start(7), 0);
        assert_eq!(get_route_this_point_is_on(0), 7);
        assert_eq!(get_route_this_point_is_on(1), 7);
        assert_eq!(get_point_position(1), [4.0, 5.0, 6.0]);

        // out of range reads are neutral instead of UB
        assert_eq!(get_route_this_point_is_on(-1), -1);
        assert_eq!(get_route_this_point_is_on(NUM_PED_ROUTES as i16), -1);
        assert_eq!(get_point_position(300), [0.0; 3]);

        // remove shifts the following points up and frees the tail
        initialise();
        add_route_point(3, [10.0, 0.0, 0.0]);
        add_route_point(3, [20.0, 0.0, 0.0]);
        add_route_point(3, [30.0, 0.0, 0.0]);
        add_route_point(4, [40.0, 0.0, 0.0]);
        add_route_point(4, [50.0, 0.0, 0.0]);
        remove_route(3);
        assert_eq!(get_route_this_point_is_on(0), 4);
        assert_eq!(get_point_position(0), [40.0, 0.0, 0.0]);
        assert_eq!(get_point_position(1), [50.0, 0.0, 0.0]);
        assert_eq!(
            get_route_this_point_is_on(2),
            -1,
            "the vacated tail is free"
        );
        assert_eq!(get_route_start(3), -1);
        add_route_point(5, [60.0, 0.0, 0.0]);
        assert_eq!(get_point_position(2), [60.0, 0.0, 0.0]);

        // a full table drops the next point instead of overflowing
        initialise();
        for i in 0..NUM_PED_ROUTES {
            add_route_point(1, [i as f32, 0.0, 0.0]);
        }
        add_route_point(1, [99.0, 0.0, 0.0]);
        assert_eq!(get_route_this_point_is_on(NUM_PED_ROUTES as i16 - 1), 1);

        // The same round trip through the C ABI, last so the shared
        // static stays sequential (this used to be a separate #[test] in
        // ffi.rs, which raced this one on the table ~4% of runs).
        routes_through_the_abi();
    }

    fn routes_through_the_abi() {
        crate::ffi::revc_rs_routes_initialise();
        let pos = [1.0f32, 2.0, 3.0];
        // SAFETY: pos points at a valid float triple.
        unsafe { crate::ffi::revc_rs_routes_add_route_point(7, pos.as_ptr()) };
        assert_eq!(crate::ffi::revc_rs_routes_get_route_start(7), 0);
        let mut out = [0.0f32; 3];
        // SAFETY: out points at a writable float triple.
        unsafe { crate::ffi::revc_rs_routes_get_point_position(0, out.as_mut_ptr()) };
        assert_eq!(out, [1.0, 2.0, 3.0]);
        crate::ffi::revc_rs_routes_remove_route(7);
        assert_eq!(crate::ffi::revc_rs_routes_get_route_start(7), -1);
    }
}
