//! End-to-end tests of the touch overlay through the public API - the
//! same flows the JNI shims drive on the device.

use std::path::PathBuf;

use revc_touch::editor::toolbar; // the toolbar() builder function
use revc_touch::frame::toolbar; // the toolbar id module (toolbar::GEAR)
use revc_touch::frame::{Kind, Label};
use revc_touch::gesture::Role;
use revc_touch::layout::{ButtonId, Context, ControlId, Custom};
use revc_touch::{PadState, Touch};

fn temp_ini(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("revc-touch-it-{}-{}", std::process::id(), tag));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("touchhud.ini");
    std::fs::remove_file(&path).ok();
    path
}

/// The center of the Cross button as currently placed in `context`.
fn cross_center(t: &Touch, context: Context) -> (f32, f32) {
    t.layouts
        .effective_layout(context, t.screen, t.long_night)
        .buttons
        .iter()
        .find(|(b, _)| *b == ButtonId::Cross)
        .unwrap()
        .1
        .shape
        .center()
}

fn gear_center(t: &Touch) -> (f32, f32) {
    toolbar(t)
        .into_iter()
        .find(|i| i.id == toolbar::GEAR)
        .unwrap()
        .shape
        .center()
}

#[test]
fn the_whole_overlay_has_no_camera_stick_any_more() {
    let mut t = Touch::new(None, false);
    t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
    for context in [
        Context::Menu,
        Context::OnFoot,
        Context::Vehicle,
        Context::Cutscene,
    ] {
        t.set_context(context);
        let frame = t.frame();
        assert!(
            frame.iter().all(|d| d.id != 17),
            "{context:?} has no right-stick drawable"
        );
        // Stick drawables only ever appear as the movement stick (id 16)
        // in the contexts that show one.
        for d in frame.iter().filter(|d| {
            d.kind == Kind::StickBase.as_value() || d.kind == Kind::StickKnob.as_value()
        }) {
            assert_eq!(d.id, 16);
            assert!(
                context == Context::OnFoot || context == Context::Vehicle,
                "only the on-foot and vehicle layouts carry a movement stick"
            );
        }
        assert!(context != Context::OnFoot || frame.iter().any(|d| d.id == 16));
    }
}

#[test]
fn a_full_foot_fight_round() {
    let mut t = Touch::new(None, false);
    t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
    t.set_context(Context::OnFoot);

    // Walk with the stick, look with the screen, fire with Circle.
    let stick = t
        .layouts
        .effective_layout(Context::OnFoot, t.screen, false)
        .left_stick
        .unwrap();
    t.pointer_down(0, stick.cx, stick.cy);
    t.pointer_move(0, stick.cx, stick.cy - stick.radius); // full up
    let (cx, cy) = cross_center(&t, Context::OnFoot);
    let _ = (cx, cy);
    let circle = t
        .layouts
        .effective_layout(Context::OnFoot, t.screen, false)
        .buttons
        .iter()
        .find(|(b, _)| *b == ButtonId::Circle)
        .unwrap()
        .1
        .shape
        .center();
    t.pointer_down(1, circle.0, circle.1);
    t.pointer_down(2, 900.0, 100.0);
    t.pointer_move(2, 900.0 + 162.0, 100.0 + 162.0); // 1.5 radii diagonal: clamps to the unit circle

    let pad = t.read_pad();
    assert!((pad.left_x).abs() < 1e-4);
    assert!((pad.left_y + 1.0).abs() < 1e-4, "full stick up reads -1");
    assert_eq!(pad.circle, 1);
    let diagonal = (pad.right_x * pad.right_x + pad.right_y * pad.right_y).sqrt();
    assert!(
        (diagonal - 1.0).abs() < 1e-4,
        "overlong diagonal look clamps to the unit circle, got {diagonal}"
    );
    assert!(
        (pad.right_x - pad.right_y).abs() < 1e-4,
        "the drag stays on the diagonal"
    );

    // Release everything: no stuck presses.
    t.pointer_up(0);
    t.pointer_up(1);
    t.pointer_up(2);
    let pad = t.read_pad();
    assert_eq!(pad.circle, 0);
    assert_eq!(
        (pad.left_x, pad.left_y, pad.right_x, pad.right_y),
        (0.0, 0.0, 0.0, 0.0)
    );
}

#[test]
fn the_frame_drives_the_renderer() {
    let mut t = Touch::new(None, false);
    t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
    t.set_context(Context::OnFoot);

    // Pressed buttons draw brighter: hold Circle and check the flag.
    let circle = t
        .layouts
        .effective_layout(Context::OnFoot, t.screen, false)
        .buttons
        .iter()
        .find(|(b, _)| *b == ButtonId::Circle)
        .unwrap()
        .1
        .shape
        .center();
    let plain = t.frame();
    let plain_alpha = plain.iter().find(|d| d.id == 0).unwrap().alpha;
    assert_eq!(plain_alpha, 1.0);
    t.pointer_down(9, circle.0, circle.1);
    let pressed = t.frame();
    let circle_drawable = pressed.iter().find(|d| d.id == 0).unwrap();
    assert_eq!(circle_drawable.pressed, 1);
    assert_eq!(
        circle_drawable.icon,
        revc_touch::frame::Icon::Shoot.as_value()
    );
    assert_eq!(circle_drawable.label, Label::Shoot.as_value());
    assert_eq!(circle_drawable.kind, Kind::CircleButton.as_value());
}

