//! The card beside a hovered sidebar entry.

use flux_types::num;

use crate::keys::Action;

use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// Hovering an entry puts a card beside the panel: the state, the
/// title, the folder in full, the last command and how it went, and
/// what is in front. It goes when the pointer does, and an overlay
/// takes it down.
#[test]
fn a_hovered_entry_shows_its_card() {
    let Some(mut t) = TestApp::new() else { return };
    let folder = std::env::temp_dir().join(format!("flux-card2-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    t.cd(0, &folder);
    assert!(
        t.app.sidebar.last_card.is_none(),
        "no card with nothing hovered"
    );

    the_card_stands_beside_the_hovered_entry(&mut t, &folder);
    the_card_says_how_the_command_is_going(&mut t);
    an_overlay_takes_the_card_down_and_so_does_the_pointer_leaving(&mut t);
    the_card_is_level_with_its_entry_and_goes_with_the_sidebar(&mut t);
    the_card_is_drawn_again_once_the_sidebar_is_forgotten(&mut t);
    the_settings_tab_has_no_card(&mut t);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The lines of the card on show.
fn card_lines(t: &TestApp) -> Vec<String> {
    let (card, ..) = t.app.sidebar.last_card.clone().expect("a card");
    card.lines.into_iter().map(|line| line.text).collect()
}

/// Hovering the first entry: a card beside the panel and near the
/// pointer, with the folder in full and what is in front.
fn the_card_stands_beside_the_hovered_entry(t: &mut TestApp, folder: &std::path::Path) {
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    let (card, left, top) = t.app.sidebar.last_card.clone().expect("a card");
    assert_eq!(card.state, None, "nothing going on");
    assert_eq!(
        left,
        num::u32_from_f32(t.app.sidebar_width_px()),
        "beside the panel"
    );
    assert!(f64::from(top) < y && y < f64::from(top) + 200.0);
    assert_eq!(
        card_lines(t),
        [folder.display().to_string(), "Shell".to_string()],
        "the folder in full, and what is in front"
    );
    let drawn = t
        .app
        .view
        .renderer
        .as_ref()
        .unwrap()
        .sidebar_card_rect()
        .unwrap();
    assert!(drawn.x >= num::f32_from_u32(left) && drawn.width > 0.0);
}

/// A command runs and its program names the session; then it fails.
/// The card says each as it happens.
fn the_card_says_how_the_command_is_going(t: &mut TestApp) {
    t.feed(0, b"cargo build --release\r\n");
    t.feed(0, RUNNING);
    TestApp::command_under_way();
    t.feed(0, b"\x1b]2;Building\x07");
    let (card, ..) = t.app.sidebar.last_card.clone().unwrap();
    assert_eq!(
        card.state.map(|(_, words)| words).as_deref(),
        Some("Working")
    );
    let lines = card_lines(t);
    assert_eq!(lines[0], "Building");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("cargo build --release · running")),
        "{lines:?}"
    );

    // It fails.
    t.feed(0, &finished(3));
    t.feed(0, PROMPT);
    let lines = card_lines(t);
    assert!(!lines.contains(&"Building".to_string()), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("cargo build --release · failed (3) · ")),
        "{lines:?}"
    );
}

/// An overlay takes the card down; so does the pointer leaving.
fn an_overlay_takes_the_card_down_and_so_does_the_pointer_leaving(t: &mut TestApp) {
    t.act(Action::ShowShortcuts);
    assert!(t.app.sidebar.last_card.is_none());
    assert!(
        t.app
            .view
            .renderer
            .as_ref()
            .unwrap()
            .sidebar_card_rect()
            .is_none()
    );
    t.act(Action::ShowShortcuts);
    assert!(
        t.app.sidebar.last_card.is_some(),
        "the pointer is still there"
    );
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    assert!(t.app.sidebar.last_card.is_none());
}

/// The card is level with its entry, and goes with the sidebar.
fn the_card_is_level_with_its_entry_and_goes_with_the_sidebar(t: &mut TestApp) {
    t.act(Action::NewTab);
    let entry_h = t.app.view.renderer.as_ref().unwrap().sidebar_entry_height();
    let (x, y0) = t.sidebar_entry(0);
    t.move_to(x, y0);
    let (_, _, top0) = t.app.sidebar.last_card.clone().unwrap();
    let (x, y1) = t.sidebar_entry(1);
    t.move_to(x, y1);
    let (_, _, top1) = t.app.sidebar.last_card.clone().unwrap();
    assert_eq!(top1 - top0, num::u32_from_f32(entry_h));
    t.act(Action::ToggleSidebar);
    assert!(
        t.app.sidebar.last_card.is_none(),
        "a card for a hidden sidebar"
    );
    assert!(
        t.app
            .view
            .renderer
            .as_ref()
            .unwrap()
            .sidebar_card_rect()
            .is_none()
    );
    t.act(Action::ToggleSidebar);
    t.act(Action::CloseTab);
}

/// New colors or a new text size: the card is drawn again.
fn the_card_is_drawn_again_once_the_sidebar_is_forgotten(t: &mut TestApp) {
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    assert!(t.app.sidebar.last_card.is_some());
    t.app.sidebar.forget();
    assert!(t.app.sidebar.last_card.is_none());
    t.app.update_sidebar();
    assert!(t.app.sidebar.last_card.is_some());
}

/// The settings tab has no card.
fn the_settings_tab_has_no_card(t: &mut TestApp) {
    t.act(Action::OpenSettings);
    let (x, y) = t.sidebar_entry(1);
    t.move_to(x, y);
    assert_eq!(t.app.sidebar.hover, Some(1));
    assert!(t.app.sidebar.last_card.is_none());
}
