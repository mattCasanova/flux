//! Tests of the doors, each on made-up code.

use super::world::{BUILD_ENV, ENV, HOME, WRITES};
use super::*;

fn uses(door: &Door, name: &str, text: &str) -> Vec<String> {
    let file = SourceFile::of(name, text);
    let found: Vec<Found> = known::uses(&file, door.needles, door.tests_too)
        .into_iter()
        .map(|(at, what)| Found::at(&file, at, &what))
        .collect();
    // The door's own list, less the entries this one file cannot
    // use (which `faults` would call stale).
    let open: Vec<Known> = door
        .open
        .iter()
        .copied()
        .filter(|open| name.starts_with(open.file))
        .collect();
    known::faults(&found, &open)
}

const ELSEWHERE: &str = "crates/flux-mux/src/state.rs";

#[test]
fn unsafe_elsewhere_is_found_and_in_its_files_is_not() {
    let text = "fn a() {\n    unsafe { b() }\n}\n";
    assert_eq!(
        uses(&UNSAFE, ELSEWHERE, text),
        ["crates/flux-mux/src/state.rs:2: `unsafe`: unsafe { b() }"]
    );
    assert_eq!(uses(&UNSAFE, PTY, text), [""; 0]);
    let quiet = "#[expect(unsafe_code, reason = \"x\")]\n// unsafe\nfn a() { b(\"unsafe\") }\n";
    assert_eq!(uses(&UNSAFE, ELSEWHERE, quiet), [""; 0]);
    let in_test = "#[cfg(test)]\nmod tests {\n    fn a() { unsafe { b() } }\n}\n";
    assert_eq!(uses(&UNSAFE, ELSEWHERE, in_test), [""; 0]);
}

#[test]
fn a_started_program_is_found_however_it_is_named() {
    let found = |text: &str| uses(&COMMAND, ELSEWHERE, text).len();
    assert_eq!(found("fn a() { std::process::Command::new(\"ls\"); }\n"), 2);
    assert_eq!(
        found("use std::process::Command;\nfn a() { Command::new(\"ls\"); }\n"),
        2
    );
    assert_eq!(found("use std::process::{Command, Stdio};\n"), 1);
    assert_eq!(found("fn a() { let id = std::process::id(); }\n"), 0);
    assert_eq!(found("enum Icon { Command }\n"), 0);
    assert_eq!(
        uses(&COMMAND, PLATFORM, "use std::process::Command;\n"),
        [""; 0]
    );
}

#[test]
fn a_started_thread_is_found() {
    let found = |text: &str| uses(&THREADS, ELSEWHERE, text).len();
    assert_eq!(found("fn a() { std::thread::spawn(|| {}); }\n"), 1);
    assert_eq!(found("fn a() { thread::Builder::new(); }\n"), 1);
    assert_eq!(found("fn a() { std::thread::scope(|s| {}); }\n"), 1);
    assert_eq!(found("fn a() { std::thread::sleep(d); }\n"), 0);
}

#[test]
fn a_read_of_either_clock_is_found() {
    let found = |door: &Door, text: &str| uses(door, ELSEWHERE, text).len();
    assert_eq!(found(&CLOCK, "fn a() { let t = Instant::now(); }\n"), 1);
    assert_eq!(found(&CLOCK, "fn a(t: Instant) { t.elapsed(); }\n"), 1);
    assert_eq!(found(&CLOCK, "fn a(t: Instant) -> Instant { t }\n"), 0);
    assert_eq!(found(&WALL_CLOCK, "fn a() { SystemTime::now(); }\n"), 1);
    assert_eq!(found(&WALL_CLOCK, "fn a(t: SystemTime) {}\n"), 0);
}

#[test]
fn a_written_file_is_found() {
    let found = |text: &str| uses(&WRITES, ELSEWHERE, text).len();
    assert_eq!(found("fn a() { std::fs::write(p, b); }\n"), 1);
    assert_eq!(found("fn a() { fs::rename(a, b); }\n"), 1);
    assert_eq!(found("fn a() { std::fs::File::create(p); }\n"), 1);
    assert_eq!(found("fn a() { OpenOptions::new().append(true); }\n"), 1);
    assert_eq!(found("fn a() { std::fs::create_dir_all(p); }\n"), 1);
    assert_eq!(found("fn a() { std::fs::remove_file(p); }\n"), 1);
    assert_eq!(found("fn a() { std::fs::read_to_string(p); }\n"), 0);
    assert_eq!(found("fn a() { std::fs::File::open(p); }\n"), 0);
}

