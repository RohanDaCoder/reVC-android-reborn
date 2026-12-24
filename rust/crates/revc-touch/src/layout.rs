//! Screen geometry, default layouts and per-control customization.
//!
//! The old overlay (TouchControlsView.kt) hard-coded one layout per game
//! context on the Kotlin side and kept user edits in Android
//! SharedPreferences. Both move here: [`default_layout`] reproduces the old
//! placements (minus the removed camera stick - the right half of the anchor
//! math survives only as the face-button cluster position), and [`Custom`]
//! holds the HUD-editor edits, persisted as the small ini file described on
//! [`Layouts`].

use std::collections::BTreeMap;
use std::path::Path;

use crate::frame::{Icon, Label};

/// Game context the engine reports each frame.
///
/// Discriminants match the values the old `nativeGetGameContext()` JNI
/// returned (0 = menu, 1 = on foot, 2 = in vehicle, 3 = cutscene), so the
/// engine keeps pushing the same numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[repr(u8)]
pub enum Context {
    /// Frontend menu.
    Menu = 0,
    /// Walking around.
    #[default]
    OnFoot = 1,
    /// Driving a vehicle.
    Vehicle = 2,
    /// A cutscene is playing.
    Cutscene = 3,
}

impl Context {
    /// The context a `nativeGetGameContext()`-style value selects. Unknown
    /// values fall back to on foot, exactly like the old poller's callers.
    pub fn from_index(index: u8) -> Self {
        match index {
            0 => Context::Menu,
            2 => Context::Vehicle,
            3 => Context::Cutscene,
            _ => Context::OnFoot,
        }
    }

    /// Section name in the layout ini.
    pub fn key(self) -> &'static str {
        match self {
            Context::Menu => "menu",
            Context::OnFoot => "onfoot",
            Context::Vehicle => "vehicle",
            Context::Cutscene => "cutscene",
        }
    }
}

/// The 16 virtual gamepad buttons, by the id the JNI layer has always used
/// (`BTN_*` in TouchControlsView / `nativeSetButton`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum ButtonId {
    Circle = 0,
    Cross = 1,
    Square = 2,
    Triangle = 3,
    LeftShoulder1 = 4,
    RightShoulder1 = 5,
    LeftShoulder2 = 6,
    RightShoulder2 = 7,
    Select = 8,
    Start = 9,
    LeftStickClick = 10,
    RightStickClick = 11,
    DPadUp = 12,
    DPadDown = 13,
    DPadLeft = 14,
    DPadRight = 15,
}

impl ButtonId {
    /// The button a `BTN_*` JNI value selects, or `None` for unknown ids
    /// (the old C++ switch ignored those too).
    #[must_use]
    pub fn from_index(index: u8) -> Option<Self> {
        match index {
            0 => Some(ButtonId::Circle),
            1 => Some(ButtonId::Cross),
            2 => Some(ButtonId::Square),
            3 => Some(ButtonId::Triangle),
            4 => Some(ButtonId::LeftShoulder1),
            5 => Some(ButtonId::RightShoulder1),
            6 => Some(ButtonId::LeftShoulder2),
            7 => Some(ButtonId::RightShoulder2),
            8 => Some(ButtonId::Select),
            9 => Some(ButtonId::Start),
            10 => Some(ButtonId::LeftStickClick),
            11 => Some(ButtonId::RightStickClick),
            12 => Some(ButtonId::DPadUp),
            13 => Some(ButtonId::DPadDown),
            14 => Some(ButtonId::DPadLeft),
            15 => Some(ButtonId::DPadRight),
            _ => None,
        }
    }
}

/// A movable control of the overlay: one of the buttons, or the movement
/// stick. The camera used to be a second stick; it was removed - any
/// finger that lands on empty screen space now drives the camera
/// directly, so there is no camera control to select or edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControlId {
    /// One of the 16 virtual buttons.
    Button(ButtonId),
    /// The movement stick.
    LeftStick,
}

impl ControlId {
    /// Stable key of the control in the layout ini.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            ControlId::Button(ButtonId::Circle) => "btn0",
            ControlId::Button(ButtonId::Cross) => "btn1",
            ControlId::Button(ButtonId::Square) => "btn2",
            ControlId::Button(ButtonId::Triangle) => "btn3",
            ControlId::Button(ButtonId::LeftShoulder1) => "btn4",
            ControlId::Button(ButtonId::RightShoulder1) => "btn5",
            ControlId::Button(ButtonId::LeftShoulder2) => "btn6",
            ControlId::Button(ButtonId::RightShoulder2) => "btn7",
            ControlId::Button(ButtonId::Select) => "btn8",
            ControlId::Button(ButtonId::Start) => "btn9",
            ControlId::Button(ButtonId::LeftStickClick) => "btn10",
            ControlId::Button(ButtonId::RightStickClick) => "btn11",
            ControlId::Button(ButtonId::DPadUp) => "btn12",
            ControlId::Button(ButtonId::DPadDown) => "btn13",
            ControlId::Button(ButtonId::DPadLeft) => "btn14",
            ControlId::Button(ButtonId::DPadRight) => "btn15",
            ControlId::LeftStick => "stickL",
        }
    }
}

