# Flux

A GPU terminal with command blocks, in Rust, rebuilt from scratch. The
repo root is the new Flux.

## Where things are

- The root (`Cargo.toml`, `crates/`): the new Flux. All work goes here.
- `old/`: the previous Flux (0.6.0), frozen. Read it to port a piece,
  never edit it. It is its own workspace on its own toolchain (1.94.1)
  and still runs, for comparing the two: `cd old && cargo run`.
- What is left to build: `~/workspace/flux/plans/backlog.md`. A short
  plan beside it, when there is one, is the piece in hand. The designs
  kept in that folder were written for the old code, now under `old/`.

## Layers

Built like Matt's engines, Dilithium2D (`~/src/games/Dilithium2D`:
`engine/shell/Shell.cpp`, `Application`, `platform/Window`) and
LiquidMetal2D (`~/src/games/LiquidMetal2D`: `viewControllers/` beside
`engine/`). The operating system's side and the app's side never mix.

Flux works in points. Only the window and the renderer meet pixels.

A new crate is a new layer. A piece that will stand on its own gets its
crate early, even with one user. Where the old Flux already cut a piece
into a crate, port that cut first, never a stand-in to move later. Many
small crates, each named for one thing. Matt decides.

Each crate is a folder under `crates/`, named for one thing. A few
have a `CLAUDE.md` of their own, for what must hold there and cannot
be seen in the code: read it before changing that crate.

These seams hold:

- What fills a pane is kept outside `flux-mux`, by the pane's id
  (Matt, 2026-12-20). A split that would leave a pane too small to
  use is refused (Matt, 2026-12-21).
- A toast and a notice are one thing, and "notice" is the word
  (Matt, 2026-12-21).
- `flux-palette` is its own crate so a shell's side names no theme
  (Matt, 2026-12-23).
