use std::fs;
use std::path::Path;

const THE_DOOR: &str = "router/door.rs";
const THE_ROUTER: &str = "router.rs";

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

// The compiler holds the router to the door for as long as the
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
fn the_router_holds_the_door_and_nothing_else() {
    let router = source(THE_ROUTER);
    assert!(
        router.contains("pub struct Router {\n    door: Door,\n}\n"),
        "a new area's state is a field of `State`, behind the door"
    );
}

const THE_PANES: &str = "router/panes.rs";
const THE_HAND_ON: &str = "        pixels: handed.pixels,\n";

// The files that name `word`, in the order of their names.
fn naming(word: &str) -> Vec<String> {
    let mut names: Vec<String> = sources()
        .into_iter()
        .filter(|(_, text)| text.contains(word))
        .map(|(name, _)| name)
        .collect();
    names.sort();
    names
}

// One pixel value passes through the engine, the terminal's cell on
// its way from the renderer to a shell, and it is for the shell's
// PTY alone. Who says it is named by the three files that carry
// that: the renderer's trait, `Handed`, and where the panes are
// kept, which asks. Only that last file names the value itself, to
// ask for it and to put it in a shell's size.
#[test]
fn only_the_files_that_carry_the_cell_s_pixels_to_a_shell_name_them() {
    assert_eq!(
        naming("CellPixels"),
        ["contents.rs", "handed.rs", "parts.rs"]
    );
    assert_eq!(naming("cell_pixels"), ["contents.rs"]);
}

// Under the router lie the files that lay out, hit and draw, and
// each is handed a `Handed`. None of them reads pixels: the word is
// in one line there, the one that hands them on to where the panes
// are kept, as a field of what a keep is handed. A router file that
// came to read them would be a second.
#[test]
fn no_file_of_the_router_reads_pixels_but_to_hand_them_to_the_keep() {
    let of_the_router: Vec<(String, String)> = sources()
        .into_iter()
        .filter(|(name, _)| name == THE_ROUTER || name.starts_with("router/"))
        .collect();
    assert!(of_the_router.len() > 5, "the router's files have moved");
    for (name, text) in of_the_router {
        let lowered = text.to_lowercase();
        let named = lowered
            .lines()
            .filter(|line| line.contains("pixel"))
            .count();
        if name == THE_PANES {
            assert_eq!(named, 1, "{name}");
            assert!(text.contains(THE_HAND_ON), "{name}");
        } else {
            assert_eq!(named, 0, "{name} names pixels");
        }
    }
}
