// A walk through the commands run before, at the box alone.

use flux_cells::Cell;
use flux_history::{Entry, History};
use flux_input::{Composing, KeyInput, Modifiers, NamedKey, Press};
use flux_testscene::{named, typed};
use flux_views::{BoxKey, BoxPaste, InputBox};

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const CTRL: Modifiers = Modifiers {
    control: true,
    ..NONE
};
const COLUMNS: u16 = 40;
const BEGINS: BoxKey = BoxKey::WalkBegins { is_edited: true };

struct Typist {
    input_box: InputBox,
    history: History,
}

type Edit = fn(&mut Typist);

fn entry(command: &str) -> Entry {
    Entry::of(command.as_bytes().to_vec(), None).expect("one that is kept")
}

impl Typist {
    fn with(commands: &[&str]) -> Self {
        let mut history = History::new();
        history.put_after(commands.iter().copied().map(entry).collect());
        Self {
            input_box: InputBox::new(|text| text.chars().map(Cell::new).collect()),
            history,
        }
    }

    fn holds(&mut self, key: &KeyInput, held: Modifiers) -> BoxKey {
        self.input_box.key(key, held, &self.history, COLUMNS)
    }

    fn presses(&mut self, key: NamedKey) -> BoxKey {
        self.holds(&named(key), NONE)
    }

    fn up(&mut self) -> BoxKey {
        self.presses(NamedKey::ArrowUp)
    }

    fn down(&mut self) -> BoxKey {
        self.presses(NamedKey::ArrowDown)
    }

    fn text(&self) -> &str {
        self.input_box.text()
    }

    // The text with a bar where the caret is: what is typed there says so.
    fn shown(&self) -> String {
        let mut marked = self.input_box.clone();
        assert!(marked.composed("|"));
        marked.text().to_owned()
    }
}

#[test]
fn up_goes_back_and_down_forward_to_what_was_being_typed_with_its_caret() {
    let mut typist = Typist::with(&["one", "two"]);
    assert_eq!(typist.input_box.paste("draft"), BoxPaste::Edited);
    typist.presses(NamedKey::ArrowLeft);
    assert_eq!(typist.shown(), "draf|t");
    assert_eq!(typist.down(), BoxKey::Nothing, "no walk is under way");
    for (did, shown) in [
        (BEGINS, "two|"),
        (BoxKey::Edited, "one|"),
        (BoxKey::Nothing, "one|"),
    ] {
        assert_eq!(typist.up(), did);
        assert_eq!(typist.shown(), shown);
    }
    for (did, shown) in [
        (BoxKey::Edited, "two|"),
        (BoxKey::Edited, "draf|t"),
        (BoxKey::Nothing, "draf|t"),
    ] {
        assert_eq!(typist.down(), did);
        assert_eq!(typist.shown(), shown);
    }
    assert_eq!(typist.up(), BEGINS, "another walk");
}

#[test]
fn with_no_history_an_up_changes_nothing_and_still_says_a_walk_would_begin() {
    let mut typist = Typist::with(&[]);
    typist.input_box.paste("draft");
    let would = BoxKey::WalkBegins { is_edited: false };
    assert_eq!((typist.up(), typist.up()), (would, would));
    assert_eq!(typist.down(), BoxKey::Nothing);
    assert_eq!(typist.shown(), "draft|");
}