/// View size plus the display-cutout safe area, in pixels, as the launcher
/// reports them through `set_screen`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Screen {
    /// View width in pixels.
    pub width: f32,
    /// View height in pixels.
    pub height: f32,
    /// Safe-inset left (cutout side) in pixels.
    pub safe_left: f32,
    /// Safe-inset top in pixels.
    pub safe_top: f32,
    /// Safe-inset right in pixels.
    pub safe_right: f32,
    /// Safe-inset bottom in pixels.
    pub safe_bottom: f32,
}

impl Screen {
    /// Everything scales off the smaller screen edge, like the old
    /// `min(viewWidth, viewHeight)` in layoutControls().
    fn unit(self) -> f32 {
        self.width.min(self.height).max(0.0)
    }

    /// Usable area inside the safe insets.
    #[must_use]
    pub fn area(self) -> Area {
        Area {
            left: self.safe_left,
            top: self.safe_top,
            right: (self.width - self.safe_right).max(self.safe_left),
            bottom: (self.height - self.safe_bottom).max(self.safe_top),
        }
    }

    /// 6% of the unit edge, the old `margin`.
    #[must_use]
    pub fn margin(self) -> f32 {
        self.unit() * 0.06
    }

    /// 15% of the unit edge, the old `baseRadius` every control derived
    /// from. Also the deflection scale of the full-screen look drag.
    #[must_use]
    pub fn base_radius(self) -> f32 {
        self.unit() * 0.15
    }
}

/// The usable screen rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    /// Left edge (safe inset).
    pub left: f32,
    /// Top edge (safe inset).
    pub top: f32,
    /// Right edge (width minus safe inset).
    pub right: f32,
    /// Bottom edge (height minus safe inset).
    pub bottom: f32,
}

impl Area {
    /// Horizontal center of the area.
    #[must_use]
    pub fn center_x(self) -> f32 {
        (self.left + self.right) / 2.0
    }
}

/// Hit shape of a placed control, in screen pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// Circle with center and radius.
    Circle {
        /// Center x.
        cx: f32,
        /// Center y.
        cy: f32,
        /// Radius.
        r: f32,
    },
    /// Axis-aligned rectangle.
    Rect {
        /// Left edge.
        left: f32,
        /// Top edge.
        top: f32,
        /// Right edge.
        right: f32,
        /// Bottom edge.
        bottom: f32,
    },
}

impl Shape {
    /// Whether a touch at (x, y) is inside the shape.
    #[must_use]
    pub fn contains(self, x: f32, y: f32) -> bool {
        match self {
            Shape::Circle { cx, cy, r } => {
                let dx = x - cx;
                let dy = y - cy;
                dx * dx + dy * dy <= r * r
            }
            Shape::Rect {
                left,
                top,
                right,
                bottom,
            } => x >= left && x <= right && y >= top && y <= bottom,
        }
    }

    /// Shape center, for selection rings and snapping.
    #[must_use]
    pub fn center(self) -> (f32, f32) {
        match self {
            Shape::Circle { cx, cy, .. } => (cx, cy),
            Shape::Rect {
                left,
                top,
                right,
                bottom,
            } => ((left + right) / 2.0, (top + bottom) / 2.0),
        }
    }

    /// Bounding-box size (width, height), for drawing.
    #[must_use]
    pub fn size(self) -> (f32, f32) {
        match self {
            Shape::Circle { r, .. } => (r * 2.0, r * 2.0),
            Shape::Rect {
                left,
                top,
                right,
                bottom,
            } => (right - left, bottom - top),
        }
    }

    /// The shape translated by (dx, dy).
    #[must_use]
    pub fn offset(self, dx: f32, dy: f32) -> Self {
        match self {
            Shape::Circle { cx, cy, r } => Shape::Circle {
                cx: cx + dx,
                cy: cy + dy,
                r,
            },
            Shape::Rect {
                left,
                top,
                right,
                bottom,
            } => Shape::Rect {
                left: left + dx,
                top: top + dy,
                right: right + dx,
                bottom: bottom + dy,
            },
        }
    }

