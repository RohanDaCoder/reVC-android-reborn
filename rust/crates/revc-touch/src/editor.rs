//! The HUD editor: select, move, resize, shade, snap and reset the touch
//! controls, with one tab per context so any layout can be edited from
//! anywhere (no need to drive a car to fix the pedal positions).
//!
//! Everything here is logic; the toolbar is described as
//! [`ToolbarItem`]s by [`toolbar`] so the frame builder draws the same
//! geometry the hit test uses, and the Kotlin side renders it like any
//! other drawable.
//!
//! While the editor is open, gameplay input is suppressed (entering it
//! releases everything the fingers were holding) - the old overlay behaved
//! the same, and a HUD editor must not fire the game's weapons while you
//! arrange them.

use crate::frame::{toolbar, Icon, Kind, Label};
use crate::gesture::{Pointer, Role};
use crate::layout::{Context, ControlId, Custom, Shape};
use crate::Touch;

/// The grid the snap toggle rounds positions to: a quarter of the base
/// radius, i.e. 3.75% of the smaller screen edge.
pub const SNAP_STEP_FACTOR: f32 = 0.25;

/// The editor's mutable state.
#[derive(Debug, Clone, PartialEq)]
pub struct Editor {
    /// Whether the editor toolbar is open and input is being eaten.
    pub active: bool,
    /// Which layout tab is being edited (not necessarily the live
    /// context - that is the point of the tabs).
    pub edit_context: Context,
    /// The control currently selected (drawn with a ring, drag/pinch/
    /// steppers act on it).
    pub selected: Option<ControlId>,
    /// Whether dragging snaps positions to the grid.
    pub snap: bool,
    /// RESET ALL needs a second tap to confirm; this is "armed".
    pub confirm_reset_all: bool,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            active: false,
            // The cutscene layout is not editable; opening the editor
            // during a cutscene lands on the on-foot tab.
            edit_context: Context::OnFoot,
            selected: None,
            snap: false,
            confirm_reset_all: false,
        }
    }
}

/// One toolbar button: geometry shared by the frame builder (draw) and
/// the hit test (press).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarItem {
    /// The `frame::toolbar` command id.
    pub id: u32,
    /// Hit shape / draw bounds.
    pub shape: Shape,
    /// Label id.
    pub label: Label,
    /// Dimmed (unavailable or inactive).
    pub dim: bool,
}

