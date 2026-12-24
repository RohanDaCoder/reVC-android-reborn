//! The per-frame render description the Kotlin overlay draws.
//!
//! All overlay logic lives on the Rust side; the Kotlin view is a dumb
//! renderer. [`Drawable`] carries only numbers and fixed id enums - label
//! strings and icon bitmaps stay Kotlin-side, where the font and the
//! `R.drawable` resources live. The struct is the `#[repr(C)]` twin of
//! `RevcTouchDrawable` in `rust/include/revc_touch.h`, and the same values
//! are written into the float array `nativeFrameRead` fills.

/// What a drawable is. Values are part of the Kotlin contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Kind {
    /// Round button: icon if set, else fill+stroke circle with the label.
    CircleButton = 0,
    /// Rectangular button (SKIP, pedals, START), with the label.
    RectButton = 1,
    /// The stick's resting base circle.
    StickBase = 2,
    /// The stick's knob, wherever the finger has dragged it.
    StickKnob = 3,
    /// An editor toolbar button, with the label.
    ToolbarButton = 4,
    /// The yellow selection ring around the edited control.
    SelectionRing = 5,
}

impl Kind {
    /// The raw value that crosses the ABI as a float.
    #[must_use]
    pub fn as_value(self) -> u32 {
        self as u32
    }
}

/// Fixed label ids. The strings only exist on the Kotlin side; changing a
/// wording is a Kotlin-only change, which is why these are ids and not
/// text. Values are part of the Kotlin contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum Label {
    /// No label.
    #[default]
    None = 0,
    /// "OK" (menu confirm).
    Ok = 1,
    /// "BACK" (menu cancel, bound to Triangle).
    Back = 2,
    /// "RUN".
    Run = 3,
    /// "JUMP".
    Jump = 4,
    /// "SHOOT".
    Shoot = 5,
    /// "ENTER".
    Enter = 6,
    /// "EXIT".
    Exit = 7,
    /// "GAS".
    Gas = 8,
    /// "BRAKE".
    Brake = 9,
    /// "PHONE".
    Phone = 10,
    /// "AIM".
    Aim = 11,
    /// "CAM".
    Camera = 12,
    /// "CROUCH".
    Crouch = 13,
    /// "LOOK BEHIND".
    LookBehind = 14,
    /// "SIDE MISSION".
    SideMission = 15,
    /// "HORN".
    Horn = 16,
    /// "RADIO".
    Radio = 17,
    /// "HANDBRAKE".
    Handbrake = 18,
    /// "SHOOT LEFT".
    ShootLeft = 19,
    /// "SHOOT RIGHT".
    ShootRight = 20,
    /// D-pad arrow up.
    ArrowUp = 21,
    /// D-pad arrow down.
    ArrowDown = 22,
    /// D-pad arrow left.
    ArrowLeft = 23,
    /// D-pad arrow right.
    ArrowRight = 24,
    /// The pause glyph.
    Pause = 25,
    /// "SKIP".
    Skip = 26,
    /// The gear glyph (edit entry).
    Gear = 27,
    /// "DONE".
    Done = 28,
    /// "-".
    Minus = 29,
    /// "+".
    Plus = 30,
    /// "A-" (opacity down).
    AlphaDown = 31,
    /// "A+" (opacity up).
    AlphaUp = 32,
    /// "GRID" (snap on).
    Grid = 33,
    /// "GRID" (snap off - same word, drawn dim).
    GridOff = 34,
    /// "RESET".
    Reset = 35,
    /// "ALL" (reset everything).
    ResetAll = 36,
    /// "SURE?" (reset-all armed, second tap confirms).
    Sure = 37,
    /// "FOOT" layout tab.
    TabOnFoot = 38,
    /// "VEH" layout tab.
    TabVehicle = 39,
    /// "MENU" layout tab.
    TabMenu = 40,
}

impl Label {
    /// The raw value that crosses the ABI as a float.
    #[must_use]
    pub fn as_value(self) -> u32 {
        self as u32
    }
}

/// Fixed icon ids, one per `R.drawable.ic_*` the launcher ships. Values are
/// part of the Kotlin contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum Icon {
    /// No icon: plain circle + label.
    #[default]
    None = 0,
    /// ic_run.
    Run = 1,
    /// ic_jump.
    Jump = 2,
    /// ic_shoot.
    Shoot = 3,
    /// ic_enter_vehicle.
    EnterVehicle = 4,
    /// ic_exit_vehicle.
    ExitVehicle = 5,
    /// ic_phone.
    Phone = 6,
    /// ic_aim.
    Aim = 7,
    /// ic_camera.
    Camera = 8,
    /// ic_accelerate.
    Accelerate = 9,
    /// ic_brake.
    Brake = 10,
    /// ic_handbrake.
    Handbrake = 11,
    /// ic_radio.
    Radio = 12,
    /// ic_horn.
    Horn = 13,
}

