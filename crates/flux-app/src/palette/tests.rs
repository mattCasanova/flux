//! Tests of the cheat sheet, the palette and how a query is scored.

use super::*;
use crate::keys::NO_DEFAULT_CHORD;

fn keymap() -> Keymap {
    Keymap::defaults_for(true)
}

fn labels(actions: &[Action]) -> Vec<&'static str> {
    actions.iter().map(|a| a.info().label).collect()
}

#[test]
fn cheat_sheet_lists_every_action_once_with_its_chord() {
    let sheet = cheat_sheet(&keymap());
    let rows: Vec<&OverlayRow> = sheet.sections.iter().flat_map(|s| &s.rows).collect();
    for action in Action::ALL {
        if action.group_index().is_some() {
            continue;
        }
        let label = action.info().label;
        assert_eq!(
            rows.iter().filter(|r| r.label == label).count(),
            1,
            "{label}"
        );
    }
    let cmd = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Super"
    };
    let groups: Vec<_> = rows
        .iter()
        .filter(|r| r.label.starts_with("Go to group"))
        .collect();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].label, "Go to group 1–9");
    assert_eq!(groups[0].hint, format!("{cmd}+1 … {cmd}+9"));
    let split = rows.iter().find(|r| r.label == "Split right").unwrap();
    assert_eq!(split.hint, format!("{cmd}+Enter"));
    assert_eq!(sheet.columns, 2);
    assert!(sheet.query.is_none() && sheet.selected.is_none());
}

/// Every action shows in each place a user looks for its key: on the
/// keyboard shortcuts screen, under its category, with its chord (a
/// digit in the one row of the nine, whose ends it shows, in a run its
/// own chord is part of); in the command palette, when its label is
/// typed; and in one menu. The palette alone is not in the palette:
/// it is open already. The actions on `NO_DEFAULT_CHORD` (the owner's
/// word, 2026-12-17: rename with the mouse) show as unbound; every
/// other has a chord, and one of those with a chord fails too, so the
/// list cannot go stale.
#[test]
fn every_action_shows_in_the_shortcuts_the_palette_and_a_menu() {
    let keymap = keymap();
    let sheet = cheat_sheet(&keymap);
    let in_menus = crate::menu::listed_actions();
    let first = hint(&keymap, Action::Group1);
    for action in Action::ALL {
        let info = action.info();
        let (label, shown) = match action.group_index() {
            Some(n) => {
                let own = first.replace('1', &(n + 1).to_string());
                assert_eq!(hint(&keymap, *action), own, "{action:?}");
                let last = hint(&keymap, Action::Group9);
                ("Go to group 1–9".to_string(), format!("{first} … {last}"))
            }
            None => (info.label.to_string(), hint(&keymap, *action)),
        };
        assert_eq!(
            shown == UNBOUND,
            NO_DEFAULT_CHORD.contains(action),
            "{action:?}: no chord, or one where none is agreed"
        );
        let heading = Some(info.category.label().to_string());
        let section = sheet.sections.iter().find(|s| s.heading == heading);
        let rows = &section.unwrap_or_else(|| panic!("{heading:?}")).rows;
        let row = rows.iter().find(|row| row.label == label);
        assert_eq!(row.map(|row| &row.hint), Some(&shown), "{action:?}");

        if *action != Action::CommandPalette {
            let mut palette = Palette::default();
            palette.type_text(info.label);
            assert!(palette.results().contains(action), "{action:?}");
        }
        let menus = in_menus.iter().filter(|listed| *listed == action).count();
        assert_eq!(menus, 1, "{action:?} is in {menus} menus");
    }
}

#[test]
fn cheat_sheet_follows_rebinding_and_marks_unbound_actions() {
    let overrides = std::collections::HashMap::from([
        ("find".to_string(), "ctrl+alt+f".to_string()),
        ("undo".to_string(), String::new()),
        ("group_1".to_string(), String::new()),
    ]);
    let sheet = cheat_sheet(&keymap().with_overrides(&overrides));
    let hint_of = |label: &str| {
        sheet
            .sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|r| r.label == label)
            .map(|r| r.hint.clone())
            .unwrap()
    };
    assert_eq!(hint_of("Find in scrollback"), "Ctrl+Alt+F");
    assert_eq!(hint_of("Undo"), UNBOUND);
    assert_eq!(hint_of("Go to group 1–9"), UNBOUND);
}