/// The toolbar for the current editor state: the gear/DONE toggle plus,
/// while editing, the tab row and the action row. Order is stable and is
/// the draw order.
#[must_use]
pub fn toolbar(touch: &Touch) -> Vec<ToolbarItem> {
    let area = touch.screen.area();
    let base = touch.screen.base_radius();
    let mut out = Vec::new();
    if base <= 0.0 {
        return out;
    }

    // The gear / DONE toggle, bottom-center, same spot as the old edit
    // toggle in every context. The action and tab rows stack upward
    // from its top edge.
    let toggle_h = base * 0.4;
    let toggle_w = base * if touch.editor.active { 0.75 } else { 0.55 };
    let mid_x = area.center_x();
    let gear_top = area.bottom - toggle_h - 6.0;
    out.push(ToolbarItem {
        id: toolbar::GEAR,
        shape: Shape::Rect {
            left: mid_x - toggle_w / 2.0,
            top: gear_top,
            right: mid_x + toggle_w / 2.0,
            bottom: gear_top + toggle_h,
        },
        label: if touch.editor.active {
            Label::Done
        } else {
            Label::Gear
        },
        dim: false,
    });

    if !touch.editor.active {
        return out;
    }

    let gap = base * 0.14;

    // Action row: shrink/grow, opacity, snap, reset, reset-all.
    let h = base * 0.3;
    let w = base * 0.45;
    let row_gap = base * 0.16;
    let actions_top = gear_top - gap - h;
    let row: [(u32, Label, bool); 7] = [
        (
            toolbar::SHRINK,
            Label::Minus,
            touch.editor.selected.is_none(),
        ),
        (toolbar::GROW, Label::Plus, touch.editor.selected.is_none()),
        (
            toolbar::ALPHA_DOWN,
            Label::AlphaDown,
            touch.editor.selected.is_none(),
        ),
        (
            toolbar::ALPHA_UP,
            Label::AlphaUp,
            touch.editor.selected.is_none(),
        ),
        (
            toolbar::GRID,
            if touch.editor.snap {
                Label::Grid
            } else {
                Label::GridOff
            },
            !touch.editor.snap,
        ),
        (toolbar::RESET, Label::Reset, false),
        (
            toolbar::RESET_ALL,
            if touch.editor.confirm_reset_all {
                Label::Sure
            } else {
                Label::ResetAll
            },
            touch.editor.confirm_reset_all,
        ),
    ];
    let total = row.len() as f32 * w + (row.len() as f32 - 1.0) * row_gap;
    let left = mid_x - total / 2.0;
    for (i, (id, label, dim)) in row.iter().enumerate() {
        let x = left + i as f32 * (w + row_gap);
        out.push(ToolbarItem {
            id: *id,
            shape: Shape::Rect {
                left: x,
                top: actions_top,
                right: x + w,
                bottom: actions_top + h,
            },
            label: *label,
            dim: *dim,
        });
    }

    // Tab row, above the actions: FOOT / VEH / MENU.
    let tab_w = base * 0.5;
    let tab_h = base * 0.3;
    let tab_gap = base * 0.16;
    let tabs_top = actions_top - gap - tab_h;
    let tabs = [
        (toolbar::TAB_ON_FOOT, Label::TabOnFoot, Context::OnFoot),
        (toolbar::TAB_VEHICLE, Label::TabVehicle, Context::Vehicle),
        (toolbar::TAB_MENU, Label::TabMenu, Context::Menu),
    ];
    let total = 3.0 * tab_w + 2.0 * tab_gap;
    let left = mid_x - total / 2.0;
    for (i, (id, label, ctx)) in tabs.iter().enumerate() {
        let x = left + i as f32 * (tab_w + tab_gap);
        out.push(ToolbarItem {
            id: *id,
            shape: Shape::Rect {
                left: x,
                top: tabs_top,
                right: x + tab_w,
                bottom: tabs_top + tab_h,
            },
            label: *label,
            dim: touch.editor.edit_context != *ctx,
        });
    }
    out
}

/// The toolbar button at (x, y), if any.
#[must_use]
pub fn toolbar_hit(touch: &Touch, x: f32, y: f32) -> Option<ToolbarItem> {
    toolbar(touch)
        .into_iter()
        .find(|item| item.shape.contains(x, y))
}

/// Runs a toolbar command (called with the pressed item's id).
pub fn apply_command(touch: &mut Touch, id: u32) {
    let edit_context = touch.editor.edit_context;
    match id {
        toolbar::GEAR => {
            if touch.editor.active {
                touch.editor.active = false;
                touch.editor.selected = None;
                touch.editor.confirm_reset_all = false;
            } else {
                touch.editor.active = true;
                if touch.editor.edit_context == Context::Cutscene {
                    touch.editor.edit_context = Context::OnFoot;
                }
                touch.release_all();
            }
            touch.save();
        }
        toolbar::SHRINK => adjust(touch, |c| Custom {
            scale: (c.scale - Custom::SCALE_STEP).clamp(Custom::MIN_SCALE, Custom::MAX_SCALE),
            ..c
        }),
        toolbar::GROW => adjust(touch, |c| Custom {
            scale: (c.scale + Custom::SCALE_STEP).clamp(Custom::MIN_SCALE, Custom::MAX_SCALE),
            ..c
        }),
        toolbar::ALPHA_DOWN => adjust(touch, |c| Custom {
            alpha: (c.alpha - Custom::ALPHA_STEP).clamp(Custom::MIN_ALPHA, Custom::MAX_ALPHA),
            ..c
        }),
        toolbar::ALPHA_UP => adjust(touch, |c| Custom {
            alpha: (c.alpha + Custom::ALPHA_STEP).clamp(Custom::MIN_ALPHA, Custom::MAX_ALPHA),
            ..c
        }),
        toolbar::GRID => {
            touch.editor.snap = !touch.editor.snap;
        }
        toolbar::RESET => {
            touch.layouts.clear_context(edit_context);
            touch.editor.confirm_reset_all = false;
            touch.save();
        }
        toolbar::RESET_ALL => {
            if touch.editor.confirm_reset_all {
                touch.layouts.clear_all();
                touch.editor.confirm_reset_all = false;
                touch.save();
            } else {
                touch.editor.confirm_reset_all = true;
            }
        }
        toolbar::TAB_ON_FOOT => switch_tab(touch, Context::OnFoot),
        toolbar::TAB_VEHICLE => switch_tab(touch, Context::Vehicle),
        toolbar::TAB_MENU => switch_tab(touch, Context::Menu),
        _ => {}
    }
    touch.bump();
}

