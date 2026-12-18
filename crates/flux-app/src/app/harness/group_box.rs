//! The open group's box as each built-in theme draws it: its outline
//! is seen on the sidebar's ground outside it and on its own fill
//! inside.

use flux_renderer::{GroupRow, SidebarEntry, SidebarList, SidebarLook, SidebarRow, TabStatus};
use flux_types::{Color, Scene, SidebarStrip, contrast};

use super::scratch::built_in;
use super::test_app::TestApp;

/// The least contrast between the outline and either ground beside
/// it. The panel's own edge, the divider on the same ground, is 1.49
/// in the light themes and seen. (Where the divider is fainter than
/// this, the outline is the divider moved until it is not.)
const SEEN: f32 = 1.3;

/// An open group of two tabs, then a closed group.
fn two_groups() -> SidebarList {
    let tab = || {
        SidebarRow::Tab(SidebarEntry {
            title: "build".into(),
            subtitle: "main".into(),
            status: TabStatus::Idle,
            icon: flux_renderer::Icon::SquareTerminal,
            hint: String::new(),
            sweep: None,
        })
    };
    let group = |name: &str| {
        SidebarRow::Group(GroupRow {
            name: name.into(),
            count: 2,
            mark: TabStatus::Idle,
            hint: String::new(),
        })
    };
    SidebarList {
        rows: vec![group("flux"), tab(), tab(), group("sites")],
        open_box: Some(0..3),
        name_field: None,
    }
}

fn color([r, g, b, _]: [u8; 4]) -> Color {
    let channel = |byte: u8| f32::from(byte) / 255.0;
    Color::new(channel(r), channel(g), channel(b), 1.0)
}

/// Every built-in theme, as many as there are. On the test app's 2x
/// screen the box's left side is 12 px in (a
/// highlight's inset, 6 pt) and its outline 2 px wide. Down the
/// middle of a row in the box that is not marked: the sidebar's
/// ground at 10 px, the outline at 13, the box's fill at 15.
#[test]
fn the_boxs_outline_is_seen_on_every_built_in_theme() {
    let Some(mut t) = TestApp::new() else { return };
    let top = t.app.view.titlebar_height_px();
    let look = SidebarLook {
        width: 460.0,
        top,
        labels: 1.0,
        floating: false,
        plus_lit: false,
    };
    let mut faint = Vec::new();
    for (name, _) in flux_theme::BUILT_IN {
        let theme = built_in(name);
        let renderer = t.app.view.renderer.as_mut().unwrap();
        renderer.set_ui_theme(theme.ui);
        renderer.draw(&Scene {
            sidebar: Some(SidebarStrip {
                list: two_groups(),
                focused: 3,
                hovered: None,
                look,
            }),
            ..Scene::default()
        });
        let row = renderer.sidebar_row_rect(2).unwrap();
        let frame = renderer.capture().unwrap();
        let y = flux_types::num::u32_from_f32(row.y + row.height / 2.0);
        let at = |x: u32| color(frame.pixel(x, y));
        let (ground, outline, fill) = (at(10), at(13), at(15));
        let outside = contrast(outline, ground);
        let inside = contrast(outline, fill);
        if outside < SEEN || inside < SEEN {
            faint.push(format!(
                "{name}: {outside:.2} on the ground, {inside:.2} on the fill"
            ));
        }
    }
    assert!(faint.is_empty(), "outlines under {SEEN}: {faint:#?}");
}
