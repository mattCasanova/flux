// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

// Every test here starts a real program on a real PTY: `/bin/sh`,
// with a made-up home and prompt and none of the person's own
// files. Where no PTY opens they are skipped (`flux-testpty`).

use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use flux_pty::{Pty, PtyReader, PtySize, PtyWriter, Start, StartError, Started, start};
use flux_testdir::Scratch;
use flux_testlog::logged;
use flux_testpty::or_skip;
use rustix::process::{Pid, test_kill_process};

const SH: &str = "/bin/sh";
const PROMPT: &str = "flux-pty-test> ";
// Far longer than anything here takes: a test waits for the state
// it names and no longer, and only a state that never comes waits
// this long.
const DEADLINE: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(10);
// Long enough that a shell with something to write would have
// written it, and no time to wait in a test.
const SHORT_WAIT: Duration = Duration::from_millis(50);
const SIZE: PtySize = PtySize {
    columns: 71,
    rows: 23,
    cell_width: 0,
    cell_height: 0,
};

enum Chunk {
    Bytes(Vec<u8>),
    Ended,
    Failed(String),
}

// What the program wrote, read on a thread of its own so that a
// state that never comes fails the test at its deadline and does
// not hang it in a read.
struct Output {
    chunks: Receiver<Chunk>,
    seen: String,
    ended: bool,
}

impl Output {
    fn of(mut reader: PtyReader) -> Self {
        let (sender, chunks) = channel();
        thread::spawn(move || {
            let mut buffer = [0; 4096];
            loop {
                let chunk = match reader.read(&mut buffer) {
                    Ok(0) => Chunk::Ended,
                    Ok(count) => Chunk::Bytes(buffer[..count].to_vec()),
                    Err(error) => Chunk::Failed(error.to_string()),
                };
                let last = !matches!(chunk, Chunk::Bytes(_));
                if sender.send(chunk).is_err() || last {
                    return;
                }
            }
        });
        Self {
            chunks,
            seen: String::new(),
            ended: false,
        }
    }

    fn until<S: Fn(&Self) -> bool>(&mut self, named: &str, state: S) {
        let start = Instant::now();
        while !state(self) {
            let left = DEADLINE.saturating_sub(start.elapsed());
            match self.chunks.recv_timeout(left) {
                Ok(Chunk::Bytes(bytes)) => self.seen.push_str(&String::from_utf8_lossy(&bytes)),
                Ok(Chunk::Ended) => self.ended = true,
                Ok(Chunk::Failed(error)) => panic!("the read failed: {error}"),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => panic!(
                    "never came: {named}; ended: {}; seen: {:?}",
                    self.ended, self.seen
                ),
            }
        }
    }

    fn until_printed(&mut self, text: &str) {
        self.until(text, |output| output.seen.contains(text));
    }

    fn until_ended(&mut self) {
        self.until("the end of what the program writes", |output| output.ended);
    }

    // The digits between `before` and `after`, where both are there.
    fn number(&self, before: &str, after: &str) -> Option<i32> {
        self.seen
            .split(before)
            .skip(1)
            .find_map(|rest| rest.split(after).next()?.parse().ok())
    }
}

struct Shell {
    pty: Pty,
    writer: PtyWriter,
    output: Output,
    // Held for its drop, which removes the made-up home.
    home: Scratch,
}

impl Shell {
    fn typed(&mut self, line: &str) {
        self.writer
            .write_all(format!("{line}\n").as_bytes())
            .expect("the shell takes what is typed");
    }

    // Its process id, which it is asked for: the PTY gives none.
    fn pid(&mut self) -> Pid {
        self.typed("echo pid=$$=");
        self.output.until("the shell's process id", |output| {
            output.number("pid=", "=").is_some()
        });
        let pid = self.output.number("pid=", "=").expect("a process id");
        Pid::from_raw(pid).expect("a process id is not 0")
    }
}

fn strings(names: &[&str]) -> Vec<OsString> {
    names.iter().map(OsString::from).collect()
}

fn is_no_pty(error: &StartError) -> bool {
    matches!(error, StartError::NoPty(_))
}

// What every test's shell is started with, the person's own taken
// out: a home with nothing in it, a fixed prompt, and no file named
// to read at the start.
struct Made {
    home: Scratch,
    set: Vec<(OsString, OsString)>,
    unset: Vec<OsString>,
}

fn made(extra: &[(&str, &str)]) -> Made {
    let home = Scratch::for_this_test(&[]);
    let mut set = vec![
        (OsString::from("HOME"), home.path().into()),
        (OsString::from("PS1"), OsString::from(PROMPT)),
        (OsString::from("TERM"), OsString::from("dumb")),
        // Else the shell writes what was typed to a file in its
        // home as it ends, while the test removes that home.
        (OsString::from("HISTFILE"), OsString::from("/dev/null")),
    ];
    set.extend(
        extra
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value))),
    );
    Made {
        home,
        set,
        unset: strings(&["ENV", "BASH_ENV", "PROMPT_COMMAND"]),
    }
}

