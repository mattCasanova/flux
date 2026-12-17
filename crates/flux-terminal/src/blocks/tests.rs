//! Tests of the side parser's capture: OSC 7, OSC 133 and the
//! controls it reads, on bytes fed by a stock parser.

use super::*;
use alacritty_terminal::vte::Parser;

fn parse_cwd(input: &[u8]) -> Option<PathBuf> {
    let mut capture = BlockCapture::new();
    let mut parser = Parser::new();
    parser.advance(&mut capture, input);
    capture.cwd().map(PathBuf::from)
}

#[test]
fn basic_osc_7() {
    let cwd = parse_cwd(b"\x1b]7;file://localhost/tmp\x07");
    assert_eq!(cwd.as_deref(), Some(Path::new("/tmp")));
}

#[test]
fn osc_7_with_spaces() {
    let cwd = parse_cwd(b"\x1b]7;file://localhost/home/user/my%20folder\x07");
    assert_eq!(cwd.as_deref(), Some(Path::new("/home/user/my folder")));
}

#[test]
fn osc_7_no_hostname() {
    let cwd = parse_cwd(b"\x1b]7;file:///Users/matt/src\x07");
    assert_eq!(cwd.as_deref(), Some(Path::new("/Users/matt/src")));
}

#[test]
fn osc_7_with_st_terminator() {
    let cwd = parse_cwd(b"\x1b]7;file://localhost/tmp\x1b\\");
    assert_eq!(cwd.as_deref(), Some(Path::new("/tmp")));
}

#[test]
fn osc_7_updates_on_cd() {
    let mut capture = BlockCapture::new();
    let mut parser = Parser::new();
    parser.advance(&mut capture, b"\x1b]7;file://localhost/home\x07");
    assert_eq!(capture.cwd(), Some(Path::new("/home")));
    parser.advance(&mut capture, b"\x1b]7;file://localhost/tmp\x07");
    assert_eq!(capture.cwd(), Some(Path::new("/tmp")));
}

#[test]
fn no_osc_7_means_none() {
    let cwd = parse_cwd(b"hello world\n");
    assert_eq!(cwd, None);
}

#[test]
fn osc_133_lifecycle() {
    let mut capture = BlockCapture::new();
    let mut parser = Parser::new();

    assert_eq!(capture.shell_phase(), ShellPhase::Idle);

    parser.advance(&mut capture, b"\x1b]133;A\x07");
    assert_eq!(capture.shell_phase(), ShellPhase::Prompt);

    parser.advance(&mut capture, b"\x1b]133;B\x07");
    assert_eq!(capture.shell_phase(), ShellPhase::Input);

    parser.advance(&mut capture, b"\x1b]133;C\x07");
    assert_eq!(capture.shell_phase(), ShellPhase::Executing);

    parser.advance(&mut capture, b"\x1b]133;D;0\x07");
    assert_eq!(capture.shell_phase(), ShellPhase::Idle);
    assert_eq!(capture.last_exit_code(), Some(0));
}

#[test]
fn osc_133_nonzero_exit() {
    let mut capture = BlockCapture::new();
    let mut parser = Parser::new();
    parser.advance(&mut capture, b"\x1b]133;D;127\x07");
    assert_eq!(capture.last_exit_code(), Some(127));
}

#[test]
fn osc_133_no_exit_code() {
    let mut capture = BlockCapture::new();
    let mut parser = Parser::new();
    parser.advance(&mut capture, b"\x1b]133;D\x07");
    assert_eq!(capture.shell_phase(), ShellPhase::Idle);
    assert_eq!(capture.last_exit_code(), None);
}

fn events(input: &[u8]) -> Vec<StreamEvent> {
    let mut capture = BlockCapture::new();
    Parser::new().advance(&mut capture, input);
    capture.take_events()
}

#[test]
fn events_wait_until_they_are_taken() {
    let mut capture = BlockCapture::new();
    let mut parser = Parser::new();
    assert!(!capture.has_events(), "none at the start");
    parser.advance(&mut capture, b"plain text\r\n");
    assert!(!capture.has_events(), "text is no event");
    parser.advance(&mut capture, b"\x1b]133;A\x07");
    assert!(capture.has_events());
    assert_eq!(capture.take_events(), [StreamEvent::PromptStart]);
    assert!(!capture.has_events(), "taken");
}

/// Each sequence the side parser knows, and the near misses it
/// must let pass.
#[test]
fn each_sequence_fires_its_own_event_and_no_other() {
    use StreamEvent as E;
    let cases: [(&[u8], &[E]); 12] = [
        (b"\x1b[>1u", &[E::KeyboardPushed]),
        (b"\x1b[<u", &[E::KeyboardPopped(1)]),
        (b"\x1b[<0u", &[E::KeyboardPopped(1)]),
        (b"\x1b[<3u", &[E::KeyboardPopped(3)]),
        (b"\x1b[?u", &[]),
        (b"\x1b[2J", &[E::ScreenCleared]),
        (b"\x1b[3J", &[E::HistoryCleared]),
        (b"\x1b[J", &[]),
        // Another action with the same number; the same action
        // with a private mark.
        (b"\x1b[2K", &[]),
        (b"\x1b[?2J", &[]),
        (b"\x1b]133;D;7\x07", &[E::CommandEnd(Some(7))]),
        // A mark Flux does not know is not the end of a command.
        (b"\x1b]133;Z\x07", &[]),
    ];
    for (input, expected) in cases {
        assert_eq!(
            events(input),
            expected,
            "{:?}",
            input.escape_ascii().to_string()
        );
    }
}

#[test]
fn an_unknown_mark_leaves_the_phase_alone() {
    let mut capture = BlockCapture::new();
    let mut parser = Parser::new();
    parser.advance(&mut capture, b"\x1b]133;Z;3\x07");
    assert!(!capture.integration_active());
    parser.advance(&mut capture, b"\x1b]133;C\x07\x1b]133;Z;3\x07");
    assert_eq!(capture.shell_phase(), ShellPhase::Executing);
    assert_eq!(capture.last_exit_code(), None);
}