#[test]
fn cheat_sheet_groups_follow_category_order_and_end_with_fixed_keys() {
    let sheet = cheat_sheet(&keymap());
    let headings: Vec<_> = sheet
        .sections
        .iter()
        .map(|s| s.heading.clone().unwrap())
        .collect();
    assert_eq!(
        headings,
        [
            "Tabs",
            "Groups",
            "Panes",
            "Blocks",
            "Edit",
            "Scroll",
            "View",
            "Input box",
            "Changes column"
        ]
    );
}

/// Each of the column's keys is on the sheet, in the row of what it
/// does, and each thing it does has one row.
#[test]
fn every_column_key_is_in_the_shortcuts_screen() {
    let sheet = cheat_sheet(&keymap());
    let column = sheet
        .sections
        .iter()
        .find(|s| s.heading.as_deref() == Some("Changes column"))
        .unwrap();
    for (key, _, what) in COLUMN_KEYS {
        let rows: Vec<_> = column.rows.iter().filter(|r| r.label == *what).collect();
        assert_eq!(rows.len(), 1, "{what}");
        assert!(
            rows[0].hint.split(" / ").any(|shown| shown == *key),
            "{key} is not in {:?}",
            rows[0].hint
        );
    }
    let next = column.rows.iter().find(|r| r.label == "Next file").unwrap();
    assert_eq!(next.hint, "j / Down");
}

#[test]
fn score_needs_every_character_in_order() {
    assert!(score("split", "Split right").is_some());
    assert!(score("sr", "Split right").is_some());
    assert!(score("SPLIT", "split down").is_some());
    assert!(score("tils", "Split right").is_none());
    assert!(score("splitx", "Split right").is_none());
    assert!(score("", "anything").is_some());
    assert!(score("new tab", "New tab").is_some(), "spaces are ignored");
    assert_eq!(score("x", ""), None, "nothing matches an empty label");
    assert!(score("", "").is_some());
}

/// Ranking over the real registry, for the words people will type.
#[test]
fn common_queries_rank_the_obvious_action_first() {
    let top = |query: &str| {
        let mut palette = Palette::default();
        palette.type_text(query);
        labels(&palette.results())
    };
    let scroll = top("scroll");
    assert!(scroll[0].starts_with("Scroll"), "{scroll:?}");
    let find = scroll
        .iter()
        .position(|l| *l == "Find in scrollback")
        .unwrap();
    assert_eq!(find, 4, "after the four scroll actions: {scroll:?}");

    let tab = top("tab");
    let tabs = [
        "New tab",
        "Next tab",
        "Close tab",
        "Previous tab",
        "Rename tab",
    ];
    for label in tabs {
        let at = tab.iter().position(|l| *l == label).unwrap();
        assert!(at < tabs.len(), "{label} below the tab actions: {tab:?}");
    }

    assert_eq!(top("sr")[0], "Split right");
    assert_eq!(top("copy")[0], "Copy");
    assert_eq!(top("paste")[0], "Paste");
    assert_eq!(top("find")[0], "Find in scrollback");
    assert_eq!(top("side")[0], "Toggle sidebar");
    assert_eq!(top("keys")[0], "Keyboard shortcuts");
    assert_eq!(top("close p")[0], "Close pane");
    // A prefix beats the same letters as initials.
    assert_eq!(top("co")[0], "Copy");
    assert_eq!(top("cl")[0], "Close tab");
    assert_eq!(top("next b")[0], "Select next block");
}

/// The words of a query may come in any order: each is looked for
/// on its own, and all must be found.
#[test]
fn the_words_of_a_query_match_in_any_order() {
    let found = |query: &str| {
        let mut palette = Palette::default();
        palette.type_text(query);
        labels(&palette.results())
    };
    assert_eq!(found("theme change"), ["Change theme"]);
    assert_eq!(found("page up")[0], "Scroll up one page");
    assert_eq!(found("line down")[0], "Scroll down one line");
    assert_eq!(found("left pane")[0], "Focus pane to the left");
    assert_eq!(found("block copy"), ["Copy last block output"]);
    // Every word must be found.
    assert_eq!(found("theme chanqe"), [""; 0]);
    assert_eq!(found("page sideways"), [""; 0]);
}

