use flux_marks::Nonce;
use flux_paneframe::{Facts, Latest};
use flux_terminal::Terminal;
use flux_testlog::{Line, logged_by};
use log::Level;

use crate::helpers::{SIZE, setup};

const FORGED: &str = "text in a pane makes itself out to be a shell's mark, and is not read as one: said once a pane";
// What no line of the log may hold.
const TYPED: &str = "mysql%20-psecret";
const FOLDER: &str = "/Users/someone";

pub(crate) fn nonce() -> Nonce {
    Nonce::new([0x5e; 16])
}

fn another() -> Nonce {
    Nonce::new([0x5f; 16])
}

pub(crate) fn marked() -> Terminal {
    Terminal::new(SIZE, setup().with_nonce(nonce()))
}

// A mark as a shell's script sends it: what is before the signature,
// what is after it, and the count of all of it.
fn mark(nonce: &Nonce, before: &str, after: &str) -> String {
    let so_far = format!("133;{before};flux={};{after}", nonce.as_text());
    format!("\x1b]{so_far}{}\x1b\\", so_far.len())
}

pub(crate) fn ours(before: &str, after: &str) -> String {
    mark(&nonce(), before, after)
}

// What Flux's own code logs. The terminal's library logs each OSC it
// has no use for, whole, and the app's log refuses its lines
// (`LOG_WARNINGS_ONLY`, in the engine).
fn of_fluxs(lines: Vec<Line>) -> Vec<Line> {
    lines
        .into_iter()
        .filter(|line| line.target.starts_with("flux"))
        .collect()
}

// What is said of marks as `chunks` are fed one after another, and
// what is answered.
fn fed<'a>(
    terminal: &mut Terminal,
    chunks: impl IntoIterator<Item = &'a [u8]>,
) -> (Vec<(Level, String)>, Vec<u8>) {
    let (answers, lines) = logged_by(|| {
        chunks
            .into_iter()
            .flat_map(|chunk| terminal.feed(chunk))
            .collect()
    });
    let said = of_fluxs(lines)
        .into_iter()
        .filter(|line| line.target.starts_with("flux_terminal::"))
        .map(|line| (line.level, line.text))
        .collect();
    (said, answers)
}

fn debug<const N: usize>(texts: [&str; N]) -> Vec<(Level, String)> {
    texts.map(|text| (Level::Debug, text.to_owned())).to_vec()
}

// A prompt, a command, what it prints, and the next prompt's start.
// A command's start and its end each take the rows before them off
// the screen, so what comes after is at its top.
fn session() -> String {
    [
        &ours("F", &format!("folder={FOLDER};")),
        &ours("A", ""),
        "> ",
        &ours("B", ""),
        "ls\r\n",
        &ours("C", &format!("line={TYPED};")),
        "out\r\n",
        &ours("D;1", "ms=12;"),
        &ours("A", ""),
    ]
    .concat()
}

fn of_the_session() -> Vec<(Level, String)> {
    debug([
        "a shell's mark at column 0, row 0: Folder(hidden, 14 bytes)",
        "a shell's mark at column 0, row 0: PromptStart",
        "a shell's mark at column 2, row 0: PromptEnd",
        "a shell's mark at column 0, row 1: CommandStart(Said(hidden, 14 bytes))",
        "a shell's mark at column 0, row 1: CommandEnd { exit_code: 1, ran_for: Some(12ms) }",
        "a shell's mark at column 0, row 0: PromptStart",
    ])
}

#[test]
fn a_signed_mark_is_read_with_the_screen_as_it_was_at_the_marks_own_byte() {
    let (said, answers) = fed(&mut marked(), [session().as_bytes()]);
    assert_eq!(said, of_the_session());
    assert_eq!(answers, b"", "a mark is answered nothing");
}

#[test]
fn marks_are_read_the_same_wherever_the_bytes_are_split() {
    let session = session();
    let bytes = session.as_bytes();
    let (one_at_a_time, _) = fed(&mut marked(), bytes.chunks(1));
    assert_eq!(one_at_a_time, of_the_session());
    for at in 1..bytes.len() {
        let (said, _) = fed(&mut marked(), [&bytes[..at], &bytes[at..]]);
        assert_eq!(said, of_the_session(), "split at {at}");
    }
}

#[test]
fn marks_change_nothing_a_pane_shows() {
    let mut with = marked();
    let mut without = marked();
    let _answers = with.feed(session().as_bytes());
    let _none = without.feed(b"> ls\r\nout\r\n");
    let shown = Latest {
        started: Vec::new(),
        facts: Facts::NONE,
        ..with.latest()
    };
    assert_eq!(shown, without.latest());
}

#[test]
fn a_mark_that_is_not_signed_is_not_read_and_nothing_is_said_of_it() {
    let others =
        b"\x1b]133;A\x07\x1b]133;C;cmdline_url=ls\x07\x1b]133;D;0\x1b\\\x1b]7;file:///\x07";
    assert_eq!(fed(&mut marked(), [&others[..]]).0, []);
}

