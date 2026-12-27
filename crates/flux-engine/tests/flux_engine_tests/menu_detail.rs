// The card beside a menu of a folder's entries: what the disk is asked of the
// row the menu stands on, and what is said of it. The test answers for the
// disk.

use flux_drawlist::Item;
use flux_engine::{DetailAsked, DetailFound, News};
use flux_input::{Modifiers, NamedKey};
use flux_lookup::{Entry, What};
use flux_testlog::logged;
use flux_testscene::named;

use crate::box_pane::Pane;
use crate::completion::{asks, at_work, is_told};
use crate::drive::handed;

// A menu of these, after `ls `: a second Tab opens it where the first filled
// in what they share.
fn offered(names: &[&str]) -> Pane {
    let mut pane = at_work();
    pane.types("ls ");
    for _ in 0..2_u8 {
        if pane.menu().is_none() {
            let wanted = asks(&mut pane);
            is_told(&mut pane, &wanted, names);
        }
    }
    assert!(pane.menu().is_some(), "a menu of {names:?}");
    pane
}

fn of(pane: &Pane, path: &str) -> DetailAsked {
    DetailAsked {
        pane: pane.id,
        path: path.into(),
    }
}

fn is(asked: DetailAsked, what: What) -> News {
    let entry = Entry::There {
        what,
        changed: Some(0),
        mode: 0o100_644,
    };
    News::Detail(DetailFound { asked, entry })
}

fn a_file(asked: DetailAsked) -> News {
    is(asked, What::File { bytes: 4_210 })
}

fn hears(pane: &mut Pane, news: News) -> bool {
    pane.router.hear(news, handed(pane.now))
}

fn moves(pane: &mut Pane, key: NamedKey) {
    assert!(pane.presses(named(key), Modifiers::default()));
}

// What the card beside the menu says, top first: all that is drawn after the
// second box on a menu's ground. Nothing where there is none.
fn beside(pane: &Pane) -> Vec<String> {
    let list = pane.router.draw_list(handed(pane.now));
    let ground = pane.router.theme().ui.popup_bg;
    let is_a_card = |item: &&Item| matches!(item, Item::Rect { color, outline, .. } if *color == ground && outline.is_some());
    let Some(card) = list.items().iter().filter(is_a_card).nth(1) else {
        return Vec::new();
    };
    let its_own = list.items().iter().skip_while(|item| *item != card);
    its_own
        .filter_map(|item| match item {
            Item::Text(text) => Some(text.content.clone()),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Icon { .. } | Item::CellGrid(_) => None,
        })
        .collect()
}

#[test]
fn the_row_a_menu_stands_on_is_looked_at_once_and_what_is_there_is_said_beside_it() {
    let mut pane = offered(&["foo.txt", "foobar"]);
    let asked = pane.looked_at.asked_closely();
    assert_eq!(asked, [of(&pane, "/work/foo.txt")]);
    assert_eq!(beside(&pane), [""; 0], "nothing until the disk has said");
    let found = a_file(of(&pane, "/work/foo.txt"));
    assert!(hears(&mut pane, found));
    assert_eq!(
        beside(&pane),
        [
            "foo.txt",
            "File \u{b7} 4.2 KB",
            "Changed just now",
            "rw-r--r--"
        ]
    );
    pane.types("");
    assert_eq!(pane.looked_at.asked_closely(), [], "once a row");
}

#[test]
fn on_another_row_that_one_is_looked_at_and_an_answer_for_the_row_left_is_dropped() {
    let mut pane = offered(&["foo.txt", "foobar/"]);
    let first = pane.looked_at.asked_closely().remove(0);
    moves(&mut pane, NamedKey::ArrowDown);
    assert_eq!(pane.looked_at.asked_closely(), [of(&pane, "/work/foo.txt")]);
    assert!(!hears(&mut pane, a_file(first)), "the menu left that row");
    assert_eq!(beside(&pane), [""; 0]);
}

// Folders are first in a menu, so the folder is the row it opens on.
#[test]
fn a_folder_says_how_many_it_holds_and_what_was_said_of_a_row_is_gone_on_the_next() {
    let mut pane = offered(&["foo.txt", "foobar/"]);
    let folder = pane.looked_at.asked_closely().remove(0);
    assert_eq!(folder, of(&pane, "/work/foobar"));
    assert!(hears(
        &mut pane,
        is(folder, What::Folder { items: Some(20) })
    ));
    assert_eq!(
        beside(&pane),
        [
            "foobar/",
            "Directory \u{b7} 20 items",
            "Changed just now",
            "rw-r--r--"
        ]
    );
    moves(&mut pane, NamedKey::ArrowDown);
    assert_eq!(beside(&pane), [""; 0], "the file's is not known yet");
    moves(&mut pane, NamedKey::ArrowUp);
    assert_eq!(
        pane.looked_at.asked_closely(),
        [of(&pane, "/work/foo.txt"), of(&pane, "/work/foobar")],
        "each as the menu comes to it"
    );
}

#[test]
fn an_answer_that_comes_once_the_menu_is_closed_is_dropped() {
    let mut pane = offered(&["foo.txt", "foobar"]);
    let asked = pane.looked_at.asked_closely().remove(0);
    moves(&mut pane, NamedKey::Escape);
    assert_eq!(pane.menu(), None);
    assert!(!hears(&mut pane, a_file(asked)));
}

#[test]
fn a_menu_of_branches_asks_the_disk_nothing() {
    let mut pane = at_work();
    pane.types("git switch ");
    let wanted = asks(&mut pane);
    is_told(&mut pane, &wanted, &["main", "more"]);
    if pane.menu().is_none() {
        let again = asks(&mut pane);
        is_told(&mut pane, &again, &["main", "more"]);
    }
    assert!(pane.menu().is_some());
    assert_eq!(pane.looked_at.asked_closely(), []);
}

#[test]
fn nothing_looked_at_or_found_there_is_in_the_log() {
    let ((), lines) = logged(|| {
        let mut pane = offered(&["SECRET-a", "SECRET-b"]);
        let asked = pane.looked_at.asked_closely().remove(0);
        let link = What::Link {
            to: Some("SECRET-c".to_owned()),
        };
        assert!(hears(&mut pane, is(asked.clone(), link)));
        let of_another = a_file(of(&pane, "/work/SECRET-gone"));
        hears(&mut pane, of_another);
        moves(&mut pane, NamedKey::Escape);
        hears(&mut pane, a_file(asked));
    });
    assert!(!format!("{lines:?}").contains("SECRET"), "{lines:?}");
}
