use flux_color::Color;
use flux_theme::{DEFAULT_THEME, Loaded, Theme, Themes};

fn load(name: &str) -> Loaded {
    Themes::built_in()
        .load(name)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

// The colors Flux drew before themes came from files.
#[test]
fn the_default_theme_is_the_look_flux_already_had() {
    let theme: Theme = load(DEFAULT_THEME).theme;
    assert_eq!(theme.background, Color::hex(0x24_28_3b));
    assert_eq!(theme.ui.tab_bg, Color::hex(0x1a_1c_2b));
    assert_eq!(theme.ui.tab_text, Color::hex(0x8c_99_bf));
    assert_eq!(theme.ui.tab_focused_bg, Color::hex(0x29_2e_47));
    assert_eq!(theme.ui.tab_focused_text, Color::hex(0x7a_a2_f7));
}
