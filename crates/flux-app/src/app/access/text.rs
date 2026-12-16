//! What the accessibility text area holds, and the tree that shows
//! it. No window and no app: the text is handed in.

use accesskit::{
    Node, NodeId, Rect, Role, TextDirection, TextPosition, TextSelection, TreeId, TreeInfo,
    TreeUpdate,
};
use flux_terminal::state::ScreenText;
use flux_types::num;

/// The window, the root of the tree.
const WINDOW: NodeId = NodeId(0);
/// The text area, the one child of the window, and the focus.
const TEXT: NodeId = NodeId(1);
/// The first line's text run; line `n` is `FIRST_RUN + n`.
const FIRST_RUN: u64 = 2;

/// What the text area holds: its lines, with no line breaks, at
/// least one; and the caret, as a line and the count of characters
/// before it on that line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Text {
    lines: Vec<String>,
    caret: (usize, usize),
}

impl Text {
    /// One empty line, the caret at its start.
    pub(super) fn empty() -> Self {
        Self {
            lines: vec![String::new()],
            caret: (0, 0),
        }
    }

    /// The input box's text, the caret at the editor's cursor: its
    /// line, and the characters before it on that line.
    pub(super) fn from_editor(buffer: &str, caret: (usize, usize)) -> Self {
        let lines = buffer.split('\n').map(str::to_string).collect();
        Self::with_caret(lines, caret)
    }

    /// The text on the live screen, the caret where the next
    /// character typed goes.
    pub(super) fn from_screen(screen: ScreenText) -> Self {
        let ScreenText { mut lines, cursor } = screen;
        if lines.is_empty() {
            log::error!(
                "accessibility: the screen was read as no lines at all; it is taken as one empty line"
            );
            lines.push(String::new());
        }
        Self::with_caret(lines, cursor)
    }

    /// `lines` with the caret at `caret`. A caret outside the text is
    /// a bug in the caller: it is logged, and the caret put at the end.
    fn with_caret(lines: Vec<String>, caret: (usize, usize)) -> Self {
        let fits = lines
            .get(caret.0)
            .is_some_and(|line| caret.1 <= line.chars().count());
        let caret = if fits {
            caret
        } else {
            log::error!(
                "accessibility: a caret at line {} character {} is outside a text of {} lines; it is put at the end",
                caret.0,
                caret.1,
                lines.len()
            );
            end_of(&lines)
        };
        Self { lines, caret }
    }

    /// How many lines the text holds.
    pub(super) const fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// The caret: its line, and the characters before it there.
    pub(super) const fn caret(&self) -> (usize, usize) {
        self.caret
    }

    /// The whole text, its lines joined by line breaks: what a client
    /// reads as the text area's value.
    pub(super) fn value(&self) -> String {
        self.lines.join("\n")
    }

    /// How many characters the text holds, its line breaks counted.
    pub(super) fn characters(&self) -> usize {
        let breaks = self.lines.len().saturating_sub(1);
        self.lines
            .iter()
            .map(|line| line.chars().count())
            .sum::<usize>()
            + breaks
    }
}

/// The place after the last character of `lines`.
fn end_of(lines: &[String]) -> (usize, usize) {
    match lines.last() {
        Some(last) => (lines.len() - 1, last.chars().count()),
        None => (0, 0),
    }
}

/// The text run of line `index`.
fn run_id(index: usize) -> NodeId {
    NodeId(FIRST_RUN + num::u64_from_usize(index))
}

/// The tree for `text`: the window; in it the text area, which has
/// the focus, the whole text as its value and the caret as its
/// selection; and in that one text run for each line. `bounds` is
/// the window's size in pixels, when it is known.
pub(super) fn tree(text: &Text, bounds: Option<Rect>) -> TreeUpdate {
    let runs: Vec<NodeId> = (0..text.lines.len()).map(run_id).collect();
    let mut window = Node::new(Role::Window);
    window.set_children(vec![TEXT]);
    let mut area = Node::new(Role::MultilineTextInput);
    area.set_children(runs);
    area.set_value(text.value());
    area.set_text_direction(TextDirection::LeftToRight);
    if let Some(bounds) = bounds {
        area.set_bounds(bounds);
    }
    let caret = TextPosition {
        node: run_id(text.caret.0),
        character_index: text.caret.1,
    };
    area.set_text_selection(TextSelection {
        anchor: caret,
        focus: caret,
    });
    let mut nodes = vec![(WINDOW, window), (TEXT, area)];
    let last = text.lines.len().saturating_sub(1);
    for (index, line) in text.lines.iter().enumerate() {
        nodes.push((run_id(index), run(line, index < last)));
    }
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(WINDOW)),
        tree_id: TreeId::ROOT,
        focus: TEXT,
    }
}

/// The text run of one line, with its line break when another line
/// follows. A character is a `char`.
fn run(line: &str, breaks: bool) -> Node {
    let mut value = line.to_string();
    if breaks {
        value.push('\n');
    }
    let lengths: Vec<u8> = value
        .chars()
        .map(|c| num::u8_from_usize(c.len_utf8()))
        .collect();
    let mut node = Node::new(Role::TextRun);
    node.set_character_lengths(lengths);
    node.set_value(value);
    node
}

#[cfg(test)]
mod tests {
    use accesskit::{Node, NodeId, Rect, Role, TextPosition, TextSelection, TreeUpdate};
    use flux_terminal::state::ScreenText;

    use super::{TEXT, Text, WINDOW, run_id, tree};

    fn node(update: &TreeUpdate, id: NodeId) -> &Node {
        &update.nodes.iter().find(|(at, _)| *at == id).unwrap().1
    }

