//! A settings page: its area, its parts, its controls and its scroll.

use super::pixels::{assert_pixel, bounds_of, close, menlo, renderer, rgba};
use flux_renderer::{GlyphStyle, Renderer};
use flux_types::{Color, Rect, ResolvedTheme, num};

fn settings_page() -> flux_renderer::PageView {
    use flux_renderer::{Control, PageRow, PageView};
    let row = |label: &str, detail: &str, control: Control| PageRow {
        label: label.into(),
        detail: detail.into(),
        control,
    };
    PageView {
        sections: [
            "Appearance",
            "Theme and colors",
            "Sidebar",
            "Session",
            "Keys",
        ]
        .map(String::from)
        .to_vec(),
        section: 0,
        heading: "Appearance".into(),
        rows: vec![
            row(
                "Theme",
                "Colors for the whole window",
                Control::Choice("Tokyo Night Storm".into()),
            ),
            row("Text size", "In points", Control::Stepper("14".into())),
            row(
                "Font",
                "Any monospace font installed on this Mac",
                Control::Text {
                    value: "JetBrains Mono".into(),
                    editing: true,
                },
            ),
            row(
                "Restore tabs",
                "Reopen tabs and splits on launch",
                Control::Toggle(true),
            ),
            row("Show sidebar", "", Control::Toggle(false)),
            row(
                "Accent",
                "Focused tab, prompt, headings",
                Control::Swatch {
                    color: Color::new(0.48, 0.64, 0.97, 1.0),
                    hex: "#7aa2f7".into(),
                    editing: false,
                },
            ),
            row(
                "Settings file",
                "Everything here is saved to it",
                Control::Button("Open".into()),
            ),
        ],
        focus: Some(1),
        footer: "~/.config/flux/config.toml".into(),
        first_row: 0,
    }
}

/// With `FLUX_SNAPSHOT_DIR` set, write a picture of a settings page
/// for a person to look at.
#[test]
fn snapshot_a_page_when_asked() {
    let Ok(dir) = std::env::var("FLUX_SNAPSHOT_DIR") else {
        return;
    };
    let mut renderer =
        Renderer::new_headless(1600, 1000, menlo(28.0), GlyphStyle::Regular).unwrap();
    let theme = ResolvedTheme::default();
    renderer.set_clear_color(theme.background);
    renderer.set_ui_theme(theme.ui);
    renderer.set_ui_scale(2.0);
    renderer.set_titlebar(68.0, 156.0);
    renderer.show_page(
        Some(&settings_page()),
        Rect::new(0.0, 68.0, 1600.0, 932.0),
        Some(flux_renderer::PageHit::Row(3, flux_renderer::RowPart::Body)),
    );
    let frame = renderer.capture().unwrap();
    frame
        .write_png(&std::path::Path::new(&dir).join("page.png"))
        .unwrap();
}

const PAGE_AREA: Rect = Rect {
    x: 100.0,
    y: 40.0,
    width: 700.0,
    height: 560.0,
};

/// A page covers its area and nothing else, and goes away cleanly.
#[test]
fn a_page_covers_its_area_only() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    // Something else as the window's color, to tell the two apart.
    let red = Color::new(0.5, 0.0, 0.0, 1.0);
    renderer.set_ui_scale(1.0);
    renderer.show_page(Some(&settings_page()), PAGE_AREA, None);
    renderer.set_clear_color(red);
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, 50.0, 300.0, red, "left of the page");
    assert_pixel(&frame, 400.0, 20.0, red, "above the page");
    assert_pixel(&frame, 110.0, 500.0, theme.ui.tab_bg, "the section list");
    assert_pixel(
        &frame,
        790.0,
        590.0,
        theme.background,
        "the page's far corner",
    );
    assert_eq!(
        renderer.page_hit(50.0, 300.0),
        flux_renderer::PageHit::Outside
    );
    assert_eq!(
        renderer.page_hit(790.0, 590.0),
        flux_renderer::PageHit::Page
    );

    renderer.show_page(None, PAGE_AREA, None);
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, 400.0, 300.0, red, "the page is gone");
    assert_eq!(
        renderer.page_hit(400.0, 300.0),
        flux_renderer::PageHit::Outside
    );
}