/// A label that has the query's characters in the order typed is
/// ranked as it was before words could be out of order, and ahead of
/// every label that only has the words.
#[test]
fn a_query_in_order_ranks_ahead_of_one_out_of_order() {
    let mut palette = Palette::default();
    palette.type_text("tab n");
    // In order: "Move TAB dowN", the one label with an `n` after
    // `tab`. Only the words in any order find "New tab" and "Next
    // tab", and they come after.
    let found = labels(&palette.results());
    assert_eq!(found[..3], ["Move tab down", "New tab", "Next tab"]);

    let in_order = rank("pane b", "Focus pane below").unwrap();
    let out_of_order = rank("pane b", "Bigger pane").unwrap();
    assert_eq!(
        in_order,
        (true, score("pane b", "Focus pane below").unwrap())
    );
    assert!(!out_of_order.0);
    assert!(in_order > out_of_order);
    // However good the words are on their own.
    let words = rank("b pane", "B pane").unwrap();
    assert!(words.0);
    let weak = rank("pe b", "Focus pane below").unwrap();
    let strong = rank("pe b", "B pe").unwrap();
    assert!(weak.0 && !strong.0 && weak > strong);
    // The sum of the words, each scored as a query of its own.
    assert_eq!(
        strong.1,
        score("pe", "B pe").unwrap() + score("b", "B pe").unwrap()
    );
    assert_eq!(rank("zz pane", "Focus pane below"), None);

    // With the real actions: `split r` in order is "Split right";
    // "Reset text size" has both words but out of order, and comes
    // after.
    let mut palette = Palette::default();
    palette.type_text("s re");
    let found = labels(&palette.results());
    let last_in_order = found
        .iter()
        .rposition(|label| score("s re", label).is_some())
        .unwrap();
    let first_out = found
        .iter()
        .position(|label| score("s re", label).is_none())
        .expect("a label with the words out of order");
    assert!(last_in_order < first_out, "{found:?}");
}

/// Each word of a query out of order needs letters of its own: a
/// word typed twice does not match the same letters twice.
#[test]
fn words_out_of_order_do_not_share_letters() {
    assert_eq!(rank("the the", "Change theme"), None);
    assert_eq!(rank("theme theme change", "Change theme"), None);
    assert_eq!(rank("tab tab", "Next tab"), None);
    // Twice in the label: twice in the query is found.
    assert!(rank("pane pane focus", "Focus pane to pane").is_some());
    assert!(rank("theme change", "Change theme").is_some());
    // A longer word is placed first, so a short one cannot take a
    // letter it needs: `e` has the first `e`, `theme` the rest.
    assert!(rank("e theme", "Change theme").is_some());
    assert_eq!(
        rank("ee theme g", "Change theme"),
        None,
        "only one `e` is left"
    );
}

#[test]
fn score_takes_the_best_alignment_not_the_leftmost() {
    // Leftmost would spend the `t` on "Next" and lose the run.
    assert_eq!(score("tab", "Next tab"), score("tab", "Pick tab"));
    assert!(score("tab", "Next tab").unwrap() > score("tab", "Text grab").unwrap());
}

/// With a program owning the keyboard the input box is out of
/// play; the palette must not offer what the chords refuse.
#[test]
fn prompt_only_actions_are_hidden_while_a_program_owns_the_keyboard() {
    let mut palette = Palette {
        pty_owns_keyboard: true,
        ..Palette::default()
    };
    let offered = palette.results();
    assert!(!offered.is_empty());
    for action in &offered {
        assert!(action.allowed_in_raw(), "{action:?}");
    }
    assert!(offered.contains(&Action::Paste) && offered.contains(&Action::NewTab));
    palette.type_text("undo");
    assert_eq!(palette.picked(), None);
    palette.pty_owns_keyboard = false;
    assert_eq!(palette.picked(), Some(Action::Undo));
}

#[test]
fn score_prefers_word_starts_and_runs() {
    let sr_split = score("sr", "Split right").unwrap();
    let sr_scroll = score("sr", "Scroll up one line");
    assert!(sr_scroll.is_none_or(|s| s < sr_split));
    // A contiguous run beats the same letters scattered.
    assert!(score("pas", "Paste").unwrap() > score("pas", "Previous tabs").unwrap_or(0));
    // Equal quality: the shorter label wins.
    assert!(score("copy", "Copy").unwrap() > score("copy", "Copy last block output").unwrap());
}

#[test]
fn empty_query_lists_everything_but_the_palette_and_groups_2_to_9() {
    let all = Palette::default().results();
    assert!(!all.contains(&Action::CommandPalette));
    assert!(all.contains(&Action::Group1) && !all.contains(&Action::Group2));
    assert!(all.contains(&Action::ShowShortcuts));
    assert_eq!(all.len(), Action::ALL.len() - 1 - 8);
    assert_eq!(all[0], Action::NewTab, "registry order");
}

#[test]
fn typing_filters_ranks_and_resets_the_selection() {
    let mut palette = Palette::default();
    palette.step(3);
    assert_eq!(palette.selected, 3);
    palette.type_text("split");
    assert_eq!(palette.selected, 0);
    assert_eq!(labels(&palette.results()), ["Split down", "Split right"]);
    palette.type_text(" r");
    assert_eq!(labels(&palette.results()), ["Split right"]);
    assert_eq!(palette.picked(), Some(Action::SplitRight));
    palette.type_text("zzz");
    assert!(palette.results().is_empty());
    assert_eq!(palette.picked(), None);
    palette.backspace();
    assert_eq!(palette.query, "split rzz");
}

