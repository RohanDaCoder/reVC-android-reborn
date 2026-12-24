//! Multitouch gesture processing: buttons, movement stick, the
//! full-screen camera drag, menu taps and editor manipulation.
//!
//! Every touch that reaches the engine lands on one of the roles in
//! [`Role`]. Hit-testing order is the same tie-break the old Kotlin overlay
//! used: toolbar first, then buttons, then the stick, then whatever empty
//! screen space means in the current context.
//!
//! The camera change: there is no camera stick anymore. On foot and in a
//! vehicle, any finger that lands on empty screen space becomes a
//! [`Role::Look`] - a drag from wherever it landed steers the camera axes
//! directly, like the mobile-shooter look pad the old right stick grew
//! into, except invisible and covering the whole screen.

use crate::layout::{ButtonId, Context, ControlId};
use crate::{editor, Touch};

/// How many fingers the overlay tracks. Android reports up to ~10.
pub const MAX_POINTERS: usize = 10;

/// What one finger is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Role {
    /// Landed on nothing actionable.
    Free,
    /// Holding a virtual button down (preserved quirk: sliding off does
    /// not release it, exactly like the old overlay).
    Button(ButtonId),
    /// Dragging the movement stick.
    LeftStick,
    /// The full-screen camera drag; the origin is where the finger
    /// landed, so the camera steers relative to wherever the user
    /// started dragging.
    Look { ox: f32, oy: f32 },
    /// Menu context: a tap on empty menu space feeds the frontend's
    /// hover/click mouse emulation.
    MenuMouse,
    /// Editor: dragging the selected control around.
    EditorDrag { control: ControlId },
    /// Editor: two fingers on the selected control, resizing by pinch.
    /// `other` is the pointer id of the first finger.
    EditorPinch {
        control: ControlId,
        other: i32,
        start_dist: f32,
        start_scale: f32,
    },
}

/// One tracked finger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    /// The Android pointer id (stable across moves).
    pub id: i32,
    /// Last known x.
    pub x: f32,
    /// Last known y.
    pub y: f32,
    /// What the finger is doing.
    pub role: Role,
}

/// The tracked fingers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pointers {
    slots: Vec<Pointer>,
}

impl Pointers {
    fn get(&self, id: i32) -> Option<&Pointer> {
        self.slots.iter().find(|p| p.id == id)
    }

    fn remove(&mut self, id: i32) -> Option<Pointer> {
        let idx = self.slots.iter().position(|p| p.id == id)?;
        Some(self.slots.remove(idx))
    }

    fn clear(&mut self) {
        self.slots.clear();
    }

    /// Number of tracked fingers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether anything is tracked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Mutable access to the tracked fingers, for the editor's role
    /// surgery (pinch partner handling).
    #[must_use]
    pub fn slots_mut(&mut self) -> &mut [Pointer] {
        &mut self.slots
    }

    /// Tracks (or re-tracks, after an id was lifted) a finger.
    pub fn insert_pointer(&mut self, pointer: Pointer) {
        self.slots.retain(|p| p.id != pointer.id);
        self.slots.push(pointer);
    }

    /// Whether any finger is holding `button` down.
    #[must_use]
    pub fn pressing(&self, button: ButtonId) -> bool {
        self.slots.iter().any(|p| p.role == Role::Button(button))
    }

    /// Whether any finger is on the movement stick.
    #[must_use]
    pub fn on_stick(&self) -> bool {
        self.slots.iter().any(|p| p.role == Role::LeftStick)
    }

    /// The pointer with the given editor role, if any.
    #[must_use]
    pub fn with_role(&self, role: Role) -> Option<&Pointer> {
        self.slots.iter().find(|p| p.role == role)
    }
}