/// A finger landed while the editor is open: select / drag / pinch, or
/// deselect on empty space. Never reaches the pad.
pub fn pointer_down(touch: &mut Touch, pointer_id: i32, x: f32, y: f32) {
    let layout =
        touch
            .layouts
            .effective_layout(touch.editor.edit_context, touch.screen, touch.long_night);

    // A second finger on the selected control turns the drag into a
    // pinch: the first finger is parked, the new one owns the gesture.
    if let Some(selected) = touch.editor.selected {
        let over_selected = touch
            .layouts
            .effective_placement(
                touch.editor.edit_context,
                selected,
                touch.screen,
                touch.long_night,
            )
            .is_some_and(|(placement, _)| placement.shape.contains(x, y));
        if over_selected {
            // A second finger on the selected control turns the drag
            // into a pinch; copy the partner's data out first so the
            // mutable access below does not fight the borrow.
            if let Some((other_id, ox, oy)) = touch
                .pointers
                .with_role(Role::EditorDrag { control: selected })
                .map(|p| (p.id, p.x, p.y))
            {
                let start_dist = ((x - ox).powi(2) + (y - oy).powi(2)).sqrt();
                let start_scale = touch.layouts.get(touch.editor.edit_context, selected).scale;
                if start_dist > 0.0 {
                    if let Some(p) = touch
                        .pointers
                        .slots_mut()
                        .iter_mut()
                        .find(|p| p.id == other_id)
                    {
                        p.role = Role::Free;
                    }
                    touch.pointers.insert_pointer(Pointer {
                        id: pointer_id,
                        x,
                        y,
                        role: Role::EditorPinch {
                            control: selected,
                            other: other_id,
                            start_dist,
                            start_scale,
                        },
                    });
                    return;
                }
            }
            // First finger on the selected control: start (another) drag.
            touch.pointers.insert_pointer(Pointer {
                id: pointer_id,
                x,
                y,
                role: Role::EditorDrag { control: selected },
            });
            return;
        }
    }

    if let Some(control) = layout.hit_control(x, y) {
        touch.editor.selected = Some(control);
        touch.editor.confirm_reset_all = false;
        touch.pointers.insert_pointer(Pointer {
            id: pointer_id,
            x,
            y,
            role: Role::EditorDrag { control },
        });
        return;
    }

    // Empty space: deselect.
    touch.editor.selected = None;
    touch.editor.confirm_reset_all = false;
    touch.pointers.insert_pointer(Pointer {
        id: pointer_id,
        x,
        y,
        role: Role::Free,
    });
}