/// "group" finds the group actions before the row of nine.
#[test]
fn a_group_query_ranks_the_nine_after_the_rest() {
    let mut palette = Palette::default();
    palette.type_text("group");
    let group = labels(&palette.results());
    let go_to = group
        .iter()
        .position(|l| l.starts_with("Go to group"))
        .unwrap();
    for label in ["New group", "Next group", "Previous group"] {
        let at = group.iter().position(|l| *l == label).unwrap();
        assert!(at < go_to, "{label} below Go to group: {group:?}");
    }
}

#[test]
fn go_to_group_n_is_reachable_by_typing() {
    let mut palette = Palette::default();
    palette.type_text("group 7");
    assert_eq!(palette.picked(), Some(Action::Group7));
}

#[test]
fn step_clamps_at_both_ends() {
    let mut palette = Palette::default();
    palette.step(-5);
    assert_eq!(palette.selected, 0);
    palette.step(1000);
    assert_eq!(palette.selected, palette.results().len() - 1);
}

#[test]
fn panel_scrolls_its_window_to_keep_the_selection_visible() {
    let mut palette = Palette::default();
    let total = palette.results().len();
    let panel = palette.panel(&keymap(), 5);
    assert_eq!(panel.sections[0].rows.len(), 5);
    assert_eq!(panel.selected, Some(0));
    assert_eq!(panel.sections[0].rows[0].label, "New tab");
    assert!(panel.footer.starts_with(&format!("1 of {total}")));

    palette.step(6);
    let panel = palette.panel(&keymap(), 5);
    assert_eq!(panel.selected, Some(4), "selection sits on the last row");
    let picked = palette.picked().unwrap().info().label;
    assert_eq!(panel.sections[0].rows[4].label, picked);
    assert_eq!(panel.query.as_deref(), Some(""));
}

#[test]
fn panel_keeps_one_width_whatever_is_typed() {
    let mut palette = Palette::default();
    let empty = palette.panel(&keymap(), 5).min_column_cells;
    palette.type_text("copy");
    let typed = palette.panel(&keymap(), 5).min_column_cells;
    palette.type_text("zzzz");
    let none = palette.panel(&keymap(), 5).min_column_cells;
    assert!(empty > 0);
    assert_eq!((empty, empty), (typed, none));
}

/// Not an assertion — a camera. With `FLUX_SNAPSHOT_DIR` set (and
/// a GPU), draws the real cheat sheet and palette to PNGs there so
/// they can be looked at. Does nothing otherwise.
#[test]
fn snapshot_overlays_when_asked() {
    let Some(dir) = std::env::var_os("FLUX_SNAPSHOT_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    let theme = flux_types::ResolvedTheme::default();
    let font = flux_renderer::TerminalFont {
        family: "Menlo",
        size: 28.0,
        line_height: 1.2,
    };
    let style = flux_renderer::GlyphStyle::Regular;
    let mut renderer = flux_renderer::Renderer::new_headless(2400, 1500, font, style)
        .expect("FLUX_SNAPSHOT_DIR is set, so a GPU is required");
    renderer.set_clear_color(theme.background);
    renderer.set_ui_theme(theme.ui);
    renderer.set_ui_scale(2.0);
    renderer.set_content_top(68.0);
    renderer.set_titlebar(68.0, 156.0);

    let shots: [(&str, OverlayPanel); 3] = [
        ("cheat-sheet", cheat_sheet(&keymap())),
        ("palette-empty", Palette::default().panel(&keymap(), 14)),
        ("palette-typed", {
            let mut palette = Palette::default();
            palette.type_text("pane");
            palette.step(1);
            palette.panel(&keymap(), 14)
        }),
    ];
    for (name, panel) in shots {
        renderer.set_overlay(Some(&panel));
        let path = dir.join(format!("{name}.png"));
        renderer
            .capture()
            .expect("capture")
            .write_png(&path)
            .expect("write png");
        eprintln!("wrote {}", path.display());
    }
}

#[test]
fn panel_with_no_results_has_no_selection() {
    let mut palette = Palette::default();
    palette.type_text("qqqq");
    let panel = palette.panel(&keymap(), 5);
    assert!(panel.sections[0].rows.is_empty());
    assert_eq!(panel.selected, None);
    assert!(panel.footer.starts_with("No matching command"));
}
