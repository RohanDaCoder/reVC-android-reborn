//! Rust port of the reVC Android touch overlay.
//!
//! Third crate of the C++ to Rust migration, and the first piece written
//! under the Rust-first rule in AGENTS.md: the whole touch subsystem that
//! used to be split between `src/skel/android/TouchControls.cpp` (a JNI
//! struct) and `TouchControlsView.kt` (1187 lines of layout, gesture and
//! editor logic) is rewritten from scratch here. The Kotlin view is now a
//! thin renderer/event forwarder and the C++ side only JNI shims.
//!
//! What changed with the rewrite, on purpose:
//!
//! * **No camera stick.** Any finger on empty screen space steers the
//!   camera directly ([`Touch::pointer_down`] hands it to the look role).
//! * **An advanced HUD editor** ([`editor`]): drag/pinch to move and
//!   resize any control, per-control opacity, snap-to-grid, layout tabs
//!   for all contexts at once, reset and a two-tap reset-all, persisted
//!   to a `touchhud.ini` next to the game data that survives reinstalls
//!   and can be shared by hand.
//! * **One source of truth**: hit-testing, gesture roles, layout and
//!   persistence all live here, unit-tested on the host.
//!
//! * `layout` - screen geometry, default layouts, customization, ini file
//! * `frame` - the drawable description the Kotlin side renders
//! * `gesture` - pointer roles: buttons, stick, look, menu mouse
//! * `editor` - the HUD editor state machine and its toolbar
//! * `ffi` - the C ABI (`rust/include/revc_touch.h`)

pub mod editor;
pub mod ffi;
pub mod frame;
pub mod gesture;
pub mod layout;

use std::path::{Path, PathBuf};

use editor::Editor;
use frame::{Drawable, Icon, Kind, Label};
use gesture::Pointers;
use layout::{ButtonId, Context, ControlId, Layouts, Screen, Shape};

/// Hard cap on drawables in one frame: stick (2) + buttons (16) + selection
/// ring (1) + toolbar (11), with headroom. The C header carries the same
/// number for the shim's stack buffer.
pub const MAX_DRAWABLES: usize = 40;

/// The virtual gamepad state the engine consumes once per frame - the
/// `#[repr(C)]` twin of `RevcTouchPadState` in `rust/include/revc_touch.h`.
///
/// The buttons are named (not an array) so the C header reads like the old
/// `TouchPadState` did; they are `u8`/`uint8_t` booleans because `bool` in
/// a C header is only one byte with `<stdbool.h>`, and layout verification
/// should not depend on that include.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[repr(C)]
pub struct PadState {
    /// Movement stick, -1..1 (screen convention: +y is down).
    pub left_x: f32,
    /// Movement stick, -1..1.
    pub left_y: f32,
    /// Camera look drag, -1..1; the full-screen replacement of the camera
    /// stick's axes.
    pub right_x: f32,
    /// Camera look drag, -1..1.
    pub right_y: f32,
    /// Circle / fire.
    pub circle: u8,
    /// Cross / accelerate / sprint.
    pub cross: u8,
    /// Square / brake / jump.
    pub square: u8,
    /// Triangle / enter-exit.
    pub triangle: u8,
    /// L1.
    pub left_shoulder_1: u8,
    /// R1.
    pub right_shoulder_1: u8,
    /// L2.
    pub left_shoulder_2: u8,
    /// R2.
    pub right_shoulder_2: u8,
    /// Select / camera view.
    pub select: u8,
    /// Start / pause.
    pub start: u8,
    /// L3 (stick click).
    pub left_stick_click: u8,
    /// R3.
    pub right_stick_click: u8,
    /// D-pad up.
    pub dpad_up: u8,
    /// D-pad down.
    pub dpad_down: u8,
    /// D-pad left.
    pub dpad_left: u8,
    /// D-pad right.
    pub dpad_right: u8,
    /// Frontend hover x while a menu is up.
    pub menu_mouse_x: f32,
    /// Frontend hover y while a menu is up.
    pub menu_mouse_y: f32,
    /// Frontend click held.
    pub menu_mouse_down: u8,
    /// One-shot cutscene skip request; consumed by [`Touch::read_pad`].
    pub skip_cutscene: u8,
}

impl PadState {
    /// The button field for `id`, by value.
    #[must_use]
    pub fn button(&self, id: ButtonId) -> u8 {
        match id {
            ButtonId::Circle => self.circle,
            ButtonId::Cross => self.cross,
            ButtonId::Square => self.square,
            ButtonId::Triangle => self.triangle,
            ButtonId::LeftShoulder1 => self.left_shoulder_1,
            ButtonId::RightShoulder1 => self.right_shoulder_1,
            ButtonId::LeftShoulder2 => self.left_shoulder_2,
            ButtonId::RightShoulder2 => self.right_shoulder_2,
            ButtonId::Select => self.select,
            ButtonId::Start => self.start,
            ButtonId::LeftStickClick => self.left_stick_click,
            ButtonId::RightStickClick => self.right_stick_click,
            ButtonId::DPadUp => self.dpad_up,
            ButtonId::DPadDown => self.dpad_down,
            ButtonId::DPadLeft => self.dpad_left,
            ButtonId::DPadRight => self.dpad_right,
        }
    }