    /// The shape scaled about its center (the editor's resize).
    #[must_use]
    pub fn scaled(self, factor: f32) -> Self {
        match self {
            Shape::Circle { cx, cy, r } => Shape::Circle {
                cx,
                cy,
                r: r * factor,
            },
            Shape::Rect {
                left,
                top,
                right,
                bottom,
            } => {
                let cx = (left + right) / 2.0;
                let cy = (top + bottom) / 2.0;
                Shape::Rect {
                    left: cx - (cx - left) * factor,
                    top: cy - (cy - top) * factor,
                    right: cx + (right - cx) * factor,
                    bottom: cy + (bottom - cy) * factor,
                }
            }
        }
    }
}

/// One visible control: hit shape plus what the Kotlin side draws on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Hit shape and draw bounds.
    pub shape: Shape,
    /// Label id (strings live on the Kotlin side).
    pub label: Label,
    /// Icon id, drawn instead of the plain circle when set.
    pub icon: Icon,
}

/// The movement stick as placed by a layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickPlacement {
    /// Resting center of the base circle.
    pub cx: f32,
    /// Resting center y.
    pub cy: f32,
    /// Base circle radius; also the gesture deflection scale.
    pub radius: f32,
    /// Knob radius.
    pub knob: f32,
}

impl StickPlacement {
    /// Whether a touch lands on the stick. 25% more generous than the
    /// drawn circle, like the old `within()` - buttons win ties because
    /// they are hit-tested first.
    #[must_use]
    pub fn within_grab(self, x: f32, y: f32) -> bool {
        let dx = x - self.cx;
        let dy = y - self.cy;
        let r = self.radius * 1.25;
        dx * dx + dy * dy <= r * r
    }
}

/// The controls shown in one context, in draw order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    /// The movement stick, when the context shows one.
    pub left_stick: Option<StickPlacement>,
    /// Visible buttons, in draw order.
    pub buttons: Vec<(ButtonId, Placement)>,
}

impl Layout {
    /// The first button whose hit shape contains the point (buttons win
    /// ties over the stick because they are checked first).
    #[must_use]
    pub fn hit_button(&self, x: f32, y: f32) -> Option<ButtonId> {
        self.buttons
            .iter()
            .find(|(_, p)| p.shape.contains(x, y))
            .map(|(id, _)| *id)
    }

    /// The control (button or stick) under the point, for the editor's
    /// selection. Buttons are checked before the stick, like gameplay.
    #[must_use]
    pub fn hit_control(&self, x: f32, y: f32) -> Option<ControlId> {
        if let Some(button) = self.hit_button(x, y) {
            return Some(ControlId::Button(button));
        }
        match self.left_stick {
            Some(stick) if stick.within_grab(x, y) => Some(ControlId::LeftStick),
            _ => None,
        }
    }
}

/// Face-button cluster anchor: the bottom-right corner where the camera
/// stick used to rest. The stick is gone, but the buttons keep the spot -
/// it is where thumbs expect the action cluster.
fn face_anchor(area: Area, margin: f32, base_radius: f32) -> (f32, f32) {
    (
        area.right - margin - base_radius,
        area.bottom - margin - base_radius,
    )
}

fn circle(cx: f32, cy: f32, r: f32, label: Label, icon: Icon) -> Placement {
    Placement {
        shape: Shape::Circle { cx, cy, r },
        label,
        icon,
    }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32, label: Label) -> Placement {
    Placement {
        shape: Shape::Rect {
            left,
            top,
            right,
            bottom,
        },
        label,
        icon: Icon::None,
    }
}

