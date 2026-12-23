use flux_keys::OptionAsAlt;
use winit::window::WindowAttributes;

// Told to the window as it is made: only the system knows which
// Option is down. For one that is Alt, winit hands on the key with
// what it types without Option, and no accent waits on it; the
// other types as before. With Control or Cmd held winit changes
// nothing for either (its `replace_event`). Elsewhere Alt is Alt,
// and there is nothing to tell.
#[cfg(target_os = "macos")]
pub(crate) fn told(attributes: WindowAttributes, option_as_alt: OptionAsAlt) -> WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS as _;
    attributes.with_option_as_alt(as_the_system_has_it(option_as_alt))
}

#[cfg(not(target_os = "macos"))]
pub(crate) const fn told(
    attributes: WindowAttributes,
    _option_as_alt: OptionAsAlt,
) -> WindowAttributes {
    attributes
}

#[cfg(target_os = "macos")]
const fn as_the_system_has_it(option_as_alt: OptionAsAlt) -> winit::platform::macos::OptionAsAlt {
    use winit::platform::macos::OptionAsAlt as Os;
    match option_as_alt {
        OptionAsAlt::Neither => Os::None,
        OptionAsAlt::Left => Os::OnlyLeft,
        OptionAsAlt::Right => Os::OnlyRight,
        OptionAsAlt::Both => Os::Both,
    }
}

#[cfg(target_os = "macos")]
#[cfg(test)]
mod tests {
    use flux_keys::OptionAsAlt;
    use winit::platform::macos::OptionAsAlt as Os;

    use super::as_the_system_has_it;

    #[test]
    fn each_choice_of_the_option_keys_is_the_system_s_own_for_it() {
        for (choice, system) in [
            (OptionAsAlt::Neither, Os::None),
            (OptionAsAlt::Left, Os::OnlyLeft),
            (OptionAsAlt::Right, Os::OnlyRight),
            (OptionAsAlt::Both, Os::Both),
        ] {
            assert_eq!(as_the_system_has_it(choice), system, "{choice:?}");
        }
    }
}