    fn button_mut(&mut self, id: ButtonId) -> &mut u8 {
        match id {
            ButtonId::Circle => &mut self.circle,
            ButtonId::Cross => &mut self.cross,
            ButtonId::Square => &mut self.square,
            ButtonId::Triangle => &mut self.triangle,
            ButtonId::LeftShoulder1 => &mut self.left_shoulder_1,
            ButtonId::RightShoulder1 => &mut self.right_shoulder_1,
            ButtonId::LeftShoulder2 => &mut self.left_shoulder_2,
            ButtonId::RightShoulder2 => &mut self.right_shoulder_2,
            ButtonId::Select => &mut self.select,
            ButtonId::Start => &mut self.start,
            ButtonId::LeftStickClick => &mut self.left_stick_click,
            ButtonId::RightStickClick => &mut self.right_stick_click,
            ButtonId::DPadUp => &mut self.dpad_up,
            ButtonId::DPadDown => &mut self.dpad_down,
            ButtonId::DPadLeft => &mut self.dpad_left,
            ButtonId::DPadRight => &mut self.dpad_right,
        }
    }

    /// Everything released: the state a fresh frame with no fingers down.
    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The whole touch-overlay runtime, behind one mutex on the FFI side: the
/// screen, the game context the engine pushes each frame, the tracked
/// fingers, the pad output, the editor and the persisted layouts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Touch {
    /// Screen size and cutout safe area, as the launcher reports them.
    pub screen: Screen,
    /// Game context pushed by the engine each frame.
    pub context: Context,
    /// True while a physical gamepad drives pad 0: output masked, view
    /// hidden, editor closed.
    pub suppressed: bool,
    /// The Long Night edition flag (its on-foot layout has extra D-pad
    /// buttons for dialogue prompts).
    pub long_night: bool,
    /// Defaults plus the editor's customizations.
    pub layouts: Layouts,
    /// The tracked fingers and their roles.
    pub pointers: Pointers,
    /// The HUD editor.
    pub editor: Editor,
    /// Path of `touchhud.ini` when persistence is enabled.
    config_path: Option<PathBuf>,
    pad: PadState,
    stick_knob: Option<(f32, f32)>,
    generation: u32,
}

impl Touch {
    /// A fresh runtime; loads the layout file when `config_path` is given
    /// (a missing or broken file silently yields the defaults, exactly
    /// like the old SharedPreferences read).
    #[must_use]
    pub fn new(config_path: Option<&Path>, long_night: bool) -> Self {
        let layouts = config_path.map_or_else(Layouts::default, Layouts::load);
        Self {
            screen: Screen::default(),
            context: Context::default(),
            suppressed: false,
            long_night,
            layouts,
            pointers: Pointers::default(),
            editor: Editor::default(),
            config_path: config_path.map(Path::to_path_buf),
            pad: PadState::default(),
            stick_knob: None,
            generation: 0,
        }
    }

    /// Screen size plus cutout insets changed (rotation, insets, first
    /// layout pass).
    pub fn set_screen(
        &mut self,
        width: f32,
        height: f32,
        safe_left: f32,
        safe_top: f32,
        safe_right: f32,
        safe_bottom: f32,
    ) {
        self.screen = Screen {
            width,
            height,
            safe_left,
            safe_top,
            safe_right,
            safe_bottom,
        };
        self.bump();
    }

    /// The engine's context for this frame (menu / on foot / vehicle /
    /// cutscene). A change releases everything held, so no control stays
    /// stuck down across a context switch; the editor keeps its tab.
    pub fn set_context(&mut self, context: Context) {
        if self.context == context {
            return;
        }
        self.context = context;
        self.release_all();
        self.bump();
    }

    /// A physical gamepad connected (true) or disconnected (false). While
    /// suppressed the pad reads zero, the frame is empty and the editor
    /// is closed - the old overlay hid itself for the same reason.
    pub fn set_suppressed(&mut self, suppressed: bool) {
        if self.suppressed == suppressed {
            return;
        }
        self.suppressed = suppressed;
        if suppressed && self.editor.active {
            self.editor.active = false;
            self.editor.selected = None;
            self.editor.confirm_reset_all = false;
            self.save();
        }
        self.release_all();
        self.bump();
    }

    /// The pad state as it stands right now, without consuming anything
    /// (the FFI uses [`Touch::read_pad`] instead).
    #[must_use]
    pub fn pad_snapshot(&self) -> PadState {
        self.pad
    }

    /// The pad state for this frame; consumes the one-shot cutscene skip
    /// request and masks to zero while suppressed.
    pub fn read_pad(&mut self) -> PadState {
        let mut out = self.pad;
        let requested = self.pad.skip_cutscene;
        self.pad.skip_cutscene = 0;
        if self.suppressed {
            out.reset();
        } else {
            out.skip_cutscene = requested;
        }
        out
    }