// The shell started, and its made-up home, held for its drop. None
// where no PTY opens here: the test has said SKIPPED.
fn started_as(
    arg0: Option<&str>,
    extra: &[(&str, &str)],
    unset: &[&str],
) -> Option<(Started, Scratch)> {
    let mut made = made(extra);
    made.unset.extend(strings(unset));
    let arg0 = arg0.map(OsString::from);
    let started = or_skip(
        start(&Start {
            program: Path::new(SH),
            arg0: arg0.as_deref(),
            arguments: &[],
            unset: &made.unset,
            set: &made.set,
            folder: Some(made.home.path()),
            size: SIZE,
        }),
        is_no_pty,
    )?;
    let started =
        started.unwrap_or_else(|error| panic!("a PTY opens here, so {SH} must start: {error}"));
    Some((started, made.home))
}

fn shell_as(arg0: Option<&str>, extra: &[(&str, &str)], unset: &[&str]) -> Option<Shell> {
    let (started, home) = started_as(arg0, extra, unset)?;
    let Started {
        pty,
        reader,
        writer,
    } = started;
    let mut shell = Shell {
        pty,
        writer,
        output: Output::of(reader),
        home,
    };
    shell.output.until_printed(PROMPT);
    Some(shell)
}

fn shell() -> Option<Shell> {
    shell_as(None, &[], &[])
}

fn alive(pid: Pid) -> bool {
    test_kill_process(pid).is_ok()
}

// A program that has ended still has its process id until it is
// waited for: gone is ended and reaped both.
fn until_gone(pid: Pid) {
    let start = Instant::now();
    while alive(pid) {
        assert!(
            start.elapsed() < DEADLINE,
            "the program {pid:?} is still there"
        );
        thread::sleep(POLL);
    }
}

// The quotes keep what is typed, which the terminal echoes, from
// being taken for what is printed.
#[test]
fn what_is_written_reaches_the_program_and_what_it_prints_is_read_back() {
    let Some(mut shell) = shell() else { return };
    shell.typed("echo wri''tten");
    shell.output.until_printed("written");
}

// What the program writes, read with a limit to each wait, until
// `text` is among it.
fn read_until(reader: &mut PtyReader, text: &str) {
    let mut buffer = [0; 4096];
    let mut seen = String::new();
    while !seen.contains(text) {
        let count = reader
            .read_within(&mut buffer, DEADLINE)
            .expect("the PTY is read")
            .unwrap_or_else(|| panic!("never came: {text}; seen: {seen:?}"));
        assert_ne!(count, 0, "the program ended; seen: {seen:?}");
        seen.push_str(&String::from_utf8_lossy(&buffer[..count]));
    }
}

// A shell at its prompt writes nothing until a line is typed.
#[test]
fn a_read_with_a_limit_waits_that_long_for_a_program_that_writes_nothing() {
    let Some((started, _home)) = started_as(None, &[], &[]) else {
        return;
    };
    let Started {
        pty: _pty,
        mut reader,
        mut writer,
    } = started;
    read_until(&mut reader, PROMPT);

    let began = Instant::now();
    let mut buffer = [0; 4096];
    let read = reader.read_within(&mut buffer, SHORT_WAIT);
    assert_eq!(read.expect("the PTY is read"), None);
    assert!(began.elapsed() >= SHORT_WAIT);

    writer
        .write_all(b"echo wri''tten\n")
        .expect("the shell takes what is typed");
    read_until(&mut reader, "written");
}

#[test]
fn the_program_is_told_the_size_at_its_start_and_each_new_size() {
    let Some(mut shell) = shell() else { return };
    shell.typed("stty size");
    shell.output.until_printed("23 71");
    shell
        .pty
        .resize(PtySize {
            columns: 97,
            rows: 31,
            ..SIZE
        })
        .expect("the PTY takes a size");
    shell.typed("stty size");
    shell.output.until_printed("31 97");
}

// A program that takes whole lines, echoed, is one that only runs. One
// that turns either off reads each key itself, as an editor or an agent
// does. The file is written after `stty` is done.
#[test]
fn the_pty_says_whether_its_program_reads_keys_as_they_are_pressed() {
    for (modes, reads_keys, asks_for_a_line) in [
        ("sane", false, false),
        ("-icanon", true, false),
        ("-echo", true, true),
        ("raw -echo", true, false),
    ] {
        let Some(mut shell) = shell() else { return };
        shell.typed(&format!("stty sane; stty {modes}; echo s''et; sleep 30"));
        shell.output.until_printed("set");
        let said = shell.pty.reads_keys().expect("the PTY says its modes");
        assert_eq!(said, reads_keys, "{modes}");
        let asked = shell.pty.asks_for_a_line().expect("the PTY says its modes");
        assert_eq!(asked, asks_for_a_line, "{modes}");
    }
}