- Only `flux-screenbuffer` names `alacritty_terminal`. Only
  `flux-pty` names `pty-process` or `rustix`. Only `flux-clipboard`
  names `arboard` (Matt's yes, 2026-12-22). Only `flux-file` names
  `toml_edit`. Only `flux-window` names winit or muda, and
  `objc2-app-kit`, which it asks where the pointer is as a file is
  dropped until winit says (Matt's yes, 2027-01-01; the wording is
  Claude's). Only `flux-renderer` names wgpu. Only `flux-log` names
  flexi_logger. Only `flux-paths` reads the environment for Flux's
  files.
- `flux-git` reads a folder's branch from git's own files, and asks
  `git` what is changed: the only crate that starts it, and it hands
  `git` no setting of the repository's that runs a program (Matt's
  yes to the place, 2026-12-26). `flux-changes` reads what `git`
  prints, and starts nothing (Matt's yes, 2026-12-26).
- `flux-account` asks the system for the record of the account Flux
  runs as: the only crate that starts `id` or `getent`, which it hands
  no environment. Only the record's shell leaves it (Matt's yes to
  the crate and the way, 2026-12-30; the wording is Claude's).
- `flux-session` keeps the tabs Flux closed with: the only crate
  that names their files or holds the lock on them. No error or log
  line of its holds anything of a file's text, which lists folders
  (Matt's yes to the crate, 2026-12-31; the wording is Claude's).
- Which of a Mac's Option keys are Alt is a setting (Matt,
  2026-12-22).

Logging: every crate calls the `log` macros and only `main` chooses
where they go, through `flux_log::start`: a rolling file,
`~/.local/state/flux/flux_rCURRENT.log` (or under `$XDG_STATE_HOME`),
and a crash report per crash in `crashes/` beside it. Read both when
something went wrong. An error is logged whole, cause by cause, with
`flux_log::chain`. No line holds what a person typed or what a program
printed, at any level: an input's `Debug` leaves it out, and the lines
of `alacritty_terminal`, `vte` and `cosmic_text` are written only as
warnings and errors (`LOG_WARNINGS_ONLY`).

## Whose rules these are

A line that ends "(Matt, a date)" is a decision Matt made that day. A
line with no name was written by a Claude. On 2026-12-22 Matt was shown
every rule under "Code rules", "How the work goes" and "Checks" and
signed off on them all, for now: Matt decided the named ones and agreed
to the rest, so say so when quoting one. A rule added since says whose
it is, and is not Matt's until Matt has read it. These files were
shortened on 2026-12-24 at Matt's word: the wording is Claude's, and no
rule was meant to change.

## Code rules

- Fixed values (names, sizes, labels, colors, settings) live in the
  crate's `constants.rs`, never inline. Text in log and error messages
  stays where it is used.
- Errors are values: a crate's own error enum, written with `thiserror`
  (Matt's yes, 2026-12-22), with `Display` for its own message and
  `source()` keeping the cause. The message leaves the cause out. No
  `unwrap`/`expect`/`panic!` in shipped code.
- No comment says what the code does. A comment says why, only when the
  code cannot. No doc comments on items, no file headers.
- A value's unit is its type. Every place and length outside the window
  and the renderer is in points. A pixel value has its own type
  (`PixelSize`, `PixelRect`) and never leaves those two, but for one:
  the terminal's cell in pixels, which a shell's PTY is told, as long as
  screens of more than one pixel to a point are handled correctly (Matt,
  2026-12-23). `tests/capture/cell_pixels.rs` and the engine's
  `pixels.rs` hold that. Nothing between the renderer and the PTY does
  arithmetic on it. Another pixel value leaving those two is a new
  exception, to ask Matt for.
- No `unsafe`: the workspace denies it. One exception, Matt's yes on
  2026-12-20: `flux-renderer`'s `metal.rs`. Another needs Matt's yes.
- No bare `as` casts: a conversion is named (`f64::from`,
  `u32::try_from`). Where none exists, `as` sits in one small function
  in `flux_math::num`. Places are `f32` points from where they enter
  Flux (`os_input.rs`).
- Unit-test anything that can be tested without a window or a GPU. A
  test of what a crate makes public goes in its `tests/` folder, one
  program named for the crate (`tests/flux_mux_tests.rs`, or a folder
  of that name with a file a subject). A test of a private function
  stays at the foot of its file. The public tests are the thorough
  ones, and the private ones are few and small (Matt, 2026-12-22).
  Nothing is made public only so that a test can reach it.
- A should-not-happen is logged before a fallback, and a test reads the
  log for it (`flux_testlog::logged`).
- An exception to a lint is `#[expect(lint, reason = "…")]`, never
  `#[allow]`.

## How the work goes

- Two things that do work for each other meet at a trait, so each is
  tested with a stand-in for the other (Matt, 2026-12-20). A value
  handed over (a `DrawList`, an `Input`) needs none.
- Work that waits on something outside Flux is not done on the thread
  that draws. The exceptions that stand today are in
  `crates/flux-engine/CLAUDE.md`.
- Only the engine reads the clock. Whatever else turns on the time is
  handed a moment. (Claude's; Matt lets it stand.) One exception: a
  shell's reader times how long a batch has been open (mode 2026,
  `crates/flux-shellsession/src/reader.rs`), as nothing else is awake
  to.
- One small step at a time. A step ends with something Matt runs and
  sees, the checks passing, and a commit Matt says yes to.
- No screen captures and no fake keys or clicks. What is drawn is
  checked by Matt looking, by a pixel test, or by a PNG from an example.
  A test drives `Router`: it hands in `Input`s and reads the `DrawList`.
  One exception (Matt, 2026-12-28): `scripts/perf-typing.sh` posts keys
  to the Flux it starts and to no other program, to time a key to its
  frame. No test does.
- All work is in this checkout, built in its own `target/`. No copy of
  the source, no scratch crate (Matt, 2026-12-23).
- One agent, on the main checkout. No worktrees, no parallel agents, no
  review rounds by other agents unless Matt asks for one.
- No stress runs of a test without asking Matt first (2026-12-24):
  rerun one that fails now and then a few times, and say what was seen.
- Port, don't drag: before building anything the old Flux had, read how
  it did it (`old/crates/`) and port what fits the new layers.
- A new third-party crate waits for Matt's yes.
- No globals, singletons or mutable statics. Two exceptions, both in
  tests only: `flux-testlog`'s logger (Matt's yes, 2026-12-19), and
  the lock that runs the engine's stories one at a time (Matt's yes,
  2026-12-31).