/// The default layout for a context, derived only from the screen - a pure
/// function, so the editor can always compute the untouched baseline.
///
/// Ported from the old Kotlin `layoutOnFoot` / `layoutVehicle` /
/// `layoutMenu` / `layoutCutscene`, with the camera stick deleted: empty
/// screen space is the camera control now.
#[must_use]
pub fn default_layout(context: Context, screen: Screen, long_night: bool) -> Layout {
    let area = screen.area();
    let margin = screen.margin();
    let base_radius = screen.base_radius();
    let mut layout = Layout::default();

    let mut place = |id, placement: Placement| {
        layout.buttons.push((id, placement));
    };

    match context {
        Context::Menu => {
            // D-Pad cross, bottom-left. Diagonal neighbors are the tight
            // fit: spread must clear dR*sqrt(2), so 1.75*dR.
            let d_cx = area.left + margin + base_radius * 1.1;
            let d_cy = area.bottom - margin - base_radius * 1.1;
            let d_r = base_radius * 0.36;
            let spread = d_r * 1.75;
            place(
                ButtonId::DPadUp,
                circle(d_cx, d_cy - spread, d_r, Label::ArrowUp, Icon::None),
            );
            place(
                ButtonId::DPadDown,
                circle(d_cx, d_cy + spread, d_r, Label::ArrowDown, Icon::None),
            );
            place(
                ButtonId::DPadLeft,
                circle(d_cx - spread, d_cy, d_r, Label::ArrowLeft, Icon::None),
            );
            place(
                ButtonId::DPadRight,
                circle(d_cx + spread, d_cy, d_r, Label::ArrowRight, Icon::None),
            );

            // Confirm/cancel: this game binds "back" to Triangle.
            let (f_cx, f_cy) = face_anchor(area, margin, base_radius);
            place(
                ButtonId::Cross,
                circle(f_cx, f_cy + d_r * 1.9, d_r * 1.3, Label::Ok, Icon::None),
            );
            place(
                ButtonId::Triangle,
                circle(f_cx, f_cy - d_r * 1.9, d_r * 1.3, Label::Back, Icon::None),
            );

            let mid_x = area.center_x();
            place(
                ButtonId::Start,
                rect(
                    mid_x - base_radius * 0.6,
                    area.top + margin,
                    mid_x + base_radius * 0.6,
                    area.top + margin + base_radius * 0.5,
                    Label::Pause,
                ),
            );
        }
        Context::Cutscene => {
            // One big skip button, bottom-right.
            let w = screen.width * 0.2;
            let h = screen.height * 0.09;
            let right = area.right - screen.width * 0.04;
            let bottom = area.bottom - screen.height * 0.05;
            place(
                ButtonId::Cross,
                rect(right - w, bottom - h, right, bottom, Label::Skip),
            );
        }
        Context::OnFoot | Context::Vehicle => {
            layout.left_stick = Some(StickPlacement {
                cx: area.left + margin + base_radius,
                cy: area.bottom - margin - base_radius,
                radius: base_radius,
                knob: base_radius * 0.45,
            });

            let (face_cx, _face_cy) = face_anchor(area, margin, base_radius);
            let stick_cx = area.left + margin + base_radius;
            let stick_cy = area.bottom - margin - base_radius;

            if context == Context::OnFoot {
                // Face diamond where the camera stick used to be.
                let face_cy = stick_cy;
                let btn_r = base_radius * 0.34;
                let spread = btn_r * 1.7;
                place(
                    ButtonId::Triangle,
                    circle(
                        face_cx,
                        face_cy - spread,
                        btn_r,
                        Label::Enter,
                        Icon::EnterVehicle,
                    ),
                );
                place(
                    ButtonId::Cross,
                    circle(face_cx, face_cy + spread, btn_r, Label::Run, Icon::Run),
                );
                place(
                    ButtonId::Square,
                    circle(face_cx - spread, face_cy, btn_r, Label::Jump, Icon::Jump),
                );
                place(
                    ButtonId::Circle,
                    circle(face_cx + spread, face_cy, btn_r, Label::Shoot, Icon::Shoot),
                );

                // Shoulders, in a row above the left stick.
                let sh_r = base_radius * 0.3;
                let sh_gap = sh_r * 2.5;
                let row_y = stick_cy - base_radius * 2.05;
                place(
                    ButtonId::LeftShoulder2,
                    circle(
                        stick_cx - sh_gap * 1.5,
                        row_y,
                        sh_r,
                        Label::ShootLeft,
                        Icon::None,
                    ),
                );
                place(
                    ButtonId::LeftShoulder1,
                    circle(
                        stick_cx - sh_gap * 0.5,
                        row_y,
                        sh_r,
                        Label::Phone,
                        Icon::Phone,
                    ),
                );
                place(
                    ButtonId::RightShoulder1,
                    circle(stick_cx + sh_gap * 0.5, row_y, sh_r, Label::Aim, Icon::Aim),
                );
                place(
                    ButtonId::RightShoulder2,
                    circle(
                        stick_cx + sh_gap * 1.5,
                        row_y,
                        sh_r,
                        Label::ShootRight,
                        Icon::None,
                    ),
                );

                place(
                    ButtonId::LeftStickClick,
                    circle(
                        stick_cx,
                        row_y - sh_r * 2.2,
                        sh_r,
                        Label::Crouch,
                        Icon::None,
                    ),
                );

                // Long Night edition only: its NPC dialogue prompts read a
                // keyboard-bound yes/no choice the PS2 build auto-detects
                // as D-Pad left/right.
                if long_night {
                    place(
                        ButtonId::DPadLeft,
                        circle(
                            stick_cx - sh_r * 2.6,
                            row_y - sh_r * 2.2,
                            sh_r,
                            Label::ArrowLeft,
                            Icon::None,
                        ),
                    );
                    place(
                        ButtonId::DPadRight,
                        circle(
                            stick_cx + sh_r * 2.6,
                            row_y - sh_r * 2.2,
                            sh_r,
                            Label::ArrowRight,
                            Icon::None,
                        ),
                    );
                }

                place(
                    ButtonId::RightStickClick,
                    circle(
                        face_cx,
                        face_cy - spread - btn_r * 1.9,
                        sh_r,
                        Label::LookBehind,
                        Icon::None,
                    ),
                );
            } else {
                // Big gas/brake pedals to the left of the face cluster.
                let pedal_w = base_radius * 0.9;
                let pedal_h = base_radius;
                let px = face_cx - base_radius * 2.1;
                place(
                    ButtonId::Cross,
                    rect(
                        px - pedal_w / 2.0,
                        area.bottom - margin - pedal_h,
                        px + pedal_w / 2.0,
                        area.bottom - margin,
                        Label::Gas,
                    )
                    .with_icon(Icon::Accelerate),
                );
                place(
                    ButtonId::Square,
                    rect(
                        px - pedal_w / 2.0,
                        area.bottom - margin - pedal_h * 2.1,
                        px + pedal_w / 2.0,
                        area.bottom - margin - pedal_h * 1.1,
                        Label::Brake,
                    )
                    .with_icon(Icon::Brake),
                );

                let btn_r = base_radius * 0.32;
                let face_cy = stick_cy - base_radius * 2.1;
                place(
                    ButtonId::Triangle,
                    circle(
                        face_cx,
                        face_cy - btn_r * 1.6,
                        btn_r,
                        Label::Exit,
                        Icon::ExitVehicle,
                    ),
                );
                place(
                    ButtonId::Circle,
                    circle(
                        face_cx,
                        face_cy + btn_r * 1.6,
                        btn_r,
                        Label::Shoot,
                        Icon::Shoot,
                    ),
                );

                let sh_r = base_radius * 0.3;
                let sh_gap = sh_r * 2.5;
                let row_y = stick_cy - base_radius * 1.9;
                place(
                    ButtonId::LeftShoulder2,
                    circle(
                        stick_cx - sh_gap * 1.5,
                        row_y,
                        sh_r,
                        Label::ShootLeft,
                        Icon::None,
                    ),
                );
                place(
                    ButtonId::LeftShoulder1,
                    circle(
                        stick_cx - sh_gap * 0.5,
                        row_y,
                        sh_r,
                        Label::Radio,
                        Icon::Radio,
                    ),
                );
                place(
                    ButtonId::RightShoulder1,
                    circle(
                        stick_cx + sh_gap * 0.5,
                        row_y,
                        sh_r,
                        Label::Handbrake,
                        Icon::Handbrake,
                    ),
                );
                place(
                    ButtonId::RightShoulder2,
                    circle(
                        stick_cx + sh_gap * 1.5,
                        row_y,
                        sh_r,
                        Label::ShootRight,
                        Icon::None,
                    ),
                );
                place(
                    ButtonId::LeftStickClick,
                    circle(stick_cx, row_y - sh_r * 2.2, sh_r, Label::Horn, Icon::Horn),
                );
                place(
                    ButtonId::RightStickClick,
                    circle(
                        face_cx,
                        face_cy - btn_r * 1.6 - sh_r * 2.2,
                        sh_r,
                        Label::SideMission,
                        Icon::None,
                    ),
                );
            }

            // Select (camera view), top area but clear of the radar
            // (roughly the left 21% of the screen).
            let cam_r = base_radius * 0.32;
            let cam_cx =
                (area.left + margin + cam_r).max(area.left + (area.right - area.left) * 0.24);
            place(
                ButtonId::Select,
                circle(
                    cam_cx,
                    area.top + margin + cam_r,
                    cam_r,
                    Label::Camera,
                    Icon::Camera,
                ),
            );

            // Start (pause), top-right.
            place(
                ButtonId::Start,
                rect(
                    area.right - margin - base_radius * 0.7,
                    area.top + margin,
                    area.right - margin,
                    area.top + margin + base_radius * 0.35,
                    Label::Pause,
                ),
            );
        }
    }
    layout
}

