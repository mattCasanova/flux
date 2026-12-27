use flux_color::Color;
use flux_drawlist::Item;
use flux_keys::Action;
use flux_testscene::default_theme;
use flux_theme::Theme;

use crate::drive::{Drive as _, every_pane, on_a_desk_themed, told};

const FOREGROUND: Color = Color::from_rgb(0x12, 0x34, 0x56);
const BACKGROUND: Color = Color::from_rgb(0xab, 0xcd, 0xef);
const CURSOR: Color = Color::from_rgb(0xfe, 0xdc, 0xba);
const RED: Color = Color::from_rgb(0x21, 0x43, 0x65);

const ASKS_EACH: &[u8] = b"\x1b]10;?\x07\x1b]11;?\x07\x1b]12;?\x07\x1b]4;1;?\x07";
const EACH_ANSWERED: &str = "\x1b]10;rgb:1212/3434/5656\x07\x1b]11;rgb:abab/cdcd/efef\x07\x1b]12;rgb:fefe/dcdc/baba\x07\x1b]4;1;rgb:2121/4343/6565\x07";

// The default theme with four colors no theme has, so an answer of
// these can only be of the theme the state was handed.
fn theme() -> Theme {
    let mut theme = default_theme();
    theme.foreground = FOREGROUND;
    theme.background = BACKGROUND;
    theme.cursor = CURSOR;
    theme.ansi[1] = RED;
    theme
}

fn as_text(answers: Vec<u8>) -> String {
    String::from_utf8(answers).expect("an answer is text")
}

// Each channel of an answer's color: four hex digits, a byte said
// twice.
fn color_of(answer: &str) -> Color {
    let (_, channels) = answer.split_once("rgb:").expect("a color");
    let bytes: Vec<u8> = channels
        .trim_end_matches(['\x07', '\\', '\x1b'])
        .split('/')
        .map(|channel| {
            assert_eq!(channel.len(), 4, "{answer:?}");
            let [high, low] = u16::from_str_radix(channel, 16)
                .expect("hex digits")
                .to_be_bytes();
            assert_eq!(high, low, "{answer:?}");
            high
        })
        .collect();
    assert_eq!(bytes.len(), 3, "{answer:?}");
    Color::from_rgb(bytes[0], bytes[1], bytes[2])
}

// The colors reach a shell with its start: the state's theme, the
// pane's start, the maker, the terminal.
#[test]
fn a_panes_shell_answers_its_program_with_the_colors_of_the_theme_the_state_was_handed() {
    let (router, desk) = on_a_desk_themed(theme());
    let pane = every_pane(&router)[0];
    desk.feed(pane, ASKS_EACH);
    let answered = desk.answered();
    assert_eq!(answered.len(), 1);
    assert_eq!(answered[0].0, pane);
    assert_eq!(as_text(answered[0].1.clone()), EACH_ANSWERED);
}

#[test]
fn a_pane_opened_later_is_started_with_the_same_colors() {
    let (mut router, desk) = on_a_desk_themed(theme());
    router.act(Action::SplitRight);
    router.act(Action::NewTab);
    router.act(Action::SplitDown);
    let panes = every_pane(&router);
    assert_eq!(panes.len(), 4);
    for pane in panes {
        desk.feed(pane, ASKS_EACH);
        let answered = desk.answered();
        assert_eq!(answered.len(), 1, "{pane:?}");
        assert_eq!(answered[0].0, pane);
        assert_eq!(as_text(answered[0].1.clone()), EACH_ANSWERED, "{pane:?}");
    }
}

// An answer goes from a shell to its own program. The engine hands
// it nowhere: no other pane's program is sent it, and nothing is
// typed to any shell for it.
#[test]
fn a_question_is_answered_to_the_program_that_asked_and_to_no_other() {
    let (mut router, desk) = on_a_desk_themed(theme());
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    let (first, second) = (panes[0], panes[1]);
    let _the_first_frames = desk.takes();

    desk.feed(second, b"\x1b]11;?\x1b\\");
    assert_eq!(
        desk.answered(),
        [(second, b"\x1b]11;rgb:abab/cdcd/efef\x1b\\".to_vec())]
    );
    let _a_frame_with_the_same_rows = told(&mut router, second);
    assert!(!told(&mut router, first), "the other pane has nothing new");
    assert_eq!(desk.sent(), [], "nothing is typed to any shell");
    assert_eq!(desk.answered(), [], "and nothing more is answered");
}

// The one table: a program that writes in a color and asks what
// that color is reads the color its cell is drawn in. The default
// foreground, one of the theme's sixteen, one of the cube and a
// gray.
#[test]
fn a_program_is_told_the_color_its_cell_is_drawn_in() {
    let (mut router, desk) = on_a_desk_themed(theme());
    let pane = every_pane(&router)[0];
    desk.feed(pane, b"a\x1b[31mb\x1b[38;5;110mc\x1b[38;5;240md");
    desk.feed(
        pane,
        b"\x1b]10;?\x07\x1b]4;1;?\x07\x1b]4;110;?\x07\x1b]4;240;?\x07",
    );
    let answers = desk.answered();
    assert_eq!(answers.len(), 1);
    let answers = as_text(answers[0].1.clone());
    let told_colors: Vec<Color> = answers.split_inclusive('\x07').map(color_of).collect();

    assert!(told(&mut router, pane));
    let list = router.drawn();
    let drawn: Vec<Color> = list
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::CellGrid(grid) => Some(grid),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .flat_map(|grid| &grid.rows)
        .flat_map(|row| &row.cells)
        .map(|cell| cell.color)
        .collect();
    assert_eq!(drawn.len(), 4, "a, b, c and d");
    assert_eq!(told_colors, drawn);
    assert_eq!(drawn[0], FOREGROUND);
    assert_eq!(drawn[1], RED);
}