#[test]
fn a_read_of_the_environment_is_found() {
    let found = |text: &str| uses(&ENV, ELSEWHERE, text).len();
    assert_eq!(found("fn a() { std::env::var(\"HOME\"); }\n"), 1);
    assert_eq!(found("fn a() { env::var_os(\"HOME\"); }\n"), 1);
    assert_eq!(found("use std::env::{var, vars};\n"), 1);
    assert_eq!(found("fn a() { std::env::temp_dir(); }\n"), 0);
}

#[test]
fn the_gpu_and_the_window_are_found_in_tests_too() {
    let in_test =
        "#[cfg(test)]\nmod tests {\n    use wgpu::Device;\n    use winit::window::Window;\n}\n";
    assert_eq!(uses(&WGPU, ELSEWHERE, in_test).len(), 1);
    assert_eq!(uses(&WINIT, ELSEWHERE, in_test).len(), 1);
    assert_eq!(uses(&WGPU, "crates/flux-app/src/app.rs", in_test).len(), 1);
    assert_eq!(uses(&WINIT, "crates/flux-app/src/app.rs", in_test), [""; 0]);
    assert_eq!(
        uses(&WGPU, "crates/flux-renderer/src/core/gpu.rs", in_test),
        [""; 0]
    );
}

#[test]
fn a_wait_on_the_gpu_is_found() {
    let found = |text: &str| uses(&BLOCK_ON, ELSEWHERE, text).len();
    assert_eq!(found("fn a() { pollster::block_on(f()); }\n"), 1);
    assert_eq!(
        found("fn a() { d.poll(PollType::wait_indefinitely()); }\n"),
        1
    );
    assert_eq!(found("fn a() { d.poll(PollType::Poll); }\n"), 0);
}

#[test]
fn a_write_to_a_pty_is_found() {
    let found = |text: &str| pty_writes(&SourceFile::of(ELSEWHERE, text)).len();
    assert_eq!(
        found("fn a(pane: &mut Pane) { pane.pty.write(b\"x\"); }\n"),
        1
    );
    assert_eq!(
        found("fn a(p: &mut Pane) {\n    match p\n        .pty\n        .write(b) {}\n}\n"),
        1
    );
    assert_eq!(
        found("fn a(p: &mut dyn Pty) { Pty::write(p, b\"x\"); }\n"),
        1
    );
    assert_eq!(
        found("fn a(pane: &mut Pane) { pane.send(b\"x\", now); }\n"),
        0
    );
    assert_eq!(found("fn a(pane: &Pane) { pane.pty.read_events(); }\n"), 0);
    assert_eq!(found("fn a() { options.write(true); }\n"), 0);
    assert_eq!(
        found("fn a() { let pty = 1; }\nfn b() { file.write(b\"x\"); }\n"),
        0
    );
}

#[test]
fn a_door_is_not_walked_round_by_another_spelling() {
    let found = |door: &Door, text: &str| uses(door, ELSEWHERE, text).len();
    // Grouped and renamed imports of a guarded module or type.
    assert_eq!(found(&WRITES, "use std::fs::{write, File};\n"), 1);
    assert_eq!(found(&WRITES, "use std::fs as disk;\n"), 1);
    assert_eq!(found(&THREADS, "use std::thread::{spawn, sleep};\n"), 1);
    assert_eq!(found(&THREADS, "use std::thread as t;\n"), 1);
    assert_eq!(found(&ENV, "use std::env as e;\n"), 1);
    assert_eq!(found(&COMMAND, "use std::process as p;\n"), 1);
    assert_eq!(found(&COMMAND, "use std::process::Command as Run;\n"), 2);
    assert_eq!(found(&COMMAND, "type Run = std::process::Command;\n"), 1);
}