impl Touch {
    /// A finger landed at (x, y). Routes it to a role; the pad state only
    /// changes when gameplay input is possible (not suppressed, editor
    /// closed).
    pub fn pointer_down(&mut self, pointer_id: i32, x: f32, y: f32) {
        self.bump();
        if self.pointers.get(pointer_id).is_some() {
            return; // duplicate id, Android never sends these
        }
        if self.pointers.len() >= MAX_POINTERS {
            return;
        }

        // The toolbar is hit-tested first in every mode, editor or not.
        if let Some(item) = editor::toolbar_hit(self, x, y) {
            editor::apply_command(self, item.id);
            self.pointers.insert_pointer(Pointer {
                id: pointer_id,
                x,
                y,
                role: Role::Free,
            });
            return;
        }

        if self.editor.active {
            editor::pointer_down(self, pointer_id, x, y);
            return;
        }

        if self.suppressed {
            self.pointers.insert_pointer(Pointer {
                id: pointer_id,
                x,
                y,
                role: Role::Free,
            });
            return;
        }

        let layout = self
            .layouts
            .effective_layout(self.context, self.screen, self.long_night);
        if let Some(button) = layout.hit_button(x, y) {
            self.set_button(button, true);
            if self.context == Context::Cutscene && button == ButtonId::Cross {
                // One-shot request: CaptureTouchPad runs the actual skip
                // the frame it reads this (the old direct JNI call, minus
                // the race with CPad's edge detection).
                self.pad.skip_cutscene = 1;
            }
            self.pointers.insert_pointer(Pointer {
                id: pointer_id,
                x,
                y,
                role: Role::Button(button),
            });
            return;
        }
        if let Some(stick) = layout.left_stick {
            if stick.within_grab(x, y) {
                self.update_stick(x, y);
                self.pointers.insert_pointer(Pointer {
                    id: pointer_id,
                    x,
                    y,
                    role: Role::LeftStick,
                });
                return;
            }
        }

        // Empty screen space. On foot and driving it steers the camera
        // directly; in a menu it is the tap-anywhere cursor; during a
        // cutscene it is nothing.
        let role = match self.context {
            Context::Menu => {
                self.pad.menu_mouse_x = x;
                self.pad.menu_mouse_y = y;
                self.pad.menu_mouse_down = 1;
                Role::MenuMouse
            }
            Context::OnFoot | Context::Vehicle => Role::Look { ox: x, oy: y },
            Context::Cutscene => Role::Free,
        };
        self.pointers.insert_pointer(Pointer {
            id: pointer_id,
            x,
            y,
            role,
        });
    }

    /// A finger moved to (x, y).
    pub fn pointer_move(&mut self, pointer_id: i32, x: f32, y: f32) {
        let Some(index) = self.pointers.slots.iter().position(|p| p.id == pointer_id) else {
            return;
        };
        // Copy out the role data first: the match arms below may borrow
        // `self` again (pinch partner lookup, editor mutations).
        let pointer = self.pointers.slots[index];
        let dx = x - pointer.x;
        let dy = y - pointer.y;
        self.pointers.slots[index].x = x;
        self.pointers.slots[index].y = y;
        self.bump();
        match pointer.role {
            Role::Button(_) => {} // preserved quirk: slide-off keeps the press
            Role::LeftStick => self.update_stick(x, y),
            Role::Look { ox, oy } => self.update_look(ox, oy, x, y),
            Role::MenuMouse => {
                self.pad.menu_mouse_x = x;
                self.pad.menu_mouse_y = y;
            }
            Role::EditorDrag { control } => editor::drag_move(self, control, dx, dy),
            Role::EditorPinch {
                control,
                other,
                start_dist,
                start_scale,
            } => {
                let Some(other) = self.pointers.get(other) else {
                    return;
                };
                let dist = ((x - other.x).powi(2) + (y - other.y).powi(2)).sqrt();
                editor::pinch_move(self, control, dist, start_dist, start_scale);
            }
            Role::Free => {}
        }
    }

    /// A finger lifted (or the whole gesture was cancelled - same effect).
    pub fn pointer_up(&mut self, pointer_id: i32) {
        self.bump();
        let Some(pointer) = self.pointers.remove(pointer_id) else {
            return;
        };
        match pointer.role {
            Role::Button(button) => self.set_button(button, false),
            Role::LeftStick => {
                self.pad.left_x = 0.0;
                self.pad.left_y = 0.0;
                self.stick_knob = None;
            }
            Role::Look { .. } => {
                self.pad.right_x = 0.0;
                self.pad.right_y = 0.0;
            }
            Role::MenuMouse => {
                self.pad.menu_mouse_x = 0.0;
                self.pad.menu_mouse_y = 0.0;
                self.pad.menu_mouse_down = 0;
            }
            Role::EditorDrag { .. } => self.save(),
            Role::EditorPinch { .. } => {
                self.save();
                // The surviving finger, if any, stops resizing.
                if let Some(other) =
                    self.pointers.slots.iter_mut().find(|p| {
                        matches!(p.role, Role::EditorPinch { .. } | Role::EditorDrag { .. })
                    })
                {
                    other.role = Role::Free;
                }
            }
            Role::Free => {}
        }
    }

