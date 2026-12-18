//! The one place a key, a button, or a wheel from the operating
//! system becomes a Flux event. Nothing else in the app reads those
//! system types.

use flux_types::{Button, Key, Modifiers, NamedKey, Place, PointerShape, Press, Wheel};

use super::KeyInput;

/// The key press `event` reports.
pub(super) fn key_input(event: &winit::event::KeyEvent) -> KeyInput {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    let mut input = KeyInput::new(
        key_from(event.logical_key.clone()),
        key_from(event.key_without_modifiers()),
        event.text_with_all_modifiers(),
    );
    input.repeat = event.repeat;
    input
}

/// The modifiers `state` says are held.
pub(super) fn modifiers_from(state: winit::keyboard::ModifiersState) -> Modifiers {
    let mut mods = Modifiers::empty();
    mods.set(Modifiers::SHIFT, state.shift_key());
    mods.set(Modifiers::CONTROL, state.control_key());
    mods.set(Modifiers::ALT, state.alt_key());
    mods.set(Modifiers::SUPER, state.super_key());
    mods
}

/// The button `button` is.
pub(super) const fn button_from(button: winit::event::MouseButton) -> Button {
    match button {
        winit::event::MouseButton::Left => Button::Left,
        winit::event::MouseButton::Right => Button::Right,
        winit::event::MouseButton::Middle => Button::Middle,
        winit::event::MouseButton::Back => Button::Back,
        winit::event::MouseButton::Forward => Button::Forward,
        winit::event::MouseButton::Other(number) => Button::Other(number),
    }
}

/// Whether `state` is a press or a release.
pub(super) const fn press_from(state: winit::event::ElementState) -> Press {
    match state {
        winit::event::ElementState::Pressed => Press::Pressed,
        winit::event::ElementState::Released => Press::Released,
    }
}

/// The wheel movement `delta` reports.
pub(super) const fn wheel_from(delta: winit::event::MouseScrollDelta) -> Wheel {
    match delta {
        winit::event::MouseScrollDelta::LineDelta(x, y) => Wheel::Lines(x, y),
        winit::event::MouseScrollDelta::PixelDelta(place) => {
            Wheel::Pixels(Place::new(place.x, place.y))
        }
    }
}

/// `position` as a place in the window.
pub(super) const fn place_from(position: winit::dpi::PhysicalPosition<f64>) -> Place {
    Place::new(position.x, position.y)
}

/// The system cursor for `shape`.
pub(super) const fn cursor_icon(shape: PointerShape) -> winit::window::CursorIcon {
    match shape {
        PointerShape::Arrow => winit::window::CursorIcon::Default,
        PointerShape::SplitAcross => winit::window::CursorIcon::ColResize,
        PointerShape::SplitDown => winit::window::CursorIcon::RowResize,
    }
}

fn key_from(key: winit::keyboard::Key) -> Key {
    match key {
        winit::keyboard::Key::Named(named) => Key::Named(named_key(named)),
        winit::keyboard::Key::Character(text) => Key::Character(text.to_string()),
        winit::keyboard::Key::Dead(text) => Key::Dead(text),
        winit::keyboard::Key::Unidentified(native) => {
            log::debug!("a key Flux has no name for: {native:?}");
            Key::Unidentified
        }
    }
}

fn named_key(key: winit::keyboard::NamedKey) -> NamedKey {
    if let Some(named) = editing_key(key) {
        return named;
    }
    if let Some(named) = arrow_key(key) {
        return named;
    }
    if let Some(named) = function_key(key).or_else(|| function_key_rest(key)) {
        return named;
    }
    if let Some(named) = modifier_key(key) {
        return named;
    }
    if let Some(named) = lock_key(key) {
        return named;
    }
    log::debug!("a key Flux has no name for: {key:?}");
    NamedKey::Other
}

const fn editing_key(key: winit::keyboard::NamedKey) -> Option<NamedKey> {
    use winit::keyboard::NamedKey as Os;
    Some(match key {
        Os::Enter => NamedKey::Enter,
        Os::Tab => NamedKey::Tab,
        Os::Space => NamedKey::Space,
        Os::Backspace => NamedKey::Backspace,
        Os::Escape => NamedKey::Escape,
        Os::Delete => NamedKey::Delete,
        Os::Insert => NamedKey::Insert,
        Os::Home => NamedKey::Home,
        Os::End => NamedKey::End,
        Os::PageUp => NamedKey::PageUp,
        Os::PageDown => NamedKey::PageDown,
        _ => return None,
    })
}

const fn arrow_key(key: winit::keyboard::NamedKey) -> Option<NamedKey> {
    use winit::keyboard::NamedKey as Os;
    Some(match key {
        Os::ArrowUp => NamedKey::ArrowUp,
        Os::ArrowDown => NamedKey::ArrowDown,
        Os::ArrowLeft => NamedKey::ArrowLeft,
        Os::ArrowRight => NamedKey::ArrowRight,
        _ => return None,
    })
}

const fn function_key(key: winit::keyboard::NamedKey) -> Option<NamedKey> {
    use winit::keyboard::NamedKey as Os;
    Some(match key {
        Os::F1 => NamedKey::F1,
        Os::F2 => NamedKey::F2,
        Os::F3 => NamedKey::F3,
        Os::F4 => NamedKey::F4,
        Os::F5 => NamedKey::F5,
        Os::F6 => NamedKey::F6,
        _ => return None,
    })
}

const fn function_key_rest(key: winit::keyboard::NamedKey) -> Option<NamedKey> {
    use winit::keyboard::NamedKey as Os;
    Some(match key {
        Os::F7 => NamedKey::F7,
        Os::F8 => NamedKey::F8,
        Os::F9 => NamedKey::F9,
        Os::F10 => NamedKey::F10,
        Os::F11 => NamedKey::F11,
        Os::F12 => NamedKey::F12,
        _ => return None,
    })
}

const fn modifier_key(key: winit::keyboard::NamedKey) -> Option<NamedKey> {
    use winit::keyboard::NamedKey as Os;
    Some(match key {
        Os::Shift => NamedKey::Shift,
        Os::Control => NamedKey::Control,
        Os::Alt => NamedKey::Alt,
        Os::AltGraph => NamedKey::AltGraph,
        Os::Super => NamedKey::Super,
        Os::Meta => NamedKey::Meta,
        Os::Hyper => NamedKey::Hyper,
        _ => return None,
    })
}

const fn lock_key(key: winit::keyboard::NamedKey) -> Option<NamedKey> {
    use winit::keyboard::NamedKey as Os;
    Some(match key {
        Os::CapsLock => NamedKey::CapsLock,
        Os::Fn => NamedKey::Fn,
        Os::FnLock => NamedKey::FnLock,
        Os::NumLock => NamedKey::NumLock,
        Os::ScrollLock => NamedKey::ScrollLock,
        Os::Symbol => NamedKey::Symbol,
        Os::SymbolLock => NamedKey::SymbolLock,
        _ => return None,
    })
}