// `/dev/tty` is a program's controlling terminal, and opens for no
// program that has none.
#[test]
fn the_pty_is_the_programs_controlling_terminal() {
    let Some(mut shell) = shell() else { return };
    shell.typed("echo contr''olling > /dev/tty");
    shell.output.until_printed("controlling");
}

// The terminal turns the byte into the signal, for the programs in
// front, only when it is their controlling terminal and they are a
// session of their own.
#[test]
fn an_interrupt_typed_ends_the_program_in_front_and_not_the_shell() {
    let Some(mut shell) = shell() else { return };
    // The program says it has started: only then is it the one in
    // front, which the interrupt goes to.
    shell.typed("/bin/sh -c 'echo star''ted; exec sleep 300'");
    shell.output.until_printed("started");
    shell
        .writer
        .write_all(b"\x03")
        .expect("the PTY takes a byte");
    // The shell runs this once the program in front has ended: by
    // the interrupt, as its 300 seconds are far past the deadline.
    shell.typed("echo still''here");
    shell.output.until_printed("stillhere");
}

#[test]
fn the_program_starts_in_the_folder_it_was_given() {
    let Some(mut shell) = shell() else { return };
    // The temporary folder is a link on a Mac; `pwd -P` and
    // `canonicalize` both follow it.
    let folder = shell.home.path().canonicalize().expect("a real folder");
    shell.typed("echo in=$(pwd -P)=");
    shell
        .output
        .until_printed(&format!("in={}=", folder.display()));
}

#[test]
fn the_program_is_started_under_the_name_given_and_is_passed_its_arguments() {
    let made = made(&[]);
    let arguments = strings(&[
        "-c",
        "echo \"name=$0= args=$#:$1:$2=\"",
        "renamed",
        "two words",
    ]);
    let Some(started) = or_skip(
        start(&Start {
            program: Path::new(SH),
            arg0: None,
            arguments: &arguments,
            unset: &made.unset,
            set: &made.set,
            folder: None,
            size: SIZE,
        }),
        is_no_pty,
    ) else {
        return;
    };
    // Held to the end: a PTY dropped hangs its program up.
    let Started { pty, reader, .. } = started.expect("sh starts");
    let mut output = Output::of(reader);
    output.until_printed("name=renamed= args=1:two words:=");
    drop(pty);

    let Some(mut shell) = shell_as(Some("another-name"), &[], &[]) else {
        return;
    };
    shell.typed("echo \"name=$0=\"");
    shell.output.until_printed("name=another-name=");
}

// The files are the made-up home's: the person's own are not read.
#[test]
fn a_shell_started_under_its_name_with_a_dash_before_it_is_a_login_shell() {
    let made = made(&[]);
    fs::write(made.home.path().join(".profile"), "echo pro''file-read\n").expect("a file to write");
    let Some(started) = or_skip(
        start(&Start {
            program: Path::new(SH),
            arg0: Some("-sh".as_ref()),
            arguments: &[],
            unset: &made.unset,
            set: &made.set,
            folder: Some(made.home.path()),
            size: SIZE,
        }),
        is_no_pty,
    ) else {
        return;
    };
    let Started { pty, reader, .. } = started.expect("sh starts");
    let mut output = Output::of(reader);
    output.until_printed("profile-read");
    drop(pty);
}

// `cargo test` hands every test its package's name and version.
#[test]
fn the_environment_is_fluxs_own_less_what_is_taken_out_and_with_what_is_set() {
    let Some(mut shell) = shell_as(
        None,
        &[("FLUX_SET", "was set"), ("CARGO_PKG_VERSION", "set over")],
        &["CARGO_PKG_NAME", "CARGO_PKG_VERSION"],
    ) else {
        return;
    };
    shell.typed(
        "echo \"set=$FLUX_SET= out=$CARGO_PKG_NAME= both=$CARGO_PKG_VERSION= kept=$CARGO_PKG_DESCRIPTION=\"",
    );
    shell.output.until_printed(&format!(
        "set=was set= out== both=set over= kept={}=",
        env!("CARGO_PKG_DESCRIPTION")
    ));
}