    /// The system cancelled a finger's gesture; every role treats that
    /// like a lift.
    pub fn pointer_cancel(&mut self, pointer_id: i32) {
        self.pointer_up(pointer_id);
    }

    /// Drops every finger and zeroes the pad, so a context switch (or a
    /// gamepad taking over) can never leave a control stuck down. The old
    /// overlay called its `releaseAllInput()` for exactly this.
    pub fn release_all(&mut self) {
        self.pointers.clear();
        self.pad.reset();
        self.stick_knob = None;
    }

    fn update_stick(&mut self, x: f32, y: f32) {
        let Some(stick) = self
            .layouts
            .effective_layout(self.context, self.screen, self.long_night)
            .left_stick
        else {
            return;
        };
        let dx = x - stick.cx;
        let dy = y - stick.cy;
        let dist = (dx * dx + dy * dy).sqrt();
        let max = stick.radius;
        let (knob_dx, knob_dy) = if dist > max && dist > 0.0 {
            (dx / dist * max, dy / dist * max)
        } else {
            (dx, dy)
        };
        self.stick_knob = Some((stick.cx + knob_dx, stick.cy + knob_dy));
        if max > 0.0 {
            self.pad.left_x = knob_dx / max;
            self.pad.left_y = knob_dy / max;
        }
    }

