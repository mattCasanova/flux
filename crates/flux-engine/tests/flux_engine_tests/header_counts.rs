// What was changed in each command's header: as git said while its prompt
// waited, and no later.

use flux_engine::ChangesAsked;

use crate::branches::{Panes, in_folder, prompt, ran};
use crate::drive::{Drive as _, WINDOW, every_pane};
use crate::foot::changed;

// How tall the strip at the window's foot is.
const STRIP: f32 = 46.0;

// Each count said over the strip, top first, its runs as one.
fn counts(panes: &Panes) -> Vec<String> {
    let list = panes.router.drawn();
    let mut counts: Vec<String> = Vec::new();
    for text in list.texts() {
        let in_a_pane = text.origin.x >= panes.router.sidebar().room()
            && text.origin.y < WINDOW.size.height - STRIP;
        if !in_a_pane {
            continue;
        }
        if text.content.ends_with("\u{b7} ") {
            counts.push(text.content.clone());
        } else if text.content.starts_with(['+', '\u{2212}']) {
            let count = counts
                .last_mut()
                .expect("a count of files before the lines");
            count.push_str(&text.content);
        } else {
            // A folder, a branch, a time.
        }
    }
    counts
}

// git's answer, whatever it changes of what is drawn now.
fn says(panes: &mut Panes, asked: &ChangesAsked, files: usize, added: usize, removed: usize) {
    let _drawn = panes.counted(asked, Some(changed(files, added, removed)));
}

fn at_a_prompt(panes: &mut Panes) -> ChangesAsked {
    let pane = every_pane(&panes.router)[0];
    panes.writes(pane, &[in_folder("/repo"), prompt()].concat());
    panes.count_asked()
}

#[test]
fn a_header_says_what_was_changed_as_its_command_began_whatever_git_says_after() {
    for mut panes in [Panes::new(), Panes::with_the_strip()] {
        let first = at_a_prompt(&mut panes);
        says(&mut panes, &first, 3, 58, 9);
        assert_eq!(counts(&panes), [""; 0], "a prompt that waits has no header");
        panes.writes(first.pane, &ran("touch one-more"));
        assert_eq!(counts(&panes), ["3 \u{b7} +58 \u{2212}9"]);
        let second = panes.count_asked();
        // Of the first prompt still, and of what its command did.
        says(&mut panes, &first, 4, 58, 9);
        assert_eq!(counts(&panes), ["3 \u{b7} +58 \u{2212}9"]);
        assert!(panes.counted(&second, Some(changed(4, 60, 9))));
        // Asked again as the window comes back, while the prompt waits.
        says(&mut panes, &second, 5, 61, 9);
        panes.writes(first.pane, &ran("ls"));
        assert_eq!(
            counts(&panes),
            ["3 \u{b7} +58 \u{2212}9", "5 \u{b7} +61 \u{2212}9"]
        );
    }
}

#[test]
fn a_command_begun_before_git_said_has_no_count_and_nor_has_one_in_a_clean_repository() {
    let mut panes = Panes::new();
    let first = at_a_prompt(&mut panes);
    panes.writes(first.pane, &ran("make"));
    let second = panes.count_asked();
    says(&mut panes, &first, 3, 58, 9);
    says(&mut panes, &second, 0, 0, 0);
    panes.writes(first.pane, &ran("ls"));
    assert_eq!(counts(&panes), [""; 0]);
}