#[test]
fn a_program_that_is_not_there_is_an_error_naming_it() {
    let missing = Path::new("/no/such/flux/program");
    let Some(refused) = or_skip(
        start(&Start {
            program: missing,
            arg0: None,
            arguments: &[],
            unset: &[],
            set: &[],
            folder: None,
            size: SIZE,
        }),
        is_no_pty,
    ) else {
        return;
    };
    let Err(StartError::NoProgram(named)) = refused else {
        panic!("started, or refused for another reason: {refused:?}");
    };
    assert_eq!(named, missing);
}

#[test]
fn a_file_that_is_no_program_is_an_error_naming_it_with_its_cause() {
    let scratch = Scratch::for_this_test(&[("not-a-program", "just text\n")]);
    let file: PathBuf = scratch.path().join("not-a-program");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).expect("a mode to set");
    let Some(refused) = or_skip(
        start(&Start {
            program: &file,
            arg0: None,
            arguments: &[],
            unset: &[],
            set: &[],
            folder: None,
            size: SIZE,
        }),
        is_no_pty,
    ) else {
        return;
    };
    let Err(StartError::NotStarted { program, cause }) = refused else {
        panic!("started, or refused for another reason: {refused:?}");
    };
    assert_eq!(program, file);
    assert_eq!(cause.kind(), std::io::ErrorKind::PermissionDenied);
}

#[test]
fn the_read_side_says_the_end_once_the_program_has_exited() {
    let Some(mut shell) = shell() else { return };
    shell.typed("exit");
    shell.output.until_ended();
}

// It used to live on until Flux quit: whoever reads the PTY holds
// it open, so closing Flux's end alone hangs nothing up.
#[test]
fn dropping_the_pty_ends_the_program_and_it_is_waited_for() {
    let Some(mut shell) = shell() else { return };
    let pid = shell.pid();
    assert!(alive(pid));
    drop(shell.pty);
    until_gone(pid);
    shell.output.until_ended();
}

// A shell that ignores the hang-up is there for as long as it is
// given to leave, and the drop does not wait that out: on a build
// whose drop waited, the shell would be gone when the drop returned.
#[test]
fn the_drop_does_not_wait_for_a_program_that_ignores_the_hang_up_which_is_then_killed() {
    let Some(mut shell) = shell() else { return };
    let pid = shell.pid();
    shell.typed("trap '' HUP; echo trap''set");
    shell.output.until_printed("trapset");
    drop(shell.pty);
    assert!(
        alive(pid),
        "the drop returned only once the program was gone"
    );
    until_gone(pid);
    shell.output.until_ended();
}

#[test]
fn dropping_the_pty_of_a_program_that_has_exited_waits_for_it_too() {
    let Some(mut shell) = shell() else { return };
    let pid = shell.pid();
    shell.typed("exit");
    shell.output.until_ended();
    drop(shell.pty);
    until_gone(pid);
}

const TYPED: &str = "TYPEDSECRET";
const PRINTED: &str = "PRINTEDSECRET";

// The program reads nothing, so its PTY fills and the write waits.
// It can end only by failing: when the program is gone. A write
// that waited on after that would keep its thread for good.
#[test]
fn a_write_that_waits_on_a_program_that_reads_nothing_ends_when_the_pty_is_dropped() {
    let Some(mut shell) = shell() else { return };
    // The shell itself, and no program it starts: one hung up as it
    // starts a program can leave that program behind.
    shell.typed("stty raw -echo; echo deaf; while :; do :; done");
    shell.output.until_printed("\ndeaf");
    let Shell {
        pty,
        mut writer,
        output: _output,
        home: _home,
    } = shell;
    let (told, hears) = channel();
    thread::spawn(move || {
        let more_than_a_pty_holds = vec![b'x'; 1 << 20];
        told.send(None).expect("a test that waits");
        let outcome = writer.write_all(&more_than_a_pty_holds);
        told.send(Some(outcome.is_err()))
            .expect("a test that waits");
    });
    assert_eq!(hears.recv_timeout(DEADLINE), Ok(None), "the write began");

    drop(pty);

    assert_eq!(
        hears.recv_timeout(DEADLINE),
        Ok(Some(true)),
        "the write ended, refused"
    );
}

#[test]
fn no_line_of_the_log_holds_what_was_typed_or_printed() {
    let (ran, lines) = logged(|| {
        let Some(mut shell) = shell() else {
            return false;
        };
        shell.typed(&format!("echo {TYPED} PRINTED''SECRET"));
        shell.output.until_printed(PRINTED);
        shell.pty.resize(SIZE).expect("the PTY takes a size");
        drop(shell.pty);
        shell.output.until_ended();
        true
    });
    if ran {
        for (level, line) in lines {
            assert!(
                !line.contains(TYPED) && !line.contains(PRINTED) && !line.contains("SECRET"),
                "{level}: {line}"
            );
        }
    }
}