    fn caret(line: usize, character_index: usize) -> TextSelection {
        let at = TextPosition {
            node: run_id(line),
            character_index,
        };
        TextSelection {
            anchor: at,
            focus: at,
        }
    }

    /// Each run's value and the length in bytes of each of its
    /// characters.
    fn runs(update: &TreeUpdate, lines: usize) -> Vec<(String, Vec<u8>)> {
        (0..lines)
            .map(|line| {
                let run = node(update, run_id(line));
                assert_eq!(run.role(), Role::TextRun);
                (
                    run.value().unwrap().to_string(),
                    run.character_lengths().to_vec(),
                )
            })
            .collect()
    }

    fn screen(lines: &[&str], cursor: (usize, usize)) -> Text {
        Text::from_screen(ScreenText {
            lines: lines.iter().map(ToString::to_string).collect(),
            cursor,
        })
    }

    /// At a prompt the text area is the input box: its whole text as
    /// the value, a run for each line, the caret at the cursor.
    #[test]
    fn the_input_box_is_the_text_area() {
        let text = Text::from_editor("echo héllo\nwörld", (1, 3));
        let bounds = Rect::new(0.0, 0.0, 800.0, 600.0);
        let update = tree(&text, Some(bounds));
        assert_eq!(update.focus, TEXT);
        assert_eq!(update.tree.as_ref().unwrap().root, WINDOW);
        assert_eq!(node(&update, WINDOW).role(), Role::Window);
        assert_eq!(node(&update, WINDOW).children(), [TEXT]);
        let area = node(&update, TEXT);
        assert_eq!(area.role(), Role::MultilineTextInput);
        assert_eq!(area.value(), Some("echo héllo\nwörld"));
        assert_eq!(area.bounds(), Some(bounds));
        assert_eq!(area.children(), [run_id(0), run_id(1)]);
        assert_eq!(area.text_selection(), Some(&caret(1, 3)));
        assert_eq!(
            runs(&update, 2),
            [
                (
                    "echo héllo\n".to_string(),
                    vec![1, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1]
                ),
                ("wörld".to_string(), vec![1, 2, 1, 1, 1]),
            ]
        );
        assert_eq!(text.characters(), 16);
        assert_eq!((text.line_count(), text.caret()), (2, (1, 3)));
    }

    /// An empty input box is one empty run, the caret at its start.
    #[test]
    fn an_empty_input_box_is_one_empty_line() {
        let text = Text::from_editor("", (0, 0));
        assert_eq!(text, Text::empty());
        let update = tree(&text, None);
        let area = node(&update, TEXT);
        assert_eq!(area.value(), Some(""));
        assert_eq!(area.bounds(), None);
        assert_eq!(area.text_selection(), Some(&caret(0, 0)));
        assert_eq!(runs(&update, 1), [(String::new(), vec![])]);
        assert_eq!(text.characters(), 0);
    }

    /// A caret past the end of its line, or on a line that is not
    /// there, is a bug: it goes to the end of the text, and the log
    /// says so.
    #[test]
    fn a_caret_outside_the_text_goes_to_its_end() {
        for caret in [(0, 3), (2, 0)] {
            let (text, log) = flux_testlog::logged(|| Text::from_editor("ab\ncd", caret));
            assert_eq!(text.caret(), (1, 2), "{caret:?}");
            assert_eq!(flux_testlog::at(&log, log::Level::Error).len(), 1);
        }
        let (text, log) = flux_testlog::logged(|| Text::from_editor("ab\ncd", (0, 2)));
        assert_eq!(text.caret(), (0, 2), "the end of a line is in it");
        assert!(log.is_empty(), "{log:?}");
    }

    /// When a program has the keys the text area is the screen: a
    /// long line the terminal wrapped is one run, and a row of only
    /// blanks is a run of its line break alone.
    #[test]
    fn the_screen_is_the_text_area_when_a_program_has_the_keys() {
        let long = "a dictated line far longer than the terminal is wide";
        let text = screen(&["$ claude", "", long, "> "], (3, 2));
        let update = tree(&text, None);
        let area = node(&update, TEXT);
        assert_eq!(
            area.value(),
            Some(format!("$ claude\n\n{long}\n> ").as_str())
        );
        assert_eq!(area.text_selection(), Some(&caret(3, 2)));
        let runs = runs(&update, 4);
        assert_eq!(runs[1], ("\n".to_string(), vec![1]));
        assert_eq!(runs[2].0, format!("{long}\n"));
        assert_eq!(runs[2].1.len(), long.len() + 1);
    }

    /// A screen read as no lines is one empty line, and the log says
    /// that should not be.
    #[test]
    fn a_screen_read_as_no_lines_is_one_empty_line() {
        let (text, log) = flux_testlog::logged(|| screen(&[], (0, 0)));
        assert_eq!(text, Text::empty());
        assert_eq!(flux_testlog::at(&log, log::Level::Error).len(), 1);
    }

    /// The caret counts characters (Unicode scalars), as the text
    /// runs do: an emoji, two UTF-16 units and four bytes, is one.
    #[test]
    fn an_emoji_before_the_caret_is_one_character() {
        let text = Text::from_editor("😀ab", (0, 2));
        let update = tree(&text, None);
        let area = node(&update, TEXT);
        assert_eq!(area.text_selection(), Some(&caret(0, 2)));
        assert_eq!(runs(&update, 1), [("😀ab".to_string(), vec![4, 1, 1])]);
        assert_eq!(text.characters(), 3);
    }
}