#[test]
fn hud_editor_end_to_end_with_persistence() {
    let ini = temp_ini("editor");
    let mut t = Touch::new(Some(&ini), false);
    t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
    t.set_context(Context::OnFoot);

    // Open the editor.
    let (gx, gy) = gear_center(&t);
    t.pointer_down(0, gx, gy);
    assert!(t.editor.active);

    // Select the Cross button, drag it, grow it, dim it.
    let (cx, cy) = t
        .layouts
        .effective_placement(
            Context::OnFoot,
            ControlId::Button(ButtonId::Cross),
            t.screen,
            false,
        )
        .unwrap()
        .0
        .shape
        .center();
    t.pointer_down(1, cx, cy);
    assert_eq!(t.editor.selected, Some(ControlId::Button(ButtonId::Cross)));
    t.pointer_move(1, cx + 64.0, cy + 32.0);
    t.pointer_up(1);
    let grow = toolbar(&t)
        .into_iter()
        .find(|i| i.id == toolbar::GROW)
        .unwrap();
    let (px, py) = grow.shape.center();
    t.pointer_down(2, px, py);
    t.pointer_up(2);
    let alpha_down = toolbar(&t)
        .into_iter()
        .find(|i| i.id == toolbar::ALPHA_DOWN)
        .unwrap();
    let (ax, ay) = alpha_down.shape.center();
    t.pointer_down(2, ax, ay);
    t.pointer_up(2);

    let custom = t
        .layouts
        .get(Context::OnFoot, ControlId::Button(ButtonId::Cross));
    assert_eq!(custom, Custom::clamped(64.0, 32.0, 1.1, 0.9));

    // The edits survive a restart (they live in the ini, not the process).
    let reloaded = Touch::new(Some(&ini), false);
    assert_eq!(
        reloaded
            .layouts
            .get(Context::OnFoot, ControlId::Button(ButtonId::Cross)),
        custom
    );
    // The ini is human-readable with a section per context.
    let text = std::fs::read_to_string(&ini).unwrap();
    assert!(text.contains("[onfoot]"), "got:\n{text}");
    assert!(
        text.contains("btn1 = 64.00 32.00 1.10 0.90"),
        "got:\n{text}"
    );
}

#[test]
fn suppressed_overlay_draws_and_inputs_nothing() {
    let mut t = Touch::new(None, false);
    t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
    t.set_context(Context::OnFoot);
    t.pointer_down(0, 900.0, 100.0);
    t.set_suppressed(true);
    assert!(t.frame().is_empty());
    assert_eq!(t.read_pad(), PadState::default());
    t.set_suppressed(false);
    // Pointers were released: a fresh drag is needed to look again.
    assert_eq!(t.read_pad(), PadState::default());
    t.pointer_down(0, 900.0, 100.0);
    t.pointer_move(0, 900.0 + 108.0, 100.0);
    assert!((t.read_pad().right_x - 1.0).abs() < 1e-4);
}

#[test]
fn menu_mouse_and_dpad_coexist() {
    let mut t = Touch::new(None, false);
    t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
    t.set_context(Context::Menu);
    let dpad_up = t
        .layouts
        .effective_layout(Context::Menu, t.screen, false)
        .buttons
        .iter()
        .find(|(b, _)| *b == ButtonId::DPadUp)
        .unwrap()
        .1
        .shape
        .center();
    t.pointer_down(0, dpad_up.0, dpad_up.1);
    t.pointer_down(1, 300.0, 300.0); // empty menu space
    let pad = t.read_pad();
    assert_eq!(pad.dpad_up, 1);
    assert_eq!(pad.menu_mouse_down, 1);
    assert_eq!((pad.menu_mouse_x, pad.menu_mouse_y), (300.0, 300.0));
}

#[test]
fn look_role_is_assigned_to_empty_screen_only() {
    let mut t = Touch::new(None, false);
    t.set_screen(1280.0, 720.0, 0.0, 0.0, 0.0, 0.0);
    t.set_context(Context::OnFoot);
    // Landing on a button never becomes a look drag.
    let (cx, cy) = cross_center(&t, Context::OnFoot);
    t.pointer_down(0, cx, cy);
    t.pointer_move(0, cx + 200.0, cy + 200.0);
    assert_eq!(t.read_pad().right_x, 0.0, "the press did not become a look");
    assert_eq!(t.pointers.with_role(Role::Look { ox: 0.0, oy: 0.0 }), None);
}