#[test]
fn any_edit_makes_the_line_the_persons_own_and_no_move_does() {
    let edits: [(&str, Edit); 6] = [
        ("twox", |typist| {
            typist.holds(&typed("x"), NONE);
        }),
        ("tw", |typist| {
            typist.presses(NamedKey::Backspace);
        }),
        ("", |typist| {
            typist.holds(&typed("u"), CTRL);
        }),
        ("two a", |typist| {
            typist.input_box.paste(" a");
        }),
        ("two\u{304b}", |typist| {
            typist.input_box.composed("\u{304b}");
        }),
        ("", |typist| {
            typist.holds(&typed("c"), CTRL);
        }),
    ];
    for (after, edit) in edits {
        let mut typist = Typist::with(&["one", "two"]);
        typist.input_box.paste("draft");
        typist.up();
        edit(&mut typist);
        assert_eq!(typist.text(), after);
        assert_eq!(typist.down(), BoxKey::Nothing, "{after:?} is the line now");
        assert_eq!(typist.up(), BEGINS);
        assert_eq!(typist.text(), "two");
        assert_eq!(typist.down(), BoxKey::Edited);
        assert_eq!(typist.text(), after, "and the draft");
    }
    let mut moved = Typist::with(&["one", "two"]);
    moved.up();
    for key in [NamedKey::ArrowLeft, NamedKey::Home, NamedKey::Delete] {
        moved.presses(key);
    }
    assert_eq!(moved.text(), "wo");
    let mut only_moved = Typist::with(&["one", "two"]);
    only_moved.up();
    only_moved.presses(NamedKey::Home);
    assert_eq!(only_moved.up(), BoxKey::Edited, "the walk goes on");
    assert_eq!(only_moved.shown(), "one|");
}

#[test]
fn enter_ends_the_walk_and_escape_goes_back_to_the_draft() {
    let mut typist = Typist::with(&["one", "two"]);
    typist.input_box.paste("draft");
    typist.up();
    assert_eq!(typist.presses(NamedKey::Enter), BoxKey::Submit);
    assert_eq!(typist.text(), "two");
    assert_eq!(typist.down(), BoxKey::Nothing);
    typist.input_box.clear();
    typist.input_box.paste("draft");
    typist.up();
    typist.up();
    assert_eq!(typist.presses(NamedKey::Escape), BoxKey::Edited);
    assert_eq!(typist.shown(), "draft|");
    assert_eq!(typist.presses(NamedKey::Escape), BoxKey::Nothing);
    typist.up();
    typist.input_box.clear();
    assert_eq!(typist.text(), "");
    assert_eq!(typist.down(), BoxKey::Nothing);
}

#[test]
fn a_redo_in_a_walk_changes_nothing_and_an_undo_has_the_draft_again() {
    let mut typist = Typist::with(&["one", "two"]);
    typist.input_box.paste("draft");
    typist.up();
    assert!(!typist.input_box.redo());
    assert_eq!(
        (typist.text(), typist.input_box.is_walking()),
        ("two", true)
    );
    assert_eq!(typist.down(), BoxKey::Edited);
    assert_eq!(typist.shown(), "draft|");
    typist.up();
    assert!(typist.input_box.undo());
    assert_eq!(typist.shown(), "draft|");
    assert!(!typist.input_box.is_walking());
    assert!(typist.input_box.undo(), "and then what was typed is undone");
    assert_eq!(typist.text(), "");
}

#[test]
fn what_the_shell_hands_back_in_a_walk_goes_before_the_draft_and_is_not_seen_yet() {
    let mut typist = Typist::with(&["one"]);
    typist.input_box.paste("draft");
    typist.up();
    assert!(!typist.input_box.put_in_front("ahead "));
    assert_eq!(typist.shown(), "one|");
    typist.down();
    assert_eq!(typist.shown(), "ahead draft|");
    assert!(typist.input_box.put_in_front("more "));
    assert_eq!(typist.shown(), "more ahead draft|");
}

// Up and Down go through its rows, and on from its first and its last.
#[test]
fn a_command_of_several_lines_is_walked_to_and_through_as_it_is() {
    let of_three = "for f in *; do\n\trm $f\ndone";
    let mut typist = Typist::with(&["one", of_three, "two"]);
    typist.input_box.paste("draft");
    assert_eq!((typist.up(), typist.text()), (BEGINS, "two"));
    let edited = BoxKey::Edited;
    for shown in [
        "for f in *; do\n\trm $f\ndone|",
        "for f in *; do\n|\trm $f\ndone",
        "for |f in *; do\n\trm $f\ndone",
        "one|",
    ] {
        assert_eq!((typist.up(), typist.shown().as_str()), (edited, shown));
    }
    for shown in ["for f in *; do\n\trm $f\ndone|", "two|", "draft|"] {
        assert_eq!((typist.down(), typist.shown().as_str()), (edited, shown));
    }
    assert_eq!(typist.down(), BoxKey::Nothing);
}