    fn update_look(&mut self, ox: f32, oy: f32, x: f32, y: f32) {
        let radius = self.screen.base_radius();
        if radius <= 0.0 {
            return;
        }
        let mut dx = (x - ox) / radius;
        let mut dy = (y - oy) / radius;
        let len = (dx * dx + dy * dy).sqrt();
        if len > 1.0 {
            dx /= len;
            dy /= len;
        }
        self.pad.right_x = dx;
        self.pad.right_y = dy;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Kind;
    use crate::layout::Shape;

    fn touch() -> Touch {
        Touch::new(None, false)
    }

    #[test]
    fn empty_screen_drag_steer_the_camera() {
        let mut t = touch();
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        t.set_context(Context::OnFoot);
        t.pointer_down(7, 900.0, 100.0); // far from every control
        t.pointer_move(7, 900.0 + 108.0, 100.0); // exactly one base radius right (720 * 0.15)
        let pad = t.pad_snapshot();
        assert!((pad.right_x - 1.0).abs() < 1e-4, "right_x {}", pad.right_x);
        assert!(pad.right_y.abs() < 1e-4);
        // The look drag is invisible: the only stick drawables in the
        // frame are the movement stick's base and knob (both id 16) -
        // there is no second, camera stick any more.
        let frame = t.frame();
        let stick_parts: Vec<_> = frame
            .iter()
            .filter(|d| {
                d.kind == Kind::StickBase.as_value() || d.kind == Kind::StickKnob.as_value()
            })
            .collect();
        assert_eq!(stick_parts.len(), 2, "exactly one stick pair draws");
        assert!(stick_parts.iter().all(|d| d.id == 16));
        t.pointer_up(7);
        let pad = t.pad_snapshot();
        assert_eq!((pad.right_x, pad.right_y), (0.0, 0.0));
    }

    #[test]
    fn look_deflection_is_clamped_to_the_unit_circle() {
        let mut t = touch();
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        t.set_context(Context::Vehicle);
        t.pointer_down(0, 100.0, 100.0);
        t.pointer_move(0, 700.0, 500.0); // way past the radius
        let pad = t.pad_snapshot();
        let len = (pad.right_x * pad.right_x + pad.right_y * pad.right_y).sqrt();
        assert!(len <= 1.0 + 1e-4, "deflection len {len}");
    }

    #[test]
    fn buttons_press_and_slide_off_keeps_the_press() {
        let mut t = touch();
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
        t.pointer_down(3, cx, cy);
        assert_eq!(t.pad_snapshot().cross, 1);
        t.pointer_move(3, cx + 400.0, cy + 400.0); // slide far off
        assert_eq!(t.pad_snapshot().cross, 1, "slide-off keeps the press");
        t.pointer_up(3);
        assert_eq!(t.pad_snapshot().cross, 0);
    }

    #[test]
    fn cutscene_skip_is_a_one_shot_request() {
        let mut t = touch();
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        t.set_context(Context::Cutscene);
        let skip = t
            .layouts
            .effective_layout(Context::Cutscene, t.screen, false)
            .buttons[0]
            .1
            .shape;
        let (cx, cy) = skip.center();
        t.pointer_down(0, cx, cy);
        assert_eq!(t.read_pad().skip_cutscene, 1);
        assert_eq!(
            t.read_pad().skip_cutscene,
            0,
            "the request is consumed once"
        );
    }

    #[test]
    fn menu_taps_feed_the_frontend_mouse() {
        let mut t = touch();
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        t.set_context(Context::Menu);
        t.pointer_down(1, 200.0, 100.0); // empty menu space
        let pad = t.pad_snapshot();
        assert_eq!(
            (pad.menu_mouse_x, pad.menu_mouse_y, pad.menu_mouse_down),
            (200.0, 100.0, 1)
        );
        t.pointer_move(1, 210.0, 120.0);
        t.pointer_up(1);
        let pad = t.pad_snapshot();
        assert_eq!(
            (pad.menu_mouse_x, pad.menu_mouse_y, pad.menu_mouse_down),
            (0.0, 0.0, 0)
        );
    }

    #[test]
    fn context_switch_releases_everything() {
        let mut t = touch();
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
        t.pointer_down(0, cx, cy);
        t.pointer_down(1, 900.0, 100.0); // a look drag
        t.pointer_move(1, 960.0, 100.0);
        t.set_context(Context::Menu);
        let pad = t.pad_snapshot();
        assert_eq!(pad.cross, 0, "buttons released on context switch");
        assert_eq!((pad.right_x, pad.right_y), (0.0, 0.0));
    }

    #[test]
    fn gamepad_suppression_zeroes_the_output() {
        let mut t = touch();
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        t.set_context(Context::OnFoot);
        t.pointer_down(0, 900.0, 100.0);
        t.set_suppressed(true);
        let pad = t.read_pad();
        assert_eq!(pad.right_x, 0.0);
        assert!(t.frame().is_empty(), "nothing draws while suppressed");
        t.set_suppressed(false);
        t.pointer_down(0, 900.0, 100.0);
        t.pointer_move(0, 960.0, 100.0);
        assert!(
            t.read_pad().right_x.abs() > 0.0,
            "look resumes after unsuppress"
        );
    }

    #[test]
    fn duplicate_and_overflow_pointer_ids_are_ignored() {
        let mut t = touch();
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        t.set_context(Context::OnFoot);
        t.pointer_down(5, 900.0, 100.0);
        t.pointer_move(5, 960.0, 100.0);
        let before = t.pad_snapshot().right_x;
        t.pointer_down(5, 100.0, 100.0); // duplicate id
        assert_eq!(t.pad_snapshot().right_x, before);
        for id in 10..20 {
            t.pointer_down(id, 100.0, 100.0);
        }
        assert_eq!(t.pointers.len(), MAX_POINTERS);
    }

    #[test]
    fn shape_geometry_helpers() {
        let rect = Shape::Rect {
            left: 0.0,
            top: 0.0,
            right: 40.0,
            bottom: 20.0,
        };
        assert!(rect.contains(20.0, 10.0));
        assert!(!rect.contains(41.0, 10.0));
        assert_eq!(rect.center(), (20.0, 10.0));
        assert_eq!(rect.size(), (40.0, 20.0));
        let scaled = rect.scaled(2.0);
        assert_eq!(scaled.size(), (80.0, 40.0));
        assert_eq!(scaled.center(), (20.0, 10.0));
    }
}