/// The drag of a selected control by (dx, dy) screen pixels; snapped to
/// the grid when the toggle is on. Saving happens on drag end, not per
/// move, to keep flash writes bounded.
pub fn drag_move(touch: &mut Touch, control: ControlId, dx: f32, dy: f32) {
    let context = touch.editor.edit_context;
    let mut custom = touch.layouts.get(context, control);
    custom.dx += dx;
    custom.dy += dy;
    if touch.editor.snap {
        let step = touch.screen.base_radius() * SNAP_STEP_FACTOR;
        if step > 0.0 {
            let (base_cx, base_cy) = default_center(touch, context, control);
            custom.dx = snap_to(base_cx + custom.dx, step) - base_cx;
            custom.dy = snap_to(base_cy + custom.dy, step) - base_cy;
        }
    }
    touch.layouts.set(context, control, custom);
}

/// The pinch of a selected control: scale proportional to the finger
/// distance from where the pinch started.
pub fn pinch_move(
    touch: &mut Touch,
    control: ControlId,
    dist: f32,
    start_dist: f32,
    start_scale: f32,
) {
    if start_dist <= 0.0 {
        return;
    }
    let context = touch.editor.edit_context;
    let mut custom = touch.layouts.get(context, control);
    let factor = (dist / start_dist).clamp(0.05, 20.0);
    custom.scale = (start_scale * factor).clamp(Custom::MIN_SCALE, Custom::MAX_SCALE);
    touch.layouts.set(context, control, custom);
}

/// Snap grid step in pixels for the current screen, exposed for tests.
#[must_use]
pub fn snap_step(touch: &Touch) -> f32 {
    touch.screen.base_radius() * SNAP_STEP_FACTOR
}

fn switch_tab(touch: &mut Touch, context: Context) {
    touch.editor.edit_context = context;
    touch.editor.selected = None;
    touch.editor.confirm_reset_all = false;
}

fn adjust(touch: &mut Touch, f: impl FnOnce(Custom) -> Custom) {
    let Some(control) = touch.editor.selected else {
        return;
    };
    let context = touch.editor.edit_context;
    let custom = f(touch.layouts.get(context, control));
    touch.layouts.set(context, control, custom);
    touch.save();
}

fn default_center(touch: &Touch, context: Context, control: ControlId) -> (f32, f32) {
    let layout = crate::layout::default_layout(context, touch.screen, touch.long_night);
    match control {
        ControlId::LeftStick => layout.left_stick.map_or((0.0, 0.0), |s| (s.cx, s.cy)),
        ControlId::Button(id) => layout
            .buttons
            .iter()
            .find(|(b, _)| *b == id)
            .map_or((0.0, 0.0), |(_, p)| p.shape.center()),
    }
}

fn snap_to(value: f32, step: f32) -> f32 {
    (value / step).round() * step
}

/// The selection ring drawable, if something is selected and visible in
/// the edited layout.
#[must_use]
pub fn selection_ring(touch: &Touch) -> Option<crate::frame::Drawable> {
    let control = touch.editor.selected?;
    let (placement, _) = touch.layouts.effective_placement(
        touch.editor.edit_context,
        control,
        touch.screen,
        touch.long_night,
    )?;
    let (x, y) = placement.shape.center();
    let (w, h) = placement.shape.size();
    let inflate = (w.min(h)).max(0.0) * 0.12 + 10.0;
    Some(crate::frame::Drawable {
        kind: Kind::SelectionRing.as_value(),
        id: control_id_value(control),
        label: Label::None.as_value(),
        icon: Icon::None.as_value(),
        pressed: 0,
        dim: 0,
        x,
        y,
        w: w + inflate * 2.0,
        h: h + inflate * 2.0,
        alpha: 1.0,
    })
}