- These files stay short (Matt, 2026-12-24, of 5,000 lines: "that's
  not OK"). Design notes, what a step built, lists of types and tests
  do not go in a CLAUDE.md: the code, the tests, git and the plan hold
  those. A line goes in only if someone would break something without
  it. (The wording is Claude's.)
- A line Claude writes is not a rule until Matt has read it. Do not
  mark a standing rule "Matt has not read it" and leave it in.

## Checks

```
scripts/check.sh            # everything: what CI runs, and a full local run
scripts/check.sh --commit   # gitleaks, format, clippy, --lib --bins
scripts/check.sh --push     # the same fast gate as a commit
cargo run                   # opens the window
cargo run -p flux-renderer --example snapshot -- /tmp/flux.png [card 1.5]
                            # a fixed scene to a PNG, no window
cargo run -p flux-engine --example picture -- target/pictures/tabs.png tabs
                            # the app itself to a PNG; the scenes are
                            # named in crates/flux-engine/examples/picture/
```

Other examples: `rail` and `settings` (`flux-views`), `prompt` (`flux-shellsession`,
outside the sandbox), `tab_time` (`flux-lookup`), `view_time`
(`flux-blocks`), `lift_time` (`flux-screenbuffer`) and `feed_time`
(`flux-terminal`), the last four with `--release`. `scripts/perf-core.sh` runs `feed_time` on
the three floods and counts its instructions: a change to how a
terminal reads is measured there first, with no window.
`scripts/perf-typing.sh` times a key to the frame that shows its
letter, from Flux's own log, at a prompt and in a program.
`scripts/perf-frames.sh` times the frames Flux shows while it reads a
flood, from the same log, a flood of batches (mode 2026) among them.
A flood is timed to the terminal's answer
that it has read it all, with its cursor checked
(`scripts/perf-timed.pl`), and not to the writer's last write.

`scripts/build-trained.sh` makes the Flux to run day to day,
`target/trained/flux`: built once to count what runs, run on output
of the kinds a terminal reads, and built again with the counts
(a profile-guided build). It reads a flood 12 to 18% faster than
what `cargo build --release` makes, which stays as it is and is the
one the tests and the checks build. The counts fit the source they
were made from, and are kept nowhere. `scripts/run-trained.sh` is
`cargo run --release` for it: it builds where the source has changed
since the last trained build, and starts Flux.

- The hooks live in `.githooks`, turned on with
  `git config core.hooksPath .githooks`. Pre-commit runs
  `check.sh --commit`. Pre-push runs `check.sh --push`, the same
  fast gate: a long hook can outlast git's connection and drop the
  push.
- Commit and push run `cargo test --workspace --lib --bins`: the
  tests in `src/` and on the binary. The thorough tests in each
  crate's `tests/` folder run in CI.
- GitHub runs `scripts/check.sh` on each push to `master` and each
  pull request, on Linux and on a Mac. The Mac job is where a missing
  GPU fails the pixel tests. A weekly job runs `cargo deny` again,
  because an advisory is a calendar event.
- Pixel tests and tests that start a shell on a PTY are skipped where no
  GPU or PTY opens, as in Claude Code's sandbox. The full check sets
  `FLUX_REQUIRE_GPU=1` on a Mac and `FLUX_REQUIRE_PTY=1`, so there
  they must run. It also adds clippy for Linux on a Mac, `cargo machete`
  and `cargo deny`. Each step's time is printed at the end.
- Every warning is an error in the checks.
- `flux-core` (`~/src/flux-core`, Flux's terminal core, a repo of its
  own) holds copies of the compiler's version, the lints, `clippy.toml`
  and the hooks. These are the source: change one here first, then
  copy it there in the same sitting. Where the core is checked out
  beside this repo, the checks warn when a copy differs (Matt,
  2026-12-30).
- A source file past 400 lines of code warns, and past 500 fails (Matt,
  2026-12-22). Tests are not counted.
- The lints are as strict as they go without two asking for opposite
  things. The doc lints are off. `Cargo.toml` names each lint left off
  and why.
- Inside the sandbox the window server is blocked, no PTY opens, and
  `cargo deny` cannot write its cache: run `scripts/check.sh` outside it.
- `gitleaks` must be installed (`brew install gitleaks`).
