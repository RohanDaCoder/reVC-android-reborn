#include "common.h"

#include "main.h"
#include "PedRoutes.h"

#ifdef REVC_RUST_UTIL
#include "rust/include/revc_util.h"

// The route table lives in the revc-util crate (no engine-side array
// anymore; gaRoutes had no users outside this file). The engine keeps
// the class shape (PedRoutes.h is unchanged); every static delegates.

void
CRouteNode::Initialise()
{
	revc_rs_routes_initialise();
}

int16
CRouteNode::GetRouteThisPointIsOn(int16 point)
{
	return revc_rs_routes_get_route_this_point_is_on(point);
}

// Actually GetFirstPointOfRoute
int16
CRouteNode::GetRouteStart(int16 route)
{
	return revc_rs_routes_get_route_start(route);
}

CVector
CRouteNode::GetPointPosition(int16 point)
{
	CVector pos;
	revc_rs_routes_get_point_position(point, &pos.x);
	return pos;
}

void
CRouteNode::AddRoutePoint(int16 route, CVector pos)
{
	revc_rs_routes_add_route_point(route, &pos.x);
}

void
CRouteNode::RemoveRoute(int16 route)
{
	// The FIX_BUGS shift is the behavior the Rust side implements; the
	// old overlapping copy is gone with the fallback below.
	revc_rs_routes_remove_route(route);
}

#else

CRouteNode gaRoutes[NUMPEDROUTES];

void
CRouteNode::Initialise()
{
	for (int i = 0; i < NUMPEDROUTES; i++) {
		gaRoutes[i].m_route = -1;
		gaRoutes[i].m_pos = CVector(0.0f, 0.0f, 0.0f);
	}
}

int16
CRouteNode::GetRouteThisPointIsOn(int16 point)
{
	return gaRoutes[point].m_route;
}

// Actually GetFirstPointOfRoute
int16
CRouteNode::GetRouteStart(int16 route)
{
	for (int i = 0; i < NUMPEDROUTES; i++) {
		if (route == gaRoutes[i].m_route)
			return i;
	}
	return -1;
}

CVector
CRouteNode::GetPointPosition(int16 point)
{
	return gaRoutes[point].m_pos;
}

void
CRouteNode::AddRoutePoint(int16 route, CVector pos)
{
	uint16 point;
	for (point = 0; point < NUMPEDROUTES; point++) {
		if (gaRoutes[point].m_route == -1)
			break;
	}
#ifdef FIX_BUGS
	if (point == NUMPEDROUTES)
		return;
#endif
	gaRoutes[point].m_route = route;
	gaRoutes[point].m_pos = pos;
}

void
CRouteNode::RemoveRoute(int16 route)
{
	uint16 first_point, last_point, i;
	for (first_point = 0; first_point < NUMPEDROUTES; first_point++) {
		if (gaRoutes[first_point].m_route == route)
			break;
	}
	if (first_point == NUMPEDROUTES)
		return;
	for (last_point = first_point; last_point < NUMPEDROUTES; last_point++)
		if (gaRoutes[last_point].m_route != route)
			break;
	uint16 diff = last_point - first_point;
#ifdef FIX_BUGS
	for (i = first_point; i < NUMPEDROUTES - diff; i++)
		gaRoutes[i] = gaRoutes[i + diff];
#else
	for (i = 0; i < diff; i++)
		gaRoutes[first_point + i] = gaRoutes[last_point + i];
#endif
	for (i = NUMPEDROUTES - diff; i < NUMPEDROUTES; i++)
		gaRoutes[i].m_route = -1;
}

#endif // REVC_RUST_UTIL