#[must_use]
fn control_id_value(control: ControlId) -> u32 {
    match control {
        ControlId::LeftStick => 16,
        ControlId::Button(id) => u32::from(id as u8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{toolbar, Kind};
    use crate::gesture::Pointer;
    use crate::layout::ButtonId;

    /// A touch runtime writing its layout into a temp file, returning the
    /// file's path so the test can check persistence.
    /// A touch runtime writing its layout into a temp file, returning the
    /// file's path so the test can check persistence. A unique dir per
    /// call: cargo runs these in parallel and they would clobber each
    /// other's ini.
    fn persisted(tag: &str) -> (Touch, std::path::PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("revc-touch-test-{}-{}", std::process::id(), tag));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("touchhud.ini");
        std::fs::remove_file(&path).ok();
        (Touch::new(Some(&path), false), path)
    }

    fn gear_center(t: &Touch) -> (f32, f32) {
        let item = toolbar(t)
            .into_iter()
            .find(|i| i.id == toolbar::GEAR)
            .unwrap();
        item.shape.center()
    }

    fn center_of(t: &Touch, control: ControlId) -> (f32, f32) {
        t.layouts
            .effective_placement(t.editor.edit_context, control, t.screen, t.long_night)
            .unwrap()
            .0
            .shape
            .center()
    }

    #[test]
    fn toolbar_is_only_the_gear_until_opened() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let closed = toolbar(&t);
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].id, toolbar::GEAR);
        let (gx, gy) = closed[0].shape.center();
        t.pointer_down(0, gx, gy);
        t.pointer_up(0);
        assert!(t.editor.active);
        let open = toolbar(&t);
        assert_eq!(open.len(), 11, "gear + 7 actions + 3 tabs");
        assert!(open.iter().any(|i| i.id == toolbar::TAB_VEHICLE));
    }

    #[test]
    fn entering_the_editor_releases_gameplay_input() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        t.set_context(Context::OnFoot);
        let cross = t
            .layouts
            .effective_layout(Context::OnFoot, t.screen, false)
            .buttons
            .iter()
            .find(|(b, _)| *b == ButtonId::Cross)
            .map(|(_, p)| p.shape)
            .unwrap();
        let (cx, cy) = cross.center();
        t.pointer_down(2, cx, cy); // fire pressed
        assert_eq!(t.pad_snapshot().cross, 1);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(3, gx, gy);
        assert_eq!(
            t.pad_snapshot().cross,
            0,
            "no stuck fire press in the editor"
        );
        // Taps on the gamepad controls while editing select instead:
        t.pointer_down(4, cx, cy);
        assert_eq!(t.editor.selected, Some(ControlId::Button(ButtonId::Cross)));
        assert_eq!(t.pad_snapshot().cross, 0);
    }

    #[test]
    fn drag_moves_and_persists() {
        let (mut t, path) = persisted("drag");
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy);
        let (cx, cy) = center_of(&t, ControlId::Button(ButtonId::Cross));
        t.pointer_down(1, cx, cy);
        t.pointer_move(1, cx + 40.0, cy + 10.0);
        t.pointer_up(1); // save happens here
        let moved = center_of(&t, ControlId::Button(ButtonId::Cross));
        assert!((moved.0 - (cx + 40.0)).abs() < 1e-3, "x {:?}", moved);
        assert!((moved.1 - (cy + 10.0)).abs() < 1e-3, "y {:?}", moved);
        assert!(path.exists(), "the layout file was written");
        let reloaded = Touch::new(Some(&path), false);
        assert_eq!(
            reloaded
                .layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross)),
            Custom::clamped(40.0, 10.0, 1.0, 1.0)
        );
    }

    #[test]
    fn tabs_edit_other_layouts_from_anywhere() {
        let (mut t, path) = persisted("tabs");
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy);
        // Switch to the vehicle tab while "on foot".
        let item = toolbar(&t)
            .into_iter()
            .find(|i| i.id == toolbar::TAB_VEHICLE)
            .unwrap();
        let (tx, ty) = item.shape.center();
        t.pointer_down(1, tx, ty);
        assert_eq!(t.editor.edit_context, Context::Vehicle);
        // Drag the gas pedal.
        let gas = t
            .layouts
            .effective_layout(Context::Vehicle, t.screen, false)
            .buttons
            .iter()
            .find(|(b, _)| *b == ButtonId::Cross)
            .map(|(_, p)| p.shape)
            .unwrap();
        let (cx, cy) = gas.center();
        t.pointer_down(2, cx, cy);
        t.pointer_move(2, cx + 100.0, cy);
        t.pointer_up(2);
        assert_eq!(
            t.layouts
                .get(Context::Vehicle, ControlId::Button(ButtonId::Cross))
                .dx,
            100.0
        );
        assert_eq!(
            t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross)),
            Custom::default(),
            "the on-foot layout is untouched"
        );
        assert!(path.exists());
    }

    #[test]
    fn steppers_clamp_scale_and_alpha() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy);
        let (cx, cy) = center_of(&t, ControlId::Button(ButtonId::Cross));
        t.pointer_down(1, cx, cy); // select
        let grow = toolbar(&t)
            .into_iter()
            .find(|i| i.id == toolbar::GROW)
            .unwrap();
        let (px, py) = grow.shape.center();
        let alpha_up = toolbar(&t)
            .into_iter()
            .find(|i| i.id == toolbar::ALPHA_UP)
            .unwrap();
        let alpha_down = toolbar(&t)
            .into_iter()
            .find(|i| i.id == toolbar::ALPHA_DOWN)
            .unwrap();
        t.pointer_down(2, px, py);
        t.pointer_up(2);
        assert!(
            (t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross))
                .scale
                - 1.1)
                .abs()
                < 1e-4
        );
        let (ux, uy) = alpha_up.shape.center();
        t.pointer_down(2, ux, uy); // alpha already maxed
        t.pointer_up(2);
        assert_eq!(
            t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross))
                .alpha,
            1.0
        );
        let (dx2, dy2) = alpha_down.shape.center();
        t.pointer_down(2, dx2, dy2);
        t.pointer_up(2);
        assert!(
            (t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross))
                .alpha
                - 0.9)
                .abs()
                < 1e-4
        );
        // Steppers need a selection: deselect, then they no-op.
        t.pointer_down(3, 10.0, 10.0); // empty space deselects
        t.pointer_up(3);
        assert_eq!(t.editor.selected, None);
        t.pointer_down(3, px, py);
        t.pointer_up(3);
        assert!(
            (t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross))
                .scale
                - 1.1)
                .abs()
                < 1e-4
        );
    }

    #[test]
    fn reset_all_requires_confirmation() {
        let (mut t, path) = persisted("reset-all");
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy);
        let (cx, cy) = center_of(&t, ControlId::Button(ButtonId::Cross));
        t.pointer_down(1, cx, cy);
        t.pointer_move(1, cx + 40.0, cy);
        t.pointer_up(1);
        assert!(
            t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross))
                != Custom::default()
        );

        let all = toolbar(&t)
            .into_iter()
            .find(|i| i.id == toolbar::RESET_ALL)
            .unwrap();
        let (ax, ay) = all.shape.center();
        t.pointer_down(2, ax, ay); // first tap arms
        t.pointer_up(2);
        assert!(t.editor.confirm_reset_all);
        assert!(
            t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross))
                != Custom::default()
        );
        t.pointer_down(2, ax, ay); // second tap confirms
        t.pointer_up(2);
        assert!(!t.editor.confirm_reset_all);
        assert_eq!(
            t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross)),
            Custom::default()
        );
        // The armed state is visible to the renderer.
        assert_eq!(
            toolbar(&t)
                .into_iter()
                .find(|i| i.id == toolbar::RESET_ALL)
                .unwrap()
                .label,
            Label::ResetAll
        );
        assert!(path.exists());
    }

    #[test]
    fn snapping_rounds_positions_to_the_grid() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy);
        let grid = toolbar(&t)
            .into_iter()
            .find(|i| i.id == toolbar::GRID)
            .unwrap();
        let (gx2, gy2) = grid.shape.center();
        t.pointer_down(1, gx2, gy2);
        assert!(t.editor.snap);
        let (cx, cy) = center_of(&t, ControlId::Button(ButtonId::Cross));
        t.pointer_down(2, cx, cy);
        // Both deltas exceed the snap step (a quarter of the base radius,
        // 27px here), so they round to neighboring grid cells.
        t.pointer_move(2, cx + 40.0, cy - 40.0);
        let moved = center_of(&t, ControlId::Button(ButtonId::Cross));
        let step = snap_step(&t);
        // The grid applies to the resulting absolute center, not the raw
        // offset (the default centers are not on the grid themselves).
        assert!(
            (moved.0 / step).fract().abs() < 1e-4,
            "center x {} is not on the grid (step {})",
            moved.0,
            step
        );
        assert!(
            (moved.1 / step).fract().abs() < 1e-4,
            "center y {} is not on the grid",
            moved.1
        );
        let dx = moved.0 - cx;
        let dy = moved.1 - cy;
        assert!(dx.abs() > 0.0 && dy.abs() > 0.0, "the drag still happened");
    }

    #[test]
    fn pinch_resizes_the_selection() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy);
        let (cx, cy) = center_of(&t, ControlId::Button(ButtonId::Cross));
        t.pointer_down(1, cx - 20.0, cy);
        t.pointer_down(2, cx + 20.0, cy); // second finger: pinch begins
        t.pointer_move(2, cx + 80.0, cy); // fingers 40px -> 100px apart
                                          // 40->100px is a x2.5 pinch, which the editor clamps to its max.
        assert!(
            (t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross))
                .scale
                - Custom::MAX_SCALE)
                .abs()
                < 1e-3
        );
        assert!(
            t.layouts
                .get(Context::OnFoot, ControlId::Button(ButtonId::Cross))
                .scale
                <= Custom::MAX_SCALE
        );
    }

    #[test]
    fn selection_ring_draws_around_the_selected_control() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy);
        let (cx, cy) = center_of(&t, ControlId::Button(ButtonId::Cross));
        t.pointer_down(1, cx, cy);
        let ring = selection_ring(&t).expect("selected => ring");
        assert_eq!(ring.kind, Kind::SelectionRing.as_value());
        assert_eq!((ring.x, ring.y), (cx, cy));
        assert!(ring.w >= 2.0 * 20.0);
        t.pointer_down(2, 1000.0, 100.0); // empty space (nothing is placed there)
        assert_eq!(selection_ring(&t), None);
    }

    #[test]
    fn editor_survives_context_switches_and_cutscene_entry() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy);
        t.set_context(Context::Cutscene); // a cutscene starts mid-edit
        assert!(t.editor.active, "the editor stays open");
        assert_eq!(
            t.editor.edit_context,
            Context::OnFoot,
            "edit tab is not cutscene"
        );
    }

    #[test]
    fn gear_closes_the_editor_and_saves() {
        let (mut t, path) = persisted("gear-close");
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy); // open
        let (cx, cy) = center_of(&t, ControlId::Button(ButtonId::Cross));
        t.pointer_down(1, cx, cy);
        t.pointer_move(1, cx + 25.0, cy);
        t.pointer_up(1);
        t.pointer_down(2, gx, gy); // DONE
        assert!(!t.editor.active);
        assert_eq!(t.editor.selected, None);
        assert!(path.exists());
    }

    #[test]
    fn gamepad_suppression_closes_the_editor() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let (gx, gy) = gear_center(&t);
        t.pointer_down(0, gx, gy);
        assert!(t.editor.active);
        t.set_suppressed(true);
        assert!(!t.editor.active, "editor closes when a gamepad connects");
    }

    #[test]
    fn pointers_helper_api() {
        let mut pointers = crate::gesture::Pointers::default();
        assert!(pointers.is_empty());
        pointers.insert_pointer(Pointer {
            id: 9,
            x: 0.0,
            y: 0.0,
            role: Role::Button(ButtonId::Cross),
        });
        assert_eq!(pointers.len(), 1);
        assert!(pointers.pressing(ButtonId::Cross));
        assert!(!pointers.pressing(ButtonId::Circle));
        assert_eq!(
            pointers
                .with_role(Role::Button(ButtonId::Cross))
                .map(|p| p.id),
            Some(9)
        );
    }
}
