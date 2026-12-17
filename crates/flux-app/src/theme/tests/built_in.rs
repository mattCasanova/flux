//! The themes built into Flux: each is clean, whole and readable.

use super::*;

#[test]
fn every_built_in_theme_is_clean() {
    let themes = Themes::built_in();
    for (name, _) in BUILT_IN {
        let loaded = themes.load(name).unwrap();
        assert_eq!(loaded.problems, Vec::<String>::new(), "{name}");
        assert_ne!(loaded.title, name, "{name} has a display name");
    }
    assert_eq!(themes.names().len(), BUILT_IN.len());
    assert!(themes.names().contains(&DEFAULT_THEME.to_string()));
}

/// The config Flux writes on first run names every built-in theme,
/// in the picker's order, and marks the default.
#[test]
fn the_default_config_lists_every_built_in_theme() {
    let config = include_str!("../../../../../resources/default-config.toml");
    let list: Vec<&str> = config
        .lines()
        .skip_while(|line| *line != "# Built in:")
        .skip(1)
        .take_while(|line| *line != "#")
        .collect();
    let names: Vec<&str> = list
        .iter()
        .filter_map(|line| line.strip_prefix('#')?.split_whitespace().next())
        .collect();
    let built_in: Vec<&str> = BUILT_IN.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, built_in);
    let default = format!("#   {DEFAULT_THEME} ");
    let marked = list.iter().find(|line| line.starts_with(&default)).unwrap();
    assert!(marked.ends_with("(the default)"), "{marked}");
    let name_line = config
        .lines()
        .skip_while(|line| *line != "[theme]")
        .find(|line| line.starts_with("name = "));
    assert_eq!(
        name_line,
        Some(format!("name = \"{DEFAULT_THEME}\"").as_str())
    );
}

/// The default theme as a file is the look Flux has always had:
/// every color, chrome included, is the one the code held.
#[test]
fn the_default_theme_file_is_the_look_flux_always_had() {
    let file = Themes::built_in().load(DEFAULT_THEME).unwrap().theme;
    let code = ResolvedTheme::default();
    assert!(same(file.background, code.background));
    assert!(same(file.foreground, code.foreground));
    assert!(same(file.cursor, code.cursor));
    assert!(same(file.block_header, code.block_header));
    assert!(same(file.block_failed, code.block_failed));
    for index in 0..16 {
        assert!(same(file.ansi(index), code.ansi(index)), "color {index}");
    }
    let slots = ui_slots();
    assert_eq!(slots.len(), UiColors::NAMES.len());
    for (name, slot) in slots {
        let (file, code) = (slot(&file.ui), slot(&code.ui));
        assert!(same(file, code), "{name}: file {file:?}, code {code:?}");
    }
}

/// Reads one chrome color out of a theme's.
type ReadSlot = fn(&UiColors) -> Color;

/// Every chrome color by name, and where it is read from.
fn ui_slots() -> Vec<(&'static str, ReadSlot)> {
    vec![
        ("accent", |ui| ui.accent),
        ("divider", |ui| ui.divider),
        ("cursor", |ui| ui.cursor),
        ("cursor_text", |ui| ui.cursor_text),
        ("selection", |ui| ui.selection),
        ("block_selected", |ui| ui.block_selected),
        ("search_match", |ui| ui.search_match),
        ("search_focus", |ui| ui.search_focus),
        ("scrollbar_thumb", |ui| ui.scrollbar_thumb),
        ("scrollbar_track", |ui| ui.scrollbar_track),
        ("tab_bg", |ui| ui.tab_bg),
        ("tab_text", |ui| ui.tab_text),
        ("tab_focused_bg", |ui| ui.tab_focused_bg),
        ("tab_focused_text", |ui| ui.tab_focused_text),
        ("sidebar_running", |ui| ui.sidebar_running),
        ("sidebar_finished", |ui| ui.sidebar_finished),
        ("sidebar_failed", |ui| ui.sidebar_failed),
        ("sidebar_bell", |ui| ui.sidebar_bell),
        ("sidebar_blocked", |ui| ui.sidebar_blocked),
        ("titlebar_bg", |ui| ui.titlebar_bg),
        ("input_text", |ui| ui.input_text),
        ("input_dim", |ui| ui.input_dim),
        ("popup_bg", |ui| ui.popup_bg),
        ("popup_selected_bg", |ui| ui.popup_selected_bg),
        ("popup_selected_text", |ui| ui.popup_selected_text),
        ("popup_directory", |ui| ui.popup_directory),
        ("popup_file", |ui| ui.popup_file),
        ("popup_symlink", |ui| ui.popup_symlink),
        ("notice_bg", |ui| ui.notice_bg),
        ("notice_text", |ui| ui.notice_text),
        ("sticky_bg", |ui| ui.sticky_bg),
        ("sticky_failed_bg", |ui| ui.sticky_failed_bg),
        ("sticky_text", |ui| ui.sticky_text),
        ("sticky_failed_text", |ui| ui.sticky_failed_text),
        ("pane_accent", |ui| ui.pane_accent),
        ("input_rule", |ui| ui.input_rule),
        ("input_prompt", |ui| ui.input_prompt),
    ]
}

