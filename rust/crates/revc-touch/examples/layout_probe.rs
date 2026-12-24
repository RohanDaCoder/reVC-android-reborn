//! Rust layout probe - prints the same sizes/offsets a C probe against
//! `rust/include/revc_touch.h` produces, so the `#[repr(C)]` twins can be
//! diffed. Run both and compare the output; the offsets only agree
//! between C and Rust for the same platform.

use std::mem::{offset_of, size_of};

use revc_touch::frame::{Drawable, Kind};
use revc_touch::{PadState, MAX_DRAWABLES};

macro_rules! field {
    ($t:ty, $f:ident) => {
        println!(
            "{}.{} = {}",
            stringify!($t),
            stringify!($f),
            offset_of!($t, $f)
        );
    };
}
macro_rules! size {
    ($t:ty) => {
        println!("sizeof({}) = {}", stringify!($t), size_of::<$t>());
    };
}

fn main() {
    println!("MAX_DRAWABLES = {}", MAX_DRAWABLES);

    size!(PadState);
    field!(PadState, left_x);
    field!(PadState, left_y);
    field!(PadState, right_x);
    field!(PadState, right_y);
    field!(PadState, circle);
    field!(PadState, cross);
    field!(PadState, square);
    field!(PadState, triangle);
    field!(PadState, left_shoulder_1);
    field!(PadState, right_shoulder_1);
    field!(PadState, left_shoulder_2);
    field!(PadState, right_shoulder_2);
    field!(PadState, select);
    field!(PadState, start);
    field!(PadState, left_stick_click);
    field!(PadState, right_stick_click);
    field!(PadState, dpad_up);
    field!(PadState, dpad_down);
    field!(PadState, dpad_left);
    field!(PadState, dpad_right);
    field!(PadState, menu_mouse_x);
    field!(PadState, menu_mouse_y);
    field!(PadState, menu_mouse_down);
    field!(PadState, skip_cutscene);

    size!(Drawable);
    field!(Drawable, kind);
    field!(Drawable, id);
    field!(Drawable, label);
    field!(Drawable, icon);
    field!(Drawable, pressed);
    field!(Drawable, dim);
    field!(Drawable, x);
    field!(Drawable, y);
    field!(Drawable, w);
    field!(Drawable, h);
    field!(Drawable, alpha);

    println!("Kind.CircleButton = {}", Kind::CircleButton.as_value());
    println!("Kind.RectButton = {}", Kind::RectButton.as_value());
    println!("Kind.StickBase = {}", Kind::StickBase.as_value());
    println!("Kind.StickKnob = {}", Kind::StickKnob.as_value());
    println!("Kind.ToolbarButton = {}", Kind::ToolbarButton.as_value());
    println!("Kind.SelectionRing = {}", Kind::SelectionRing.as_value());
}