#[test]
fn a_clock_is_not_reached_by_another_spelling() {
    let found = |door: &Door, text: &str| uses(door, ELSEWHERE, text).len();
    assert_eq!(found(&CLOCK, "use std::time::Instant as Clock;\n"), 1);
    assert_eq!(found(&CLOCK, "use std::time as t;\n"), 1);
    assert_eq!(found(&CLOCK, "fn a() { <Instant>::now(); }\n"), 1);
    assert_eq!(
        found(&CLOCK, "fn a(t: Instant) { Instant::elapsed(&t); }\n"),
        1
    );
    assert_eq!(
        found(&WALL_CLOCK, "use std::time::SystemTime as Wall;\n"),
        1
    );
    assert_eq!(found(&WALL_CLOCK, "fn a() { <SystemTime>::now(); }\n"), 1);
    // Everything of a guarded module brought in bare.
    assert_eq!(found(&WRITES, "use std::fs::*;\n"), 1);
    assert_eq!(found(&THREADS, "use std::thread::*;\n"), 1);
    assert_eq!(found(&ENV, "use std::env::*;\n"), 1);
    assert_eq!(found(&COMMAND, "use std::process::*;\n"), 1);
    assert_eq!(found(&CLOCK, "use std::time::*;\n"), 1);
    // Plain reads are still let be.
    assert_eq!(found(&WRITES, "fn a() { std::fs::read(p); }\n"), 0);
    assert_eq!(found(&CLOCK, "use std::time::{Duration, Instant};\n"), 0);
}

#[test]
fn the_other_ways_through_each_door_are_found() {
    let found = |door: &Door, text: &str| uses(door, ELSEWHERE, text).len();
    assert_eq!(found(&WRITES, "fn a() { std::fs::hard_link(a, b); }\n"), 1);
    assert_eq!(
        found(&WRITES, "fn a() { std::os::unix::fs::symlink(a, b); }\n"),
        1
    );
    assert_eq!(found(&WRITES, "fn a(f: &File) { f.set_len(0); }\n"), 1);
    assert_eq!(found(&WRITES, "fn a() { UnixListener::bind(p); }\n"), 1);
    assert_eq!(found(&WRITES, "fn a() { tempfile::tempdir(); }\n"), 1);
    assert_eq!(
        found(
            &WRITES,
            "fn a(p: &Path) { p.is_symlink(); p.symlink_metadata(); }\n"
        ),
        0
    );
    assert_eq!(found(&HOME, "fn a() { dirs::home_dir(); }\n"), 1);
    assert_eq!(found(&HOME, "fn a() { std::env::home_dir(); }\n"), 1);
    assert_eq!(found(&HOME, "fn a() { subdirs::list(); }\n"), 0);
    assert_eq!(
        found(&BUILD_ENV, "const V: &str = env!(\"CARGO_PKG_VERSION\");\n"),
        1
    );
    assert_eq!(
        found(
            &BUILD_ENV,
            "const S: Option<&str> = option_env!(\"SHA\");\n"
        ),
        1
    );
    assert_eq!(
        found(
            &COMMAND,
            "fn a() { portable_pty::CommandBuilder::new(\"zsh\"); }\n"
        ),
        1
    );
    assert_eq!(
        found(
            &BLOCK_ON,
            "fn a() { d.poll(wgpu::PollType::Wait { .. }); }\n"
        ),
        1
    );
    assert_eq!(
        found(
            &WGPU,
            "use wgpu_types::Extent3d;\nuse naga::Module;\nuse raw_window_handle::Handle;\n"
        ),
        3
    );
}

#[test]
fn a_write_all_to_a_pty_is_found() {
    let found = |text: &str| pty_writes(&SourceFile::of(ELSEWHERE, text)).len();
    assert_eq!(
        found("fn a(pane: &mut Pane) { pane.pty.write_all(b\"x\"); }\n"),
        1
    );
    assert_eq!(found("fn a(f: &mut File) { f.write_all(b\"x\"); }\n"), 0);
}

#[test]
fn a_quiet_door_is_found_as_a_method_or_by_its_path() {
    let found = |text: &str| uses(&QUIET_DOORS, ELSEWHERE, text).len();
    assert_eq!(found("fn a(p: &mut Pane) { p.reply(b\"x\"); }\n"), 1);
    assert_eq!(found("fn a(p: &mut Pane) { Pane::reply(p, b\"x\"); }\n"), 1);
    assert_eq!(
        found("fn a(p: &mut Pane) { p.send_setup(b\"x\", t); }\n"),
        1
    );
    assert_eq!(
        found("fn a(p: &mut Pane) { flux_mux::Pane::send_setup(p, b\"x\", t); }\n"),
        1
    );
    assert_eq!(found("fn a(p: &mut Pane) { p.send(b\"x\", t); }\n"), 0);
    assert_eq!(found("fn a(p: &Pane) { let r = p.replyable(); }\n"), 0);
}