// Two feeds of a file with a mark of every kind, and more of them.
#[test]
fn a_file_of_forged_marks_changes_nothing_and_is_said_once_a_pane() {
    let forged = [
        ("A", ""),
        ("B", ""),
        ("C", "line=rm;"),
        ("D;0", ""),
        ("F", "folder=/;"),
        ("R", "to=1;last=;line=rm;"),
        ("R", "to=1;last=1;taken;"),
        ("S", ""),
    ]
    .map(|(before, after)| mark(&another(), before, after))
    .join("x");
    let file = format!("{forged}x").repeat(500);
    let mut terminal = marked();
    let (said, answers) = fed(&mut terminal, [file.as_bytes(), file.as_bytes()]);
    assert_eq!(said, debug([FORGED]));
    assert_eq!(answers, b"");
    let mut plain = marked();
    let _none = plain.feed(&b"x".repeat(8000));
    assert_eq!(terminal.latest(), plain.latest());

    let (after, _) = fed(&mut terminal, [ours("A", "").as_bytes()]);
    assert_eq!(after.len(), 1, "the shell's own are still read: {after:?}");
    let (elsewhere, _) = fed(&mut marked(), [file.as_bytes()]);
    assert_eq!(elsewhere, debug([FORGED]), "another pane says its own");
}

#[test]
fn a_broken_mark_of_the_shells_own_is_a_warning_once_for_each_kind_and_fault() {
    let cut = ours("C", &format!("line={TYPED};")).replace("-p", "-");
    let broken = [
        cut.as_str(),
        &ours("D;x", ""),
        &ours("Z", ""),
        &ours("C;x", ""),
    ]
    .concat();
    let warnings = [
        "the shell's mark of a command's start cannot be read: it did not arrive as it was sent: its count does not match: said once a pane",
        "the shell's mark of a command's end cannot be read: its exit code is no number: said once a pane",
        "a mark of the shell's, of a kind not known, cannot be read: it is of no kind Flux has: said once a pane",
        "the shell's mark of a command's start cannot be read: its parts are not the ones its kind has, in their order: said once a pane",
    ];
    let mut terminal = marked();
    let (said, _) = fed(&mut terminal, [broken.as_bytes(), broken.as_bytes()]);
    assert_eq!(said, warnings.map(|text| (Level::Warn, text.to_owned())));
    let (after, _) = fed(&mut terminal, [ours("A", "").as_bytes()]);
    assert_eq!(after.len(), 1, "one that is whole is still read: {after:?}");
}

#[test]
fn a_shell_given_a_nonce_that_ends_with_no_mark_sent_is_said_at_debug() {
    const NEVER: &str = "a shell that was given a nonce ended and never sent a mark";
    let broken = ours("D;x", "");
    let forged = mark(&another(), "A", "");
    for (with_nonce, written, said) in [
        (true, "$ ", vec![NEVER]),
        (true, forged.as_str(), vec![NEVER]),
        (true, &ours("A", ""), vec![]),
        (true, &broken, vec![]),
        (false, "$ ", vec![]),
    ] {
        let mut terminal = if with_nonce {
            marked()
        } else {
            Terminal::new(SIZE, setup())
        };
        let _answers = terminal.feed(written.as_bytes());
        let ((), lines) = logged_by(|| terminal.end());
        let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(texts, said);
        assert!(lines.iter().all(|line| line.level == Level::Debug));
    }
}

#[test]
fn a_terminal_with_no_nonce_reads_no_mark() {
    let mut plain = Terminal::new(SIZE, setup());
    let (said, _) = fed(&mut plain, [session().as_bytes()]);
    assert_eq!(said, []);
}

#[test]
fn colors_and_marks_among_each_other_are_each_read_and_the_answers_keep_their_order() {
    let mixed = [
        &ours("A", ""),
        "\x1b[6n",
        &ours("B", ""),
        "\x1b]11;?\x07",
        &mark(&another(), "A", ""),
        "\x1b[5n",
        &ours("C", ""),
        "\x1b]4;232;?\x1b\\",
    ]
    .concat();
    let marks = debug([
        "a shell's mark at column 0, row 0: PromptStart",
        "a shell's mark at column 0, row 0: PromptEnd",
        FORGED,
        "a shell's mark at column 0, row 0: CommandStart(NotSaid)",
    ]);
    let answers =
        "\x1b[1;1R\x1b]11;rgb:abab/cdcd/efef\x07\x1b[0n\x1b]4;232;rgb:0808/0808/0808\x1b\\";
    let bytes = mixed.as_bytes();
    for size in [1, 7, bytes.len()] {
        let (said, answered) = fed(&mut marked(), bytes.chunks(size));
        assert_eq!(said, marks, "{size} bytes at a time");
        assert_eq!(String::from_utf8(answered).as_deref(), Ok(answers));
    }
}

#[test]
fn no_line_of_fluxs_and_no_terminal_printed_holds_a_nonce_a_line_or_a_folder() {
    let mut terminal = marked();
    let forged = mark(&another(), "C", &format!("line={TYPED};"));
    let broken = ours("F", "folder=someone;");
    let ((), lines) = logged_by(|| {
        for text in [&session(), &forged, &broken] {
            let _answers = terminal.feed(text.as_bytes());
        }
    });
    let lines = of_fluxs(lines);
    assert!(lines.len() >= 8, "{lines:?}");
    let printed = format!("{lines:?} {terminal:?} {:?}", setup().with_nonce(nonce()));
    for secret in [nonce().as_text(), another().as_text(), "secret", "someone"] {
        assert!(!printed.contains(secret), "{secret} is in {printed}");
    }
}

// A mark is no change of its own to what is shown, but it came in a
// feed, and the take after a feed is a frame.
#[test]
fn the_take_after_a_mark_is_a_frame_as_after_any_feed() {
    let mut terminal = marked();
    let _first = terminal.latest();
    let _said = fed(&mut terminal, [ours("A", "").as_bytes()]);
    let Latest { frame, ended, .. } = terminal.latest();
    assert!(frame.is_some());
    assert!(!ended);
}