impl Placement {
    fn with_icon(self, icon: Icon) -> Self {
        Self { icon, ..self }
    }
}

/// HUD-editor customization of one control in one context.
///
/// The old editor stored `dx`/`dy`/`scale` per (context, control) in
/// SharedPreferences; `alpha` is new (the advanced editor's per-control
/// opacity).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Custom {
    /// Offset from the default position.
    pub dx: f32,
    /// Offset from the default position.
    pub dy: f32,
    /// Size scale about the default center.
    pub scale: f32,
    /// Fill-opacity multiplier.
    pub alpha: f32,
}

impl Default for Custom {
    fn default() -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            scale: 1.0,
            alpha: 1.0,
        }
    }
}

impl Custom {
    /// Customization with every field clamped into its legal range, used
    /// both when loading a file and when the editor nudges a value, so a
    /// hand-edited ini can never produce an unusable control.
    #[must_use]
    pub fn clamped(dx: f32, dy: f32, scale: f32, alpha: f32) -> Self {
        Self {
            dx,
            dy,
            scale: scale.clamp(Self::MIN_SCALE, Self::MAX_SCALE),
            alpha: alpha.clamp(Self::MIN_ALPHA, Self::MAX_ALPHA),
        }
    }

    /// Smallest editor scale (the old `MIN_SCALE`).
    pub const MIN_SCALE: f32 = 0.5;
    /// Largest editor scale (the old `MAX_SCALE`).
    pub const MAX_SCALE: f32 = 1.8;
    /// Smallest editor opacity.
    pub const MIN_ALPHA: f32 = 0.2;
    /// Largest editor opacity.
    pub const MAX_ALPHA: f32 = 1.0;
    /// One stepper press of the scale +/-.
    pub const SCALE_STEP: f32 = 0.1;
    /// One stepper press of the opacity +/-.
    pub const ALPHA_STEP: f32 = 0.1;
}