impl Icon {
    /// The raw value that crosses the ABI as a float.
    #[must_use]
    pub fn as_value(self) -> u32 {
        self as u32
    }
}

/// Toolbar button ids the editor logic uses; gamepad controls keep ids
/// below 100, so a toolbar tap never shadows a button press.
pub mod toolbar {
    /// The always-visible edit toggle (gear / DONE).
    pub const GEAR: u32 = 100;
    /// Scale down.
    pub const SHRINK: u32 = 101;
    /// Scale up.
    pub const GROW: u32 = 102;
    /// Opacity down.
    pub const ALPHA_DOWN: u32 = 103;
    /// Opacity up.
    pub const ALPHA_UP: u32 = 104;
    /// Snap-to-grid toggle.
    pub const GRID: u32 = 105;
    /// Reset the edited layout.
    pub const RESET: u32 = 106;
    /// Reset every layout (second tap confirms).
    pub const RESET_ALL: u32 = 107;
    /// Tab: edit the on-foot layout.
    pub const TAB_ON_FOOT: u32 = 110;
    /// Tab: edit the vehicle layout.
    pub const TAB_VEHICLE: u32 = 111;
    /// Tab: edit the menu layout.
    pub const TAB_MENU: u32 = 112;
}

/// One thing to draw this frame. Drawn back-to-front in frame order.
///
/// `w`/`h` are the bounding box of the hit shape (a circle's diameter);
/// `alpha` is the per-control opacity the editor sets, a multiplier the
/// Kotlin side applies to its own base alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Drawable {
    /// The `Kind` value.
    pub kind: u32,
    /// The control or toolbar id, for tests and debugging.
    pub id: u32,
    /// The `Label` value.
    pub label: u32,
    /// The `Icon` value.
    pub icon: u32,
    /// 1 when the control is held (brighter fill), else 0.
    pub pressed: u32,
    /// 1 when a toolbar item is unavailable/inactive, else 0.
    pub dim: u32,
    /// Center x in pixels.
    pub x: f32,
    /// Center y in pixels.
    pub y: f32,
    /// Bounding width in pixels.
    pub w: f32,
    /// Bounding height in pixels.
    pub h: f32,
    /// Opacity multiplier (0.2..1.0).
    pub alpha: f32,
}

impl Drawable {
    /// A control drawable (button face or stick part). `kind` must match
    /// the shape (circle or rect buttons) or be a stick part.
    #[must_use]
    pub fn control(
        kind: Kind,
        id: u32,
        label: Label,
        icon: Icon,
        shape: crate::layout::Shape,
        pressed: bool,
        alpha: f32,
    ) -> Self {
        let (x, y) = shape.center();
        let (w, h) = shape.size();
        Self {
            kind: kind.as_value(),
            id,
            label: label.as_value(),
            icon: icon.as_value(),
            pressed: u32::from(pressed),
            dim: 0,
            x,
            y,
            w,
            h,
            alpha,
        }
    }

    /// A toolbar button (always a rect, always fully opaque).
    #[must_use]
    pub fn toolbar(id: u32, label: Label, shape: crate::layout::Shape, dim: bool) -> Self {
        Self::control(
            Kind::ToolbarButton,
            id,
            label,
            Icon::None,
            shape,
            false,
            1.0,
        )
        .with_dim(dim)
    }

    fn with_dim(mut self, dim: bool) -> Self {
        self.dim = u32::from(dim);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawable_from_a_circle_shape() {
        let d = Drawable::control(
            Kind::CircleButton,
            1,
            Label::Run,
            Icon::Run,
            crate::layout::Shape::Circle {
                cx: 100.0,
                cy: 200.0,
                r: 30.0,
            },
            true,
            0.9,
        );
        assert_eq!(d.kind, 0);
        assert_eq!(d.id, 1);
        assert_eq!(d.label, Label::Run.as_value());
        assert_eq!(d.icon, Icon::Run.as_value());
        assert_eq!(d.pressed, 1);
        assert_eq!(d.dim, 0);
        assert_eq!((d.x, d.y), (100.0, 200.0));
        assert_eq!((d.w, d.h), (60.0, 60.0));
        assert_eq!(d.alpha, 0.9);
    }

    #[test]
    fn enum_values_are_the_abi_contract() {
        // These numbers are duplicated in revc_touch.h and TouchControlsView.kt;
        // a change here is a breaking change there.
        assert_eq!(Kind::SelectionRing.as_value(), 5);
        assert_eq!(Label::Skip.as_value(), 26);
        assert_eq!(Label::Sure.as_value(), 37);
        assert_eq!(Icon::Horn.as_value(), 13);
        assert_eq!(toolbar::GEAR, 100);
        assert_eq!(toolbar::TAB_MENU, 112);
    }
}