/// The reference theme sets every chrome slot, so that it shows a
/// writer all of them.
#[test]
fn the_reference_theme_names_every_slot() {
    let (_, text) = BUILT_IN[0];
    let table: toml::Table = text.parse().unwrap();
    let ui = table["ui"].as_table().unwrap();
    for name in UiColors::NAMES {
        assert!(ui.contains_key(name), "[ui] {name} is not in the reference");
    }
    for key in ANSI_KEYS {
        assert!(table.contains_key(key), "{key} is not in the reference");
    }
}
/// Every built-in theme keeps its chrome text readable on the
/// surface it sits on. Dim text and accents are held to 3:1.
/// Body text is held to nearly what the theme's own text has on
/// its own background (some palettes are soft by design), and
/// never needs more than 4.5:1.
/// A built-in theme says every color itself. Flux's rules for
/// working a color out from the others are for themes people
/// write, which may leave things out; a theme Flux ships leaves
/// nothing to them (Matt, 2026-12-15). A new color slot fails
/// this until every theme has chosen its color for it.
#[test]
fn built_in_themes_set_every_color() {
    for (name, text) in BUILT_IN {
        let table: toml::Table = toml::from_str(text).unwrap();
        for key in ["background", "foreground", "cursor", "block_header"]
            .into_iter()
            .chain(ANSI_KEYS)
        {
            assert!(table.contains_key(key), "{name} does not set `{key}`");
        }
        let ui = table["ui"].as_table().unwrap();
        for key in UiColors::NAMES {
            assert!(ui.contains_key(key), "{name} does not set [ui] `{key}`");
        }
    }
}

#[test]
fn built_in_themes_have_readable_chrome() {
    for (name, _) in BUILT_IN {
        let theme = Themes::built_in().load(name).unwrap().theme;
        let ui = &theme.ui;
        let own = flux_types::contrast(theme.foreground, theme.background);
        let body = (own * 0.85).min(4.5);
        assert!(own >= 4.0, "{name}: its own text is only {own:.2}");
        for (text, surface, least, what) in [
            (ui.tab_text, ui.tab_bg, 3.0, "sidebar text"),
            (ui.tab_focused_text, ui.tab_focused_bg, 3.0, "focused tab"),
            (ui.input_dim, theme.background, 3.0, "dim input text"),
            (ui.input_text, theme.background, body, "input text"),
            (ui.popup_file, ui.popup_bg, body, "menu text"),
            (ui.sticky_text, ui.sticky_bg, body, "sticky header"),
            (ui.notice_text, ui.notice_bg, 4.0, "notice"),
            (
                ui.sticky_failed_text,
                ui.sticky_failed_bg,
                4.0,
                "failed sticky header",
            ),
        ] {
            let contrast = flux_types::contrast(text, surface);
            assert!(
                contrast >= least,
                "{name}: {what} is {contrast:.2}, under {least:.2}"
            );
        }
    }
}