/// Per-context, per-control customizations, persisted as an ini file the
/// user can also hand-edit or share:
///
/// ```text
/// # reVC touch HUD layout - generated by the in-game HUD editor; safe to delete.
/// [onfoot]
/// btn3 = -12.00 4.00 1.00 0.90
/// stickL = 0.00 0.00 1.20 0.80
/// ```
///
/// Each value line is `dx dy scale alpha`. The cutscene layout (one skip
/// button) is deliberately not editable and has no section.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layouts {
    custom: BTreeMap<(Context, ControlId), Custom>,
}

impl Layouts {
    /// The customization of a control, or the default (no change).
    #[must_use]
    pub fn get(&self, context: Context, control: ControlId) -> Custom {
        self.custom
            .get(&(context, control))
            .copied()
            .unwrap_or_default()
    }

    /// Overwrites one control's customization.
    pub fn set(&mut self, context: Context, control: ControlId, custom: Custom) {
        if custom == Custom::default() {
            self.custom.remove(&(context, control));
        } else {
            self.custom.insert((context, control), custom);
        }
    }

    /// Drops every edit of one context (the editor's RESET).
    pub fn clear_context(&mut self, context: Context) {
        self.custom.retain(|(ctx, _), _| *ctx != context);
    }

    /// Drops every edit (the editor's RESET ALL).
    pub fn clear_all(&mut self) {
        self.custom.clear();
    }

    /// The control placement for a context with its customization applied
    /// (position offset, size scale), plus the alpha multiplier.
    #[must_use]
    pub fn effective_placement(
        &self,
        context: Context,
        control: ControlId,
        screen: Screen,
        long_night: bool,
    ) -> Option<(Placement, f32)> {
        let layout = default_layout(context, screen, long_night);
        let custom = self.get(context, control);
        match control {
            ControlId::LeftStick => layout.left_stick.map(|stick| {
                let placement = Placement {
                    shape: Shape::Circle {
                        cx: stick.cx + custom.dx,
                        cy: stick.cy + custom.dy,
                        r: stick.radius * custom.scale,
                    },
                    label: Label::None,
                    icon: Icon::None,
                };
                (placement, custom.alpha)
            }),
            ControlId::Button(id) => {
                layout
                    .buttons
                    .iter()
                    .find(|(b, _)| *b == id)
                    .map(|(_, placement)| {
                        let shape = placement
                            .shape
                            .offset(custom.dx, custom.dy)
                            .scaled(custom.scale);
                        (
                            Placement {
                                shape,
                                label: placement.label,
                                icon: placement.icon,
                            },
                            custom.alpha,
                        )
                    })
            }
        }
    }

    /// The whole layout of a context with customizations applied. The stick
    /// radius/knob the gesture math uses come back scaled with it.
    #[must_use]
    pub fn effective_layout(&self, context: Context, screen: Screen, long_night: bool) -> Layout {
        let mut layout = default_layout(context, screen, long_night);
        if let Some(stick) = layout.left_stick {
            let custom = self.get(context, ControlId::LeftStick);
            layout.left_stick = Some(StickPlacement {
                cx: stick.cx + custom.dx,
                cy: stick.cy + custom.dy,
                radius: stick.radius * custom.scale,
                knob: stick.knob * custom.scale,
            });
        }
        for (id, placement) in &mut layout.buttons {
            let custom = self.get(context, ControlId::Button(*id));
            placement.shape = placement
                .shape
                .offset(custom.dx, custom.dy)
                .scaled(custom.scale);
        }
        layout
    }