    /// The drawables of this frame, back-to-front: stick, buttons, then
    /// (editing) the selection ring, then the toolbar. Empty while a
    /// physical gamepad has the overlay hidden.
    #[must_use]
    pub fn frame(&self) -> Vec<Drawable> {
        if self.suppressed {
            return Vec::new();
        }
        let shown = if self.editor.active {
            self.editor.edit_context
        } else {
            self.context
        };
        let layout = self
            .layouts
            .effective_layout(shown, self.screen, self.long_night);
        let stick_alpha = self.layouts.get(shown, ControlId::LeftStick).alpha;
        let mut out = Vec::new();
        if let Some(stick) = layout.left_stick {
            out.push(Drawable {
                kind: Kind::StickBase.as_value(),
                id: 16,
                label: Label::None.as_value(),
                icon: Icon::None.as_value(),
                pressed: u32::from(self.pointers.on_stick()),
                dim: 0,
                x: stick.cx,
                y: stick.cy,
                w: stick.radius * 2.0,
                h: stick.radius * 2.0,
                alpha: stick_alpha,
            });
            let active = self.pointers.on_stick();
            let (kx, ky) = if active {
                self.stick_knob.unwrap_or((stick.cx, stick.cy))
            } else {
                (stick.cx, stick.cy)
            };
            out.push(Drawable {
                kind: Kind::StickKnob.as_value(),
                id: 16,
                label: Label::None.as_value(),
                icon: Icon::None.as_value(),
                pressed: u32::from(active),
                dim: 0,
                x: kx,
                y: ky,
                w: stick.knob * 2.0,
                h: stick.knob * 2.0,
                alpha: stick_alpha,
            });
        }
        for (id, placement) in &layout.buttons {
            let kind = match placement.shape {
                Shape::Rect { .. } => Kind::RectButton,
                Shape::Circle { .. } => Kind::CircleButton,
            };
            let alpha = self.layouts.get(shown, ControlId::Button(*id)).alpha;
            out.push(Drawable::control(
                kind,
                u32::from(*id as u8),
                placement.label,
                placement.icon,
                placement.shape,
                self.pointers.pressing(*id),
                alpha,
            ));
        }
        if self.editor.active {
            if let Some(ring) = editor::selection_ring(self) {
                out.push(ring);
            }
        }
        for item in editor::toolbar(self) {
            out.push(Drawable::toolbar(item.id, item.label, item.shape, item.dim));
        }
        out
    }

    /// Monotonic change counter the Kotlin poller compares to decide
    /// whether to redraw; wraps, like every frame counter.
    #[must_use]
    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// Best-effort save of the layout file; the editor saves on every
    /// committed change, so an unreadable path only loses the edits.
    pub(crate) fn save(&self) {
        if let Some(path) = &self.config_path {
            let _ = self.layouts.save(path);
        }
    }

    pub(crate) fn bump(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    fn set_button(&mut self, id: ButtonId, pressed: bool) {
        *self.pad.button_mut(id) = u8::from(pressed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_state_button_fields_round_trip() {
        let mut pad = PadState::default();
        for index in 0..16u8 {
            let id = ButtonId::from_index(index).unwrap();
            *pad.button_mut(id) = 1;
            assert_eq!(pad.button(id), 1);
            *pad.button_mut(id) = 0;
        }
        assert_eq!(pad, PadState::default());
    }

    #[test]
    fn read_pad_consumes_the_skip_request_and_masks_suppression() {
        let mut t = Touch::new(None, false);
        t.pad.skip_cutscene = 1;
        t.pad.cross = 1;
        let first = t.read_pad();
        assert_eq!((first.skip_cutscene, first.cross), (1, 1));
        assert_eq!(t.read_pad().skip_cutscene, 0, "consumed by the first read");
        t.pad.cross = 1;
        t.set_suppressed(true);
        assert_eq!(t.read_pad(), PadState::default(), "suppressed reads zero");
    }

    #[test]
    fn frame_layout_and_order() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let frame = t.frame();
        // On-foot: stick base + knob, the placed buttons, then the gear.
        assert_eq!(frame[0].kind, Kind::StickBase.as_value());
        assert_eq!(frame[1].kind, Kind::StickKnob.as_value());
        assert!(frame
            .iter()
            .any(|d| d.kind == Kind::CircleButton.as_value()));
        assert_eq!(frame.last().unwrap().id, frame::toolbar::GEAR);
        // The frame never contains a camera stick: kinds come from the
        // placement, and no placement for one exists anymore.
        t.set_context(Context::Menu);
        let frame = t.frame();
        assert!(
            frame.iter().all(|d| d.id != 16
                || d.kind == Kind::StickKnob.as_value()
                || d.kind == Kind::StickBase.as_value())
                || !frame.iter().any(|d| d.id == 16),
            "menu context has no stick"
        );
        assert!(
            !frame.iter().any(|d| d.id == 16),
            "menu context has no stick"
        );
    }

    #[test]
    fn generation_increases_with_every_event() {
        let mut t = Touch::new(None, false);
        t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
        let before = t.generation();
        t.set_context(Context::Menu);
        t.set_context(Context::OnFoot);
        t.pointer_down(0, 900.0, 100.0);
        t.pointer_up(0);
        assert!(t.generation() > before);
    }
}