#[test]
fn a_walk_begins_from_the_drafts_first_row_and_ends_there_with_the_caret_as_it_was() {
    let mut typist = Typist::with(&["one"]);
    typist.input_box.paste("ab\ncd");
    assert_eq!(
        (typist.up(), typist.shown().as_str()),
        (BoxKey::Edited, "ab|\ncd")
    );
    assert_eq!((typist.up(), typist.text()), (BEGINS, "one"));
    assert_eq!(
        (typist.down(), typist.shown().as_str()),
        (BoxKey::Edited, "ab|\ncd")
    );
    assert_eq!(
        (typist.down(), typist.shown().as_str()),
        (BoxKey::Edited, "ab\ncd|")
    );
    assert_eq!(typist.down(), BoxKey::Nothing);
}

// Without its control character it would be another.
#[test]
fn a_command_the_box_cannot_hold_as_it_is_is_passed_over() {
    let mut typist = Typist::with(&["one", "a\u{1b}b", "a\tb", "a\u{2028}b", "a\rb"]);
    for (did, text) in [
        (BEGINS, "a\u{2028}b"),
        (BoxKey::Edited, "a\tb"),
        (BoxKey::Edited, "one"),
    ] {
        assert_eq!((typist.up(), typist.text()), (did, text));
    }
    let mut none = Typist::with(&["a\u{1b}b"]);
    assert_eq!(none.up(), BoxKey::WalkBegins { is_edited: false });
}

#[test]
fn an_arrow_let_go_or_held_with_another_key_or_while_text_is_composed_walks_nowhere() {
    let mut typist = Typist::with(&["one"]);
    let let_go = KeyInput {
        press: Press::Released,
        ..named(NamedKey::ArrowUp)
    };
    assert_eq!(typist.holds(&let_go, NONE), BoxKey::Nothing);
    assert_eq!(
        typist.holds(&named(NamedKey::ArrowUp), CTRL),
        BoxKey::Nothing
    );
    assert!(typist.input_box.compose(&Composing {
        text: "\u{304b}".to_owned(),
        marked: None,
    }));
    assert_eq!(typist.up(), BoxKey::Nothing);
    assert_eq!(typist.text(), "");
}

#[test]
fn a_walk_keeps_its_place_whatever_comes_before_and_after_it() {
    let mut typist = Typist::with(&["one", "two"]);
    typist.up();
    typist.up();
    typist.history.put_before(vec![entry("zero")]);
    typist.history.put_after(vec![entry("three")]);
    assert_eq!(typist.text(), "one");
    typist.up();
    assert_eq!(typist.text(), "zero");
    let forward: Vec<String> = (0..4_u8)
        .map(|_| {
            typist.down();
            typist.text().to_owned()
        })
        .collect();
    assert_eq!(forward, ["one", "two", "three", ""]);
}

#[test]
fn a_box_in_a_walk_prints_neither_the_draft_nor_the_command_nor_its_place() {
    let mut typist = Typist::with(&["secret"]);
    typist.input_box.paste("covert");
    typist.up();
    let printed = format!("{:?}", typist.input_box);
    for unsaid in ["secret", "covert", "10000", "place"] {
        assert!(!printed.contains(unsaid), "{printed}");
    }
}

#[test]
fn a_command_walked_to_and_changed_by_a_replacement_is_the_persons_own() {
    let mut typist = Typist::with(&["one"]);
    typist.up();
    assert!(typist.input_box.replace(0..3, "two"));
    assert_eq!(typist.down(), BoxKey::Nothing, "no walk is under way");
    assert_eq!(typist.shown(), "two|");
}
