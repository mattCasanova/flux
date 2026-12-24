use flux_font::{Font, Measure, Weight};

use crate::constants::{COMMAND_SHARE, SECOND_LINE_BETWEEN, SECOND_TEXT_SIZE};
use crate::fit;
use crate::one_line::{as_a_line, first_line};
use crate::row_says::RowSays;

pub(super) const FONT: Font = Font::ui(SECOND_TEXT_SIZE, Weight::Regular);

// What a row says under its tab's name: the command that runs and the
// branch, or whichever there is. None where there is neither, or no room
// for a word of it.
pub(super) fn second_line(says: &RowSays, room: f32, measure: &dyn Measure) -> Option<String> {
    let line = Line { room, measure };
    let command = says.command.as_ref().and_then(first_line);
    let branch = says.branch.as_ref().map(as_a_line);
    match (command, branch) {
        (Some(command), Some(branch)) => line.both(&command, &branch),
        (Some(only), None) | (None, Some(only)) => line.cut(&only, ["", ""]),
        (None, None) => None,
    }
}

#[derive(Clone, Copy)]
struct Line<'a> {
    room: f32,
    measure: &'a dyn Measure,
}

impl Line<'_> {
    fn cut(self, text: &str, around: [&str; 2]) -> Option<String> {
        fit::cut_between(text, around, FONT, self.room, self.measure)
    }

    // The command is cut first, so the branch keeps its place, down to a
    // share of the line. Past that the branch is cut too, as a long one
    // would else leave nothing of what runs.
    fn both(self, command: &str, branch: &str) -> Option<String> {
        let least = self
            .measure
            .width(command, FONT)
            .min(self.room * COMMAND_SHARE);
        let to_the_branch = Self {
            room: self.room - least,
            ..self
        };
        let Some(after) = to_the_branch.cut(branch, [SECOND_LINE_BETWEEN, ""]) else {
            return self.cut(command, ["", ""]);
        };
        self.cut(command, ["", &after])
            .or_else(|| self.cut(branch, ["", ""]))
    }
}

#[cfg(test)]
mod tests {
    use flux_testscene::HalfItsSize;

    use super::second_line;
    use crate::row_says::RowSays;

    // The made-up measure has a character 5.75 points wide.
    fn said(command: &str, branch: &str, characters: u8) -> Option<String> {
        let hidden = |text: &str| (!text.is_empty()).then(|| text.as_bytes().to_vec().into());
        let says = RowSays {
            command: hidden(command),
            branch: hidden(branch),
            dot: None,
        };
        second_line(&says, f32::from(characters) * 5.75, &HalfItsSize)
    }

    #[test]
    fn the_command_is_cut_first_and_the_branch_only_once_a_third_is_left_it() {
        let (command, branch) = ("cargo build", "main");
        for (characters, line) in [
            (18, "cargo build \u{b7} main"),
            (17, "cargo bui\u{2026} \u{b7} main"),
            (11, "car\u{2026} \u{b7} main"),
            (10, "car\u{2026} \u{b7} ma\u{2026}"),
        ] {
            assert_eq!(said(command, branch, characters).as_deref(), Some(line));
        }
        assert_eq!(
            said("cargo run -- serve", "feature/orbits-that-cross", 30).as_deref(),
            Some("cargo run\u{2026} \u{b7} feature/orbits-t\u{2026}")
        );
        assert_eq!(
            said("vi", "feature/orbits-that-cross", 20).as_deref(),
            Some("vi \u{b7} feature/orbits\u{2026}"),
            "a short one gives the rest away"
        );
    }

    #[test]
    fn one_of_the_two_has_the_whole_line_and_neither_is_no_line() {
        assert_eq!(said("make", "", 9).as_deref(), Some("make"));
        assert_eq!(said("", "main", 9).as_deref(), Some("main"));
        assert_eq!(
            said("", "a-long-branch", 9).as_deref(),
            Some("a-long-b\u{2026}")
        );
        assert_eq!(said("", "", 9), None);
        assert_eq!(said("\n", "main", 9).as_deref(), Some("main"));
    }

    #[test]
    fn with_no_room_for_both_one_is_said_and_with_none_nothing() {
        assert_eq!(said("make", "main", 5).as_deref(), Some("make"));
        assert_eq!(said("make", "main", 2).as_deref(), Some("m\u{2026}"));
        assert_eq!(said("make", "main", 1), None);
        assert_eq!(said("make", "main", 0), None);
    }
}
