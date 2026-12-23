use flux_input::{Button, Input, Key, KeyInput, Modifiers, NamedKey, PointerShape, Press, Wheel};
use flux_math::num::f32_from_f64;
use flux_math::{Point, Scale};
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key as OsKey, ModifiersState, NamedKey as OsNamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::CursorIcon;

use crate::window;

// The system gives places and distances in pixels; Flux works in points
// from here on, so each is divided by the screen's scale.
pub(crate) fn input(event: &WindowEvent, scale: Scale) -> Option<Input> {
    Some(match event {
        WindowEvent::KeyboardInput { event, .. } => Input::Key(key_input(event)),
        WindowEvent::ModifiersChanged(modifiers) => {
            Input::Modifiers(modifiers_from(modifiers.state()))
        }
        WindowEvent::CursorMoved { position, .. } => Input::PointerMoved(point(*position, scale)),
        WindowEvent::CursorLeft { .. } => Input::PointerLeft,
        WindowEvent::MouseInput { state, button, .. } => Input::Button {
            button: button_from(*button),
            press: press_from(*state),
        },
        WindowEvent::MouseWheel { delta, .. } => Input::Wheel(wheel_from(*delta, scale)),
        WindowEvent::Focused(true) => Input::FocusGained,
        WindowEvent::Focused(false) => Input::FocusLost,
        WindowEvent::Occluded(false) => Input::Shown,
        WindowEvent::Occluded(true) => Input::Hidden,
        WindowEvent::CloseRequested => Input::QuitRequested,
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            Input::Scale(window::scale(*scale_factor))
        }
        _ => return None,
    })
}

fn key_input(event: &KeyEvent) -> KeyInput {
    KeyInput {
        logical: key_from(event.logical_key.clone()),
        unmodified: key_from(event.key_without_modifiers()),
        text: event.text_with_all_modifiers().map(str::to_owned),
        press: press_from(event.state),
        repeat: event.repeat,
    }
}

fn key_from(key: OsKey) -> Key {
    match key {
        OsKey::Named(named) => Key::Named(named_key(named)),
        OsKey::Character(text) => Key::Character(text.as_str().to_owned()),
        OsKey::Dead(character) => Key::Dead(character),
        // Its code is not logged: where the system cannot read the
        // keyboard's layout, a key that types comes here too, and
        // its code says which.
        OsKey::Unidentified(_) => {
            log::debug!("a key the system has no name for");
            Key::Unidentified
        }
    }
}

fn named_key(key: OsNamedKey) -> NamedKey {
    match key {
        OsNamedKey::Enter => NamedKey::Enter,
        OsNamedKey::Tab => NamedKey::Tab,
        OsNamedKey::Space => NamedKey::Space,
        OsNamedKey::Backspace => NamedKey::Backspace,
        OsNamedKey::Escape => NamedKey::Escape,
        OsNamedKey::Delete => NamedKey::Delete,
        OsNamedKey::Insert => NamedKey::Insert,
        OsNamedKey::Home => NamedKey::Home,
        OsNamedKey::End => NamedKey::End,
        OsNamedKey::PageUp => NamedKey::PageUp,
        OsNamedKey::PageDown => NamedKey::PageDown,
        OsNamedKey::ArrowUp => NamedKey::ArrowUp,
        OsNamedKey::ArrowDown => NamedKey::ArrowDown,
        OsNamedKey::ArrowLeft => NamedKey::ArrowLeft,
        OsNamedKey::ArrowRight => NamedKey::ArrowRight,
        OsNamedKey::F1 => NamedKey::F1,
        OsNamedKey::F2 => NamedKey::F2,
        OsNamedKey::F3 => NamedKey::F3,
        OsNamedKey::F4 => NamedKey::F4,
        OsNamedKey::F5 => NamedKey::F5,
        OsNamedKey::F6 => NamedKey::F6,
        OsNamedKey::F7 => NamedKey::F7,
        OsNamedKey::F8 => NamedKey::F8,
        OsNamedKey::F9 => NamedKey::F9,
        OsNamedKey::F10 => NamedKey::F10,
        OsNamedKey::F11 => NamedKey::F11,
        OsNamedKey::F12 => NamedKey::F12,
        OsNamedKey::Shift => NamedKey::Shift,
        OsNamedKey::Control => NamedKey::Control,
        OsNamedKey::Alt => NamedKey::Alt,
        OsNamedKey::AltGraph => NamedKey::AltGraph,
        OsNamedKey::Super => NamedKey::Super,
        OsNamedKey::Meta => NamedKey::Meta,
        OsNamedKey::Hyper => NamedKey::Hyper,
        OsNamedKey::CapsLock => NamedKey::CapsLock,
        OsNamedKey::Fn => NamedKey::Fn,
        OsNamedKey::FnLock => NamedKey::FnLock,
        OsNamedKey::NumLock => NamedKey::NumLock,
        OsNamedKey::ScrollLock => NamedKey::ScrollLock,
        OsNamedKey::Symbol => NamedKey::Symbol,
        OsNamedKey::SymbolLock => NamedKey::SymbolLock,
        other => {
            log::debug!("a key Flux has no name for: {other:?}");
            NamedKey::Other
        }
    }
}

fn modifiers_from(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        control: state.control_key(),
        alt: state.alt_key(),
        super_key: state.super_key(),
    }
}

// The one way out of this file: Flux's shape for the pointer, as the
// system's. The old Flux's pairs.
pub(crate) const fn cursor_icon(shape: PointerShape) -> CursorIcon {
    match shape {
        PointerShape::Arrow => CursorIcon::Default,
        PointerShape::SplitAcross => CursorIcon::ColResize,
        PointerShape::SplitDown => CursorIcon::RowResize,
    }
}

