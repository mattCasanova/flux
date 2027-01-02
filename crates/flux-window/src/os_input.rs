use flux_input::{
    Button, Composed, Composing, Dropped, Input, Key, KeyInput, Modifiers, NamedKey, PointerShape,
    Press, Wheel,
};
use flux_math::num::f32_from_f64;
use flux_math::{Point, Rect, Scale};
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key as OsKey, ModifiersState, NamedKey as OsNamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::CursorIcon;

use crate::window;

// The system gives places and distances in pixels; Flux works in points
// from here on, so each is divided by the screen's scale.
pub(crate) fn input(event: &WindowEvent, scale: Scale) -> Option<Input> {
    Some(match event {
        WindowEvent::KeyboardInput { event, .. } => Input::Key(key_input(event)),
        WindowEvent::Ime(sent) => return from_input_method(sent),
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
        // winit gives each file of a drag by itself, and a drop no place:
        // the window is asked for it (`dropped_at`).
        WindowEvent::DroppedFile(file) => Input::Dropped(Dropped {
            file: file.clone(),
            at: None,
        }),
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

// The asking is a call into the system, so it is made of a drop alone.
pub(crate) fn dropped_at(input: Input, pointer: impl FnOnce() -> Option<Point>) -> Input {
    match input {
        Input::Dropped(dropped) => Input::Dropped(Dropped {
            at: pointer(),
            ..dropped
        }),
        other => other,
    }
}

// What a log line may say of an event: its kind, and nothing it
// carries. A key and what an input method sends hold what a person
// typed, and winit's own `Debug` prints it. The name is fixed text,
// so no arm can let any of the event through.
pub(crate) const fn kind(event: &WindowEvent) -> &'static str {
    match event {
        WindowEvent::KeyboardInput { .. } => "a key",
        WindowEvent::Ime(Ime::Preedit(..)) => "text being composed",
        WindowEvent::Ime(Ime::Commit(_)) => "text composed",
        WindowEvent::Ime(Ime::Enabled) => "an input method turned on",
        WindowEvent::Ime(Ime::Disabled) => "an input method turned off",
        WindowEvent::ModifiersChanged(_) => "a change of modifiers",
        WindowEvent::CursorMoved { .. } => "a pointer move",
        WindowEvent::MouseInput { .. } => "a mouse button",
        WindowEvent::MouseWheel { .. } => "the wheel",
        WindowEvent::DroppedFile(_) => "a file dropped",
        WindowEvent::Focused(_) => "a change of focus",
        WindowEvent::Resized(_) => "a resize",
        WindowEvent::RedrawRequested => "a redraw",
        WindowEvent::CloseRequested => "the close button",
        _ => "another window event",
    }
}

// What an input method sends while the window allows one
// (`window.rs`), in place of the keys it took. winit sends an empty
// preedit before each commit, and when what was being composed is
// dropped.
fn from_input_method(sent: &Ime) -> Option<Input> {
    match sent {
        Ime::Preedit(text, marked) => Some(Input::Composing(Composing {
            text: text.clone(),
            marked: marked.map(|(start, end)| start..end),
        })),
        Ime::Commit(text) => Some(Input::Composed(Composed { text: text.clone() })),
        // winit sends no empty preedit with it, and says to drop
        // what was being composed (a Mac sends it when the keyboard's
        // input source changes).
        Ime::Disabled => Some(Input::Composing(Composing::ended())),
        Ime::Enabled => None,
    }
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

// The other way out: where the text being typed is, as winit takes
// it. Its logical units are points, and it makes the pixels itself.
pub(crate) const fn caret_area(area: Rect) -> (LogicalPosition<f32>, LogicalSize<f32>) {
    (
        LogicalPosition::new(area.origin.x, area.origin.y),
        LogicalSize::new(area.size.width, area.size.height),
    )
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
    use std::cell::Cell;
    use std::path::PathBuf;

    use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
    use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
    use winit::keyboard::{
        Key as OsKey, ModifiersState, NamedKey as OsNamedKey, NativeKey, SmolStr,
    };

    use winit::window::CursorIcon;

    use flux_input::{
        Button, Composed, Composing, Dropped, Input, Key, Modifiers, NamedKey, PointerShape, Press,
        Wheel,
    };
    use flux_math::{Point, Rect, Scale};
    use flux_testlog::logged;

    use super::{
        button_from, caret_area, cursor_icon, dropped_at, key_from, kind, modifiers_from,
        named_key, point, press_from, wheel_from,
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
    fn a_file_let_go_over_the_window_is_an_input_and_one_held_over_it_is_not() {
        let file = PathBuf::from("/tmp/a file");
        assert_eq!(
            input(&WindowEvent::DroppedFile(file.clone())),
            Some(Input::Dropped(Dropped {
                file: file.clone(),
                at: None
            }))
        );
        assert_eq!(input(&WindowEvent::HoveredFile(file)), None);
        assert_eq!(input(&WindowEvent::HoveredFileCancelled), None);
    }

    // The window is asked where the pointer is of a drop and of nothing
    // else: the asking is a call into the system.
    #[test]
    fn a_drop_is_given_the_place_the_window_says_and_no_other_input_asks_for_one() {
        let file = PathBuf::from("/tmp/a file");
        let at = Point::new(40.0, 12.5);
        let bare = Input::Dropped(Dropped {
            file: file.clone(),
            at: None,
        });
        assert_eq!(
            dropped_at(bare.clone(), || Some(at)),
            Input::Dropped(Dropped { file, at: Some(at) })
        );
        assert_eq!(dropped_at(bare.clone(), || None), bare);
        let asked = Cell::new(false);
        let moved = dropped_at(Input::PointerMoved(at), || {
            asked.set(true);
            Some(Point::new(0.0, 0.0))
        });
        assert_eq!(moved, Input::PointerMoved(at));
        assert!(!asked.get());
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

    #[test]
    fn text_being_composed_comes_through_with_its_marked_part() {
        let accent = Ime::Preedit("´".to_owned(), Some((2, 2)));
        assert_eq!(
            input(&WindowEvent::Ime(accent)),
            Some(Input::Composing(Composing {
                text: "´".to_owned(),
                marked: Some(2..2),
            }))
        );
        let clause = Ime::Preedit("にほんご".to_owned(), Some((0, 6)));
        assert_eq!(
            input(&WindowEvent::Ime(clause)),
            Some(Input::Composing(Composing {
                text: "にほんご".to_owned(),
                marked: Some(0..6),
            }))
        );
        let no_caret = Ime::Preedit("a".to_owned(), None);
        assert_eq!(
            input(&WindowEvent::Ime(no_caret)),
            Some(Input::Composing(Composing {
                text: "a".to_owned(),
                marked: None,
            }))
        );
    }

    #[test]
    fn composed_text_comes_through_as_composed_and_not_as_a_key() {
        assert_eq!(
            input(&WindowEvent::Ime(Ime::Commit("é".to_owned()))),
            Some(Input::Composed(Composed {
                text: "é".to_owned()
            }))
        );
    }

    #[test]
    fn an_empty_preedit_ends_composing() {
        assert_eq!(
            input(&WindowEvent::Ime(Ime::Preedit(String::new(), None))),
            Some(Input::Composing(Composing::ended()))
        );
    }

    #[test]
    fn an_input_method_turned_off_ends_composing_and_one_turned_on_is_no_input() {
        assert_eq!(
            input(&WindowEvent::Ime(Ime::Disabled)),
            Some(Input::Composing(Composing::ended()))
        );
        assert_eq!(input(&WindowEvent::Ime(Ime::Enabled)), None);
    }

    #[test]
    fn no_line_of_the_log_holds_what_an_input_method_sent() {
        for sent in [
            Ime::Preedit("s3cret".to_owned(), Some((6, 6))),
            Ime::Commit("s3cret".to_owned()),
        ] {
            let (made, lines) = logged(|| input(&WindowEvent::Ime(sent)));
            assert!(made.is_some());
            assert_eq!(lines, [], "making an input logs nothing");
        }
    }

    // A key's event cannot be made here: winit keeps a field of its
    // `KeyEvent` to itself. Its name is fixed text all the same.
    #[test]
    fn an_events_kind_holds_none_of_the_text_it_carries() {
        const SECRET: &str = "s3cret";
        let being_composed = WindowEvent::Ime(Ime::Preedit(SECRET.to_owned(), Some((6, 6))));
        let composed = WindowEvent::Ime(Ime::Commit(SECRET.to_owned()));
        assert_eq!(kind(&being_composed), "text being composed");
        assert_eq!(kind(&composed), "text composed");
        for event in [being_composed, composed] {
            assert!(!kind(&event).contains(SECRET));
            assert!(
                format!("{event:?}").contains(SECRET),
                "winit's own printing does hold it, which is why it is not used"
            );
        }
    }

    #[test]
    fn each_kind_of_input_method_event_and_a_few_others_have_their_names() {
        assert_eq!(
            kind(&WindowEvent::Ime(Ime::Enabled)),
            "an input method turned on"
        );
        assert_eq!(
            kind(&WindowEvent::Ime(Ime::Disabled)),
            "an input method turned off"
        );
        assert_eq!(kind(&WindowEvent::Focused(true)), "a change of focus");
        assert_eq!(kind(&WindowEvent::RedrawRequested), "a redraw");
        assert_eq!(kind(&WindowEvent::Destroyed), "another window event");
    }

    #[test]
    fn the_carets_area_is_handed_to_the_system_in_points() {
        assert_eq!(
            caret_area(Rect::new(29.0, 43.0, 1.5, 16.0)),
            (
                LogicalPosition::new(29.0_f32, 43.0_f32),
                LogicalSize::new(1.5_f32, 16.0_f32)
            )
        );
    }
}