/// Every pressable thing on a page answers at its own middle: the
/// sections, each row, and each part of a control.
#[test]
fn page_parts_answer_where_they_are_drawn() {
    use flux_renderer::{PageHit, RowPart};
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(1.0);
    let page = settings_page();
    renderer.show_page(Some(&page), PAGE_AREA, None);
    let mut wanted = vec![PageHit::Section(0), PageHit::Section(4)];
    // Theme (choice), text size (stepper), font (text), restore (toggle).
    wanted.extend([
        PageHit::Row(0, RowPart::Control),
        PageHit::Row(1, RowPart::Less),
        PageHit::Row(1, RowPart::More),
        PageHit::Row(2, RowPart::Control),
        PageHit::Row(3, RowPart::Control),
        PageHit::Row(5, RowPart::Control),
        PageHit::Row(6, RowPart::Control),
    ]);
    for hit in wanted {
        let (x, y) = renderer
            .page_center_of(hit)
            .unwrap_or_else(|| panic!("{hit:?} is not on the page"));
        assert_eq!(renderer.page_hit(x, y), hit);
    }
    // A row's label side is the row, not its control.
    let (_, y) = renderer
        .page_center_of(PageHit::Row(3, RowPart::Control))
        .unwrap();
    let (label_x, _) = renderer.page_center_of(PageHit::Section(0)).unwrap();
    assert_eq!(
        renderer.page_hit(label_x + 260.0, y),
        PageHit::Row(3, RowPart::Body)
    );
}

/// A toggle shows its state: the accent color when on, and its knob
/// on the other side.
#[test]
fn a_toggle_shows_on_and_off() {
    use flux_renderer::{Control, PageHit, RowPart};
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    renderer.set_ui_scale(2.0);
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    let knob_side = |renderer: &mut Renderer, on: bool| {
        let mut page = settings_page();
        page.focus = None;
        page.rows.truncate(1);
        page.rows[0].control = Control::Toggle(on);
        renderer.show_page(Some(&page), Rect::new(0.0, 0.0, 800.0, 600.0), None);
        let frame = renderer.capture().unwrap();
        let (x, y) = renderer
            .page_center_of(PageHit::Row(0, RowPart::Control))
            .unwrap();
        let (knob_x0, _, knob_x1, _) = bounds_of(&frame, white).expect("the knob");
        // The middle of the track is clear of the knob either way.
        let accent = close(
            frame.pixel(num::u32_from_f32(x), num::u32_from_f32(y)),
            rgba(theme.ui.accent),
        );
        (
            num::f32_from_u32(u32::midpoint(knob_x0, knob_x1)) > x,
            accent,
        )
    };
    assert_eq!(
        knob_side(&mut renderer, true),
        (true, true),
        "on: knob right, accent"
    );
    assert_eq!(
        knob_side(&mut renderer, false),
        (false, false),
        "off: knob left, plain"
    );
}

/// A page with more rows than fit shows the ones from `first_row`,
/// and says how many are out of sight.
#[test]
fn a_long_page_scrolls_by_rows() {
    use flux_renderer::{PageHit, RowPart};
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(1.0);
    let area = Rect::new(0.0, 0.0, 800.0, 300.0);
    let fits = renderer.page_rows_that_fit(area);
    let mut page = settings_page();
    assert!(fits >= 2 && fits < page.rows.len(), "{fits} rows fit");
    renderer.show_page(Some(&page), area, None);
    let body = |row| PageHit::Row(row, RowPart::Body);
    assert!(renderer.page_center_of(body(0)).is_some());
    assert!(
        renderer.page_center_of(body(fits)).is_none(),
        "below the fold"
    );

    page.first_row = 2;
    renderer.show_page(Some(&page), area, None);
    assert!(renderer.page_center_of(body(0)).is_none(), "scrolled off");
    let (_, first_y) = renderer.page_center_of(body(2)).unwrap();
    let (_, next_y) = renderer.page_center_of(body(3)).unwrap();
    assert!(first_y < next_y && next_y < 300.0);
}