const fn button_from(button: MouseButton) -> Button {
    match button {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
        MouseButton::Middle => Button::Middle,
        MouseButton::Back => Button::Back,
        MouseButton::Forward => Button::Forward,
        MouseButton::Other(number) => Button::Other(number),
    }
}

const fn press_from(state: ElementState) -> Press {
    match state {
        ElementState::Pressed => Press::Pressed,
        ElementState::Released => Press::Released,
    }
}

const fn point(position: PhysicalPosition<f64>, scale: Scale) -> Point {
    Point::new(
        scale.points(f32_from_f64(position.x)),
        scale.points(f32_from_f64(position.y)),
    )
}

const fn wheel_from(delta: MouseScrollDelta, scale: Scale) -> Wheel {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => Wheel::Lines { x, y },
        MouseScrollDelta::PixelDelta(moved) => {
            let distance = point(moved, scale);
            Wheel::Distance {
                x: distance.x,
                y: distance.y,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use winit::dpi::PhysicalPosition;
    use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
    use winit::keyboard::{
        Key as OsKey, ModifiersState, NamedKey as OsNamedKey, NativeKey, SmolStr,
    };

    use winit::window::CursorIcon;

    use flux_input::{Button, Input, Key, Modifiers, NamedKey, PointerShape, Press, Wheel};
    use flux_math::{Point, Scale};

    use super::{
        button_from, cursor_icon, key_from, modifiers_from, named_key, point, press_from,
        wheel_from,
    };
    use crate::window;

    const RETINA: Scale = Scale(2.0);

    fn input(event: &WindowEvent) -> Option<Input> {
        super::input(event, Scale(1.0))
    }

    #[test]
    fn keys_flux_names_keep_their_names() {
        assert_eq!(named_key(OsNamedKey::Enter), NamedKey::Enter);
        assert_eq!(named_key(OsNamedKey::ArrowLeft), NamedKey::ArrowLeft);
        assert_eq!(named_key(OsNamedKey::F12), NamedKey::F12);
        assert_eq!(named_key(OsNamedKey::Super), NamedKey::Super);
    }

    #[test]
    fn a_named_key_flux_does_not_use_is_other() {
        assert_eq!(named_key(OsNamedKey::MediaPlay), NamedKey::Other);
    }

    #[test]
    fn a_character_a_dead_key_and_an_unknown_key_each_come_through() {
        assert_eq!(
            key_from(OsKey::Character(SmolStr::new("é"))),
            Key::Character("é".to_owned())
        );
        assert_eq!(key_from(OsKey::Dead(Some('´'))), Key::Dead(Some('´')));
        assert_eq!(
            key_from(OsKey::Unidentified(NativeKey::Unidentified)),
            Key::Unidentified
        );
    }

    #[test]
    fn each_modifier_held_is_reported_and_no_other() {
        let held = modifiers_from(ModifiersState::SHIFT | ModifiersState::SUPER);
        assert_eq!(
            held,
            Modifiers {
                shift: true,
                control: false,
                alt: false,
                super_key: true,
            }
        );
        assert_eq!(
            modifiers_from(ModifiersState::empty()),
            Modifiers::default()
        );
    }

    #[test]
    fn a_numbered_button_keeps_its_number() {
        assert_eq!(button_from(MouseButton::Back), Button::Back);
        assert_eq!(button_from(MouseButton::Other(7)), Button::Other(7));
        assert_eq!(press_from(ElementState::Released), Press::Released);
    }

    #[test]
    fn a_wheel_reports_lines_and_a_trackpad_a_distance_in_points() {
        assert_eq!(
            wheel_from(MouseScrollDelta::LineDelta(0.0, -1.0), RETINA),
            Wheel::Lines { x: 0.0, y: -1.0 }
        );
        assert_eq!(
            wheel_from(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(5.0_f64, 20.0_f64)),
                RETINA
            ),
            Wheel::Distance {
                x: 2.5_f32,
                y: 10.0_f32
            }
        );
    }

    #[test]
    fn the_pointer_is_placed_in_points() {
        let pixel = PhysicalPosition::new(301.0_f64, 40.0_f64);
        assert_eq!(point(pixel, RETINA), Point::new(150.5, 20.0));
        assert_eq!(point(pixel, Scale(1.0)), Point::new(301.0, 40.0));
    }

    #[test]
    fn the_systems_scale_becomes_flux_scale() {
        assert_eq!(window::scale(2.0), RETINA);
    }

    #[test]
    fn focus_is_input_and_a_redraw_is_not() {
        assert_eq!(input(&WindowEvent::Focused(true)), Some(Input::FocusGained));
        assert_eq!(input(&WindowEvent::Focused(false)), Some(Input::FocusLost));
        assert_eq!(input(&WindowEvent::RedrawRequested), None);
    }

    #[test]
    fn the_close_button_asks_to_quit_and_does_not_quit() {
        assert_eq!(
            input(&WindowEvent::CloseRequested),
            Some(Input::QuitRequested)
        );
    }

    #[test]
    fn each_pointer_shape_is_the_systems_as_the_old_flux_paired_them() {
        assert_eq!(cursor_icon(PointerShape::Arrow), CursorIcon::Default);
        assert_eq!(
            cursor_icon(PointerShape::SplitAcross),
            CursorIcon::ColResize
        );
        assert_eq!(cursor_icon(PointerShape::SplitDown), CursorIcon::RowResize);
    }

    #[test]
    fn a_window_no_longer_covered_is_shown() {
        assert_eq!(input(&WindowEvent::Occluded(false)), Some(Input::Shown));
        assert_eq!(input(&WindowEvent::Occluded(true)), Some(Input::Hidden));
    }
}
