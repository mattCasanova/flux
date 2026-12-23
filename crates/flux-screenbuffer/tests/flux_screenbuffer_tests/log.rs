use flux_testlog::{Line, logged_by};

use crate::helpers::screen;

const SAID: [&str; 6] = [
    "PRINTEDTEXT",
    "TYPEDCOMMAND",
    "ATITLE",
    "ALINK",
    "AFOLDER",
    "INADCS",
];

// Something of every kind a program can write that holds words: text
// on the screen, a mark with the command typed, a title, a link, a
// folder, a control string, a question about a color, one about the
// screen's pixels and one about the cursor, then a reset.
const WRITTEN: &[u8] = b"PRINTEDTEXT\r\n\x1b]133;C;TYPEDCOMMAND\x07\x1b]2;ATITLE\x07\
    \x1b]8;;http://ALINK\x07link\x1b]8;;\x07\x1b]7;file://host/AFOLDER\x1b\\\
    \x1bPINADCS\x1b\\\x1b]11;?\x07\x1b[14t\x1b[6n\x1b[?1049h\x1b[2J\x1bcPRINTEDTEXT";

// How the two lines Flux logs of all that begin: the question about
// the screen's pixels, which is not answered yet, and the feed let
// go.
const PIXELS_ASKED: &str = "a program asked the screen's size in pixels";
const FEED_LET_GO: &str = "a feed was let go";

// The library logs an OSC it does not know a character at a time,
// each in quotes.
fn holds_what_was_said(line: &Line) -> bool {
    let bare: String = line.text.chars().filter(|&quote| quote != '\'').collect();
    SAID.iter()
        .any(|said| line.text.contains(said) || bare.contains(said))
}

fn everything_logged() -> Vec<Line> {
    let mut screen = screen(40, 4);
    let ((), lines) = logged_by(|| {
        {
            let mut feed = screen.feed(WRITTEN);
            while feed.step().is_some() {}
        }
        // And a feed let go early, which is said in the log.
        drop(screen.feed(WRITTEN));
    });
    lines
}

#[test]
fn no_line_flux_logs_holds_a_byte_that_was_fed_at_any_level() {
    let lines = everything_logged();
    let flux: Vec<&Line> = lines
        .iter()
        .filter(|line| line.target.starts_with("flux_"))
        .collect();
    let starting = |start: &str| {
        flux.iter()
            .filter(|line| line.text.starts_with(start))
            .count()
    };
    assert_eq!(starting(PIXELS_ASKED), 2, "once in each feed: {flux:?}");
    assert_eq!(starting(FEED_LET_GO), 1, "{flux:?}");
    assert_eq!(flux.len(), 3, "and Flux says no more: {flux:?}");
    for line in flux {
        assert!(!holds_what_was_said(line), "{line:?}");
    }
}

// The library does log what it is fed, at debug and at trace: a
// title, a link, and every OSC it has no use for, a shell's marks
// among them. So whoever starts the log keeps the lines of these
// two crates out of it below a warning (`LOG_WARNINGS_ONLY`, the
// engine's). They are told by their target, which this holds the
// library to: a line that told from any other name fails here.
#[test]
fn the_library_logs_what_it_is_fed_and_only_under_its_own_names() {
    let lines = everything_logged();
    let telling: Vec<&Line> = lines
        .iter()
        .filter(|line| holds_what_was_said(line))
        .collect();
    assert!(
        telling.len() >= 4,
        "a mark, a title, a link and a folder at the least: {}",
        telling.len()
    );
    for line in telling {
        assert!(
            line.target.starts_with("alacritty_terminal") || line.target.starts_with("vte"),
            "{} logged what was fed",
            line.target
        );
        assert!(line.level >= log::Level::Debug, "{:?}", line.level);
    }
}