    /// Parses the ini text. Lenient by design: unknown sections, keys or
    /// value counts are skipped, so a truncated or hand-edited file loads
    /// whatever is intact (the old SharedPreferences were atomic).
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut out = Self::default();
        let mut context: Option<Context> = None;
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                context = match name.trim() {
                    "menu" => Some(Context::Menu),
                    "onfoot" => Some(Context::OnFoot),
                    "vehicle" => Some(Context::Vehicle),
                    _ => None,
                };
                continue;
            }
            let Some((key, values)) = line.split_once('=') else {
                continue;
            };
            let Some(context) = context else {
                continue;
            };
            let control = if key.trim() == "stickL" {
                Some(ControlId::LeftStick)
            } else {
                key.trim()
                    .strip_prefix("btn")
                    .and_then(|n| n.trim().parse::<u8>().ok())
                    .and_then(ButtonId::from_index)
                    .map(ControlId::Button)
            };
            let mut value = values
                .split_whitespace()
                .filter_map(|t| t.parse::<f32>().ok());
            if let (Some(control), Some(dx), Some(dy), Some(scale), Some(alpha)) = (
                control,
                value.next(),
                value.next(),
                value.next(),
                value.next(),
            ) {
                out.set(context, control, Custom::clamped(dx, dy, scale, alpha));
            }
        }
        out
    }

    /// Serializes to the ini text (deterministic order: contexts then
    /// control keys).
    #[must_use]
    pub fn serialize(&self) -> String {
        let mut out = String::from(
            "# reVC touch HUD layout - generated by the in-game HUD editor; safe to delete.\n",
        );
        for context in [Context::Menu, Context::OnFoot, Context::Vehicle] {
            let entries: Vec<_> = self
                .custom
                .iter()
                .filter(|((ctx, _), _)| *ctx == context)
                .collect();
            if entries.is_empty() {
                continue;
            }
            out.push_str(&format!("[{}]\n", context.key()));
            for ((_, control), custom) in entries {
                out.push_str(&format!(
                    "{} = {:.2} {:.2} {:.2} {:.2}\n",
                    control.key(),
                    custom.dx,
                    custom.dy,
                    custom.scale,
                    custom.alpha
                ));
            }
        }
        out
    }

    /// Loads from a layout file; a missing or unreadable file yields the
    /// untouched defaults.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    /// Writes the layout file.
    ///
    /// # Errors
    /// Whatever `std::fs::write` reports; the editor treats saving as
    /// best-effort.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, self.serialize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Screen {
        Screen {
            width: 1280.0,
            height: 720.0,
            ..Screen::default()
        }
    }

    #[test]
    fn context_indices_round_trip() {
        for (index, context) in [
            (0, Context::Menu),
            (1, Context::OnFoot),
            (2, Context::Vehicle),
            (3, Context::Cutscene),
        ] {
            assert_eq!(Context::from_index(index), context);
        }
        assert_eq!(Context::from_index(9), Context::OnFoot);
    }

    #[test]
    fn button_ids_match_the_jni_contract() {
        for index in 0..16 {
            assert_eq!(ButtonId::from_index(index).map(|b| b as u8), Some(index));
        }
        assert_eq!(ButtonId::from_index(16), None);
    }

    #[test]
    fn on_foot_default_covers_the_action_controls() {
        let layout = default_layout(Context::OnFoot, screen(), false);
        assert!(layout.left_stick.is_some());
        let ids: Vec<u8> = layout.buttons.iter().map(|(b, _)| *b as u8).collect();
        for expected in [
            ButtonId::Cross,
            ButtonId::Square,
            ButtonId::Circle,
            ButtonId::Triangle,
            ButtonId::LeftShoulder1,
            ButtonId::RightShoulder1,
            ButtonId::LeftShoulder2,
            ButtonId::RightShoulder2,
            ButtonId::LeftStickClick,
            ButtonId::RightStickClick,
            ButtonId::Select,
            ButtonId::Start,
        ] {
            assert!(
                ids.contains(&(expected as u8)),
                "on-foot layout is missing {expected:?}"
            );
        }
        // No camera stick anywhere: empty screen space is the camera now.
        assert_eq!(
            layout
                .buttons
                .iter()
                .filter(|(b, _)| matches!(
                    b,
                    ButtonId::DPadUp
                        | ButtonId::DPadDown
                        | ButtonId::DPadLeft
                        | ButtonId::DPadRight
                ))
                .count(),
            0
        );
    }

    #[test]
    fn long_night_edition_adds_the_dialogue_dpad() {
        let plain = default_layout(Context::OnFoot, screen(), false);
        let long_night = default_layout(Context::OnFoot, screen(), true);
        let count = |l: &Layout| {
            l.buttons
                .iter()
                .filter(|(b, _)| matches!(b, ButtonId::DPadLeft | ButtonId::DPadRight))
                .count()
        };
        assert_eq!(count(&plain), 0);
        assert_eq!(count(&long_night), 2);
    }

    #[test]
    fn menu_default_is_dpads_and_confirm_only() {
        let layout = default_layout(Context::Menu, screen(), false);
        assert!(layout.left_stick.is_none());
        assert_eq!(layout.buttons.len(), 7);
    }

    #[test]
    fn cutscene_default_is_a_single_skip_button() {
        let layout = default_layout(Context::Cutscene, screen(), false);
        assert!(layout.left_stick.is_none());
        assert_eq!(layout.buttons.len(), 1);
        assert_eq!(layout.buttons[0].0, ButtonId::Cross);
        assert_eq!(layout.buttons[0].1.label, Label::Skip);
    }

    #[test]
    fn buttons_win_ties_over_the_stick() {
        let mut layout = default_layout(Context::OnFoot, screen(), false);
        let stick = layout.left_stick.unwrap();
        // Drop a button dead center on the stick: hit_control must pick it.
        layout.buttons.insert(
            0,
            (
                ButtonId::Start,
                circle(stick.cx, stick.cy, stick.radius, Label::Pause, Icon::None),
            ),
        );
        let hit = layout.hit_control(stick.cx, stick.cy);
        assert_eq!(hit, Some(ControlId::Button(ButtonId::Start)));
    }

    #[test]
    fn customization_moves_scales_and_shades() {
        let mut layouts = Layouts::default();
        let custom = Custom::clamped(-10.0, 20.0, 1.2, 0.5);
        layouts.set(Context::OnFoot, ControlId::Button(ButtonId::Cross), custom);
        let screen = screen();
        let plain = default_layout(Context::OnFoot, screen, false);
        let (plain_placement, _) = plain
            .buttons
            .iter()
            .find(|(b, _)| *b == ButtonId::Cross)
            .map(|(b, p)| (*b as u8, *p))
            .unwrap();
        let _ = plain_placement;
        let (moved, alpha) = layouts
            .effective_placement(
                Context::OnFoot,
                ControlId::Button(ButtonId::Cross),
                screen,
                false,
            )
            .unwrap();
        assert_eq!(alpha, 0.5);
        let (base_cx, base_cy) = {
            let layout = default_layout(Context::OnFoot, screen, false);
            let p = layout
                .buttons
                .iter()
                .find(|(b, _)| *b == ButtonId::Cross)
                .unwrap();
            p.1.shape.center()
        };
        let (cx, cy) = moved.shape.center();
        let (dx, dy) = (cx - base_cx, cy - base_cy);
        assert!((dx + 10.0).abs() < 1e-3, "dx {dx}");
        assert!((dy - 20.0).abs() < 1e-3, "dy {dy}");
    }

    #[test]
    fn default_customizations_are_not_stored() {
        let mut layouts = Layouts::default();
        layouts.set(Context::OnFoot, ControlId::LeftStick, Custom::default());
        assert!(layouts.custom.is_empty());
    }

    #[test]
    fn ini_round_trip_and_leniency() {
        let mut layouts = Layouts::default();
        layouts.set(
            Context::OnFoot,
            ControlId::Button(ButtonId::Circle),
            Custom::clamped(1.5, -2.0, 1.1, 0.9),
        );
        layouts.set(
            Context::Vehicle,
            ControlId::LeftStick,
            Custom::clamped(0.0, 0.0, 1.25, 0.8),
        );
        let text = layouts.serialize();
        let back = Layouts::parse(&text);
        assert_eq!(back, layouts);

        // Garbage lines, unknown sections and truncated values are skipped.
        let noisy = "# comment\n[onfoot]\nbtn0 = 1.5 -2.0 1.1 0.9\nbtnXX = 1 2 3 4\nbtn1 = 1.0\n[bogus]\nbtn0 = 9.0 9.0 9.0 9.0\n[vehicle]\nstickL = 0.00 0.00 1.25 0.80\n";
        let parsed = Layouts::parse(noisy);
        assert_eq!(
            parsed.get(Context::OnFoot, ControlId::Button(ButtonId::Circle)),
            Custom::clamped(1.5, -2.0, 1.1, 0.9)
        );
        assert_eq!(
            parsed.get(Context::Vehicle, ControlId::LeftStick),
            Custom::clamped(0.0, 0.0, 1.25, 0.8)
        );
        assert_eq!(
            parsed.get(Context::Menu, ControlId::Button(ButtonId::Circle)),
            Custom::default()
        );
    }

    #[test]
    fn clamping_keeps_hand_edited_files_usable() {
        assert_eq!(
            Custom::clamped(0.0, 0.0, 9.0, 0.05).scale,
            Custom::MAX_SCALE
        );
        assert_eq!(
            Custom::clamped(0.0, 0.0, 0.01, 0.05).alpha,
            Custom::MIN_ALPHA
        );
    }
}
