use std::fs;
use std::path::Path;

const THE_DOOR: &str = "switchboard/door.rs";
const THE_SWITCHBOARD: &str = "switchboard.rs";

fn sources_under(folder: &Path, src: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).expect("a folder of sources") {
        let path = entry.expect("a source file").path();
        if path.is_dir() {
            sources_under(&path, src, found);
        } else {
            let text = fs::read_to_string(&path).expect("a source file's text");
            let under = path.strip_prefix(src).expect("a path under src");
            found.push((under.to_string_lossy().replace('\\', "/"), text));
        }
    }
}

// Each source file by its path under `src`, with its text.
fn sources() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    sources_under(&src, &src, &mut found);
    found
}

fn source(name: &str) -> String {
    sources()
        .into_iter()
        .find_map(|(its_name, text)| (its_name == name).then_some(text))
        .unwrap_or_else(|| panic!("{name} has moved: this test must be told where"))
}

// The compiler holds the switchboard to the door for as long as the
// door's state is the only one. A `State` has no `Default` and no
// `Clone`, so short of writing out its every field one is made by
// `State::new` alone: the door's file is the one that names it.
#[test]
fn only_the_door_makes_a_state() {
    let makers: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| text.contains("State::new"))
        .map(|(name, _)| name)
        .collect();
    assert_eq!(makers, [THE_DOOR]);
}

#[test]
fn the_door_holds_the_state_in_a_field_no_other_file_can_reach() {
    let door = source(THE_DOOR);
    assert!(
        door.contains("pub(super) struct Door {\n    state: State,\n}\n"),
        "the door's one field is private to its file, with no `pub` of any reach"
    );
}

// A field with state of its own beside the door would change with no
// keep after it, and the compiler would say nothing.
#[test]
fn the_switchboard_holds_the_door_and_nothing_else() {
    let switchboard = source(THE_SWITCHBOARD);
    assert!(
        switchboard.contains("pub struct Switchboard {\n    door: Door,\n}\n"),
        "a new area's state is a field of `State`, behind the door"
    );
}
