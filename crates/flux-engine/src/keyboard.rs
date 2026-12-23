use flux_keys::{Keyboard, OptionAsAlt};

// `[terminal] option_as_alt` goes two ways at start. The window is
// told which Option keys are Alt, as only the system knows which is
// down. Whoever turns a key into bytes is handed the keyboard, the
// platform and that choice as one value: off a Mac the choice says
// nothing, and the keyboard holds none.
pub(crate) const fn option_as_alt(setting: flux_config::OptionAsAlt) -> OptionAsAlt {
    match setting {
        flux_config::OptionAsAlt::Neither => OptionAsAlt::Neither,
        flux_config::OptionAsAlt::Left => OptionAsAlt::Left,
        flux_config::OptionAsAlt::Right => OptionAsAlt::Right,
        flux_config::OptionAsAlt::Both => OptionAsAlt::Both,
    }
}

pub(crate) const fn of(on_a_mac: bool, setting: flux_config::OptionAsAlt) -> Keyboard {
    if on_a_mac {
        Keyboard::Mac(option_as_alt(setting))
    } else {
        Keyboard::Linux
    }
}

#[cfg(test)]
mod tests {
    use flux_config::Config;
    use flux_keys::{Keyboard, OptionAsAlt};

    use super::{of, option_as_alt};

    const EACH: [(flux_config::OptionAsAlt, OptionAsAlt); 4] = [
        (flux_config::OptionAsAlt::Neither, OptionAsAlt::Neither),
        (flux_config::OptionAsAlt::Left, OptionAsAlt::Left),
        (flux_config::OptionAsAlt::Right, OptionAsAlt::Right),
        (flux_config::OptionAsAlt::Both, OptionAsAlt::Both),
    ];

    #[test]
    fn each_choice_of_the_settings_is_the_same_choice_of_the_keyboard_s() {
        for (setting, choice) in EACH {
            assert_eq!(option_as_alt(setting), choice, "{setting:?}");
        }
    }

    #[test]
    fn a_mac_s_keyboard_holds_the_choice_and_linux_s_holds_none() {
        for (setting, choice) in EACH {
            assert_eq!(of(true, setting), Keyboard::Mac(choice), "{setting:?}");
            assert_eq!(of(false, setting), Keyboard::Linux, "{setting:?}");
        }
    }

    #[test]
    fn the_default_settings_leave_a_mac_s_option_keys_typing() {
        let setting = Config::default().terminal.option_as_alt;
        assert_eq!(of(true, setting), Keyboard::Mac(OptionAsAlt::Neither));
    }
}
