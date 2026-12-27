use flux_keys::{Action, found, rank};

fn labels(typed: &str) -> Vec<&'static str> {
    found(typed).into_iter().map(Action::label).collect()
}

#[test]
fn with_nothing_typed_every_action_is_there_but_the_palette() {
    let all: Vec<Action> = Action::ALL
        .iter()
        .copied()
        .filter(|action| *action != Action::CommandPalette)
        .collect();
    assert_eq!(found(""), all);
    assert_eq!(found("   "), all);
}

#[test]
fn what_is_typed_finds_the_action_meant_first() {
    assert_eq!(labels("sr")[0], "Split right");
    assert_eq!(labels("copy")[0], "Copy");
    assert_eq!(labels("paste")[0], "Paste");
    assert_eq!(labels("side")[0], "Toggle sidebar");
    assert_eq!(labels("keys")[0], "Keyboard shortcuts");
    assert_eq!(labels("close p")[0], "Close pane");
    assert_eq!(
        labels("co")[0],
        "Copy",
        "a word's start before two words' firsts"
    );
    assert_eq!(labels("cl")[0], "Close tab");
}

#[test]
fn the_tab_actions_come_first_for_tab() {
    let tab = labels("tab");
    let tabs = ["New tab", "Next tab", "Close tab", "Previous tab"];
    for label in tabs {
        let at = tab.iter().position(|found| *found == label);
        assert!(at.is_some_and(|at| at < tabs.len()), "{label}: {tab:?}");
    }
}

#[test]
fn the_palette_is_never_found() {
    assert!(!found("command").contains(&Action::CommandPalette));
    assert!(!found("palette").contains(&Action::CommandPalette));
}

#[test]
fn the_words_typed_may_come_in_any_order() {
    assert_eq!(labels("left pane")[0], "Focus pane to the left");
    assert_eq!(labels("right split"), ["Split right"]);
    assert_eq!(labels("tab chanqe"), [""; 0], "every word must be found");
    assert_eq!(labels("pane sideways"), [""; 0]);
}

#[test]
fn letters_in_the_order_typed_come_before_words_in_any_order() {
    let in_order = rank("pane b", "Focus pane below");
    let out_of_order = rank("pane b", "Bigger pane");
    assert!(in_order.is_some() && out_of_order.is_some());
    assert!(in_order > out_of_order);
    // However many points the words alone come to.
    assert!(rank("pe b", "Focus pane below") > rank("pe b", "B pe"));
    assert_eq!(rank("zz pane", "Focus pane below"), None);
}

#[test]
fn a_word_typed_twice_needs_its_letters_twice() {
    assert_eq!(rank("the the", "Change theme"), None);
    assert_eq!(rank("theme theme change", "Change theme"), None);
    assert_eq!(rank("tab tab", "Next tab"), None);
    assert!(rank("pane pane focus", "Focus pane to pane").is_some());
    assert!(rank("theme change", "Change theme").is_some());
    assert!(rank("e theme", "Change theme").is_some());
}

#[test]
fn of_two_found_alike_the_shorter_label_is_first() {
    assert!(rank("copy", "Copy") > rank("copy", "Copy last block output"));
    assert!(rank("tab", "Next tab") > rank("tab", "Text grab"));
}

#[test]
fn case_does_not_matter() {
    assert_eq!(rank("SPLIT", "split down"), rank("split", "Split down"));
}
