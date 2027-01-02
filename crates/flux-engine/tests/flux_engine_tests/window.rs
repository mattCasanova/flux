use flux_color::Color;
use flux_input::Input;
use flux_math::{Rect, Scale, Size};
use flux_testscene::default_theme;

use crate::drive::{Drive as _, any_moment, flux, sidebar_drawn};

#[test]
fn a_new_scale_redraws_and_the_layout_in_points_stays() {
    let mut router = flux();
    assert!(router.given(Input::Scale(Scale(2.0))));
    assert_eq!(
        sidebar_drawn(&router),
        Some(Rect::new(0.0, 34.0, 230.0, 566.0))
    );
}

#[test]
fn the_window_coming_on_screen_redraws_it() {
    let mut router = flux();
    assert!(router.given(Input::Shown));
    assert!(!router.given(Input::Hidden));
}

#[test]
fn a_resize_lays_out_again() {
    let theme = default_theme();
    let mut router = flux();
    router.resize(Size::new(500.0, 300.0), any_moment());
    assert_eq!(
        sidebar_drawn(&router),
        Some(Rect::new(0.0, 34.0, 230.0, 266.0))
    );
    // The default theme's title bar is its background's color.
    assert_eq!(theme.ui.titlebar_bg, theme.background);
    let title_bar_main_and_head: Vec<Rect> = router
        .drawn()
        .rects()
        .filter(|&(_, color)| color == theme.background)
        .map(|(rect, _)| rect)
        .collect();
    assert_eq!(
        title_bar_main_and_head,
        [
            Rect::new(0.0, 0.0, 500.0, 34.0),
            Rect::new(230.0, 34.0, 270.0, 266.0),
            Rect::new(0.0, 34.0, 230.0, 34.0)
        ]
    );
}

#[test]
fn the_theme_colors_are_the_ones_drawn() {
    let theme = default_theme();
    let list = flux().drawn();
    let colors: Vec<Color> = list.rects().map(|(_, color)| color).collect();
    assert!(colors.contains(&theme.ui.titlebar_bg));
    assert!(colors.contains(&theme.ui.divider));
    assert!(colors.contains(&theme.ui.tab_bg));
    assert!(colors.contains(&theme.background));
    assert!(colors.contains(&theme.ui.tab_focused_bg));
    let icons: Vec<Color> = list.icons().map(|(_, _, color)| color).collect();
    assert_eq!(
        icons,
        [
            theme.ui.icon_button,
            theme.ui.tab_text,
            theme.ui.tab_text,
            theme.ui.input_dim,
            theme.ui.tab_focused_text
        ],
        "the three buttons', the sidebar's lit as it is shown, the search field's and the tab's"
    );
    let texts: Vec<Color> = list.texts().map(|text| text.color).collect();
    assert_eq!(texts, [theme.ui.input_dim, theme.ui.tab_focused_text]);
}
