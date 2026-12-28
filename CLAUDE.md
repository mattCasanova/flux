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

The crates. A few have a `CLAUDE.md` of their own, for what must hold
there and cannot be seen in the code: read it before changing that crate.

- `flux-math`: points, rects, sizes, grids, and every number conversion.
- `flux-input`: Flux's own events: keys, mouse, input methods.
- `flux-keys`: actions, chords, the keymap, the menus, and what a key or
  a paste sends a program.
- `flux-mux`: tabs, panes and splits, the model only. What fills a pane
  is kept outside it, by the pane's id (Matt, 2026-12-20). A split that
  would leave a pane too small to use is refused (Matt, 2026-12-21).
- `flux-notices`: the one notice showing, and for how long. A toast and
  a notice are one thing, and "notice" is the word (Matt, 2026-12-21).
- `flux-color`: a color.
- `flux-palette`: the colors a program can ask for; a crate of its own
  so a shell's side names no theme (Matt, 2026-12-23).
- `flux-font`: fonts, and measuring text and the terminal's cell.
- `flux-drawlist`: what a view asks the renderer to draw.
- `flux-cells`: a terminal's cell, row and cursor.
- `flux-paneframe`: what one pane's shell shows at a moment.
- `flux-screenbuffer`: the screen a program writes on; the only one that
  names `alacritty_terminal`.
- `flux-blocks`: the lines kept of what left the screen, in a block for
  each command, wrapped at any width.
- `flux-marks`: reads a shell's signed marks.
- `flux-terminal`: one pane's shell with no thread.
- `flux-shell`: which shell to start and how, and the script it is given.
- `flux-pty`: a PTY with a program on it; the only one that names
  `pty-process` or `rustix`.
- `flux-shellsession`: a terminal, a PTY and its two threads.
- `flux-clipboard`: the system's clipboard; the only one that names
  `arboard` (Matt's yes, 2026-12-22).
- `flux-file`: reads and writes Flux's own files; the only one that
  names `toml_edit`.
- `flux-git`: a folder's branch and branches, read from git's own files,
  and what is changed there, asked of `git`: the only one that starts
  it, and it hands `git` no setting of the repository's that runs a
  program (Matt's yes to the place, 2026-12-26; the wording is Claude's).
- `flux-changes`: reads what `git` prints of what is changed, and starts
  nothing (Matt's yes, 2026-12-26).
- `flux-history`: the commands run before.
- `flux-lookup`: what is asked of the disk on threads of its own.
- `flux-words`: a command line read as a shell reads it.
- `flux-complete`: what the word at the caret can be completed to.
- `flux-theme`: themes.
- `flux-paths`: where Flux keeps its files; the only one that reads the
  environment for them.
- `flux-config`: the settings file, the old Flux's own. Which of a
  Mac's Option keys are Alt is a setting (Matt, 2026-12-22).
- `flux-settings`: the settings page's model: its sections and rows,
  and what a press or a typed value does to a setting (Matt's yes,
  2026-12-26).
- `flux-testgpu`, `flux-testpty`, `flux-testdir`, `flux-testscene`,
  `flux-testlog`: for tests only.
- `flux-window`: the window and its event loop; the only one that names
  winit or muda.
- `flux-renderer`: drawing with the GPU; the only one that names wgpu.
- `flux-views`: what Flux shows.
- `flux-engine`: the app: routes input, holds the state, starts shells.
- `flux-log`: logging and crash reports; the only one that names
  flexi_logger.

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
  `crates/flux-engine/CLAUDE.md`, for Matt to rule on.
- Only the engine reads the clock. Whatever else turns on the time is
  handed a moment. (Claude's; Matt lets it stand.)
- One small step at a time. A step ends with something Matt runs and
  sees, the checks passing, and a commit Matt says yes to.
- No screen captures and no fake keys or clicks. What is drawn is
  checked by Matt looking, by a pixel test, or by a PNG from an example.
  A test drives `Router`: it hands in `Input`s and reads the `DrawList`.
- All work is in this checkout, built in its own `target/`. No copy of
  the source, no scratch crate (Matt, 2026-12-23).
- One agent, on the main checkout. No worktrees, no parallel agents, no
  review rounds by other agents unless Matt asks for one.
- No stress runs of a test without asking Matt first (2026-12-24):
  rerun one that fails now and then a few times, and say what was seen.
- Port, don't drag: before building anything the old Flux had, read how
  it did it (`old/crates/`) and port what fits the new layers.
- A new third-party crate waits for Matt's yes.
- No globals, singletons or mutable statics. One exception, Matt's yes
  on 2026-12-19: `flux-testlog`'s logger.
- These files stay short (Matt, 2026-12-24, of 5,000 lines: "that's
  not OK"). Design notes, what a step built, lists of types and tests
  do not go in a CLAUDE.md: the code, the tests, git and the plan hold
  those. A line goes in only if someone would break something without
  it. (The wording is Claude's.)

## Checks

```
scripts/check.sh            # everything, before a push
scripts/check.sh --commit   # format, clippy, tests: what every commit runs
cargo run                   # opens the window
cargo run -p flux-renderer --example snapshot -- /tmp/flux.png [card 1.5]
                            # a fixed scene to a PNG, no window
cargo run -p flux-engine --example picture -- target/pictures/tabs.png tabs
                            # the app itself to a PNG; the scenes are
                            # named in crates/flux-engine/examples/picture/
```

Other examples: `rail` and `settings` (`flux-views`), `prompt` (`flux-shellsession`,
outside the sandbox), `tab_time` (`flux-lookup`) and `lift_time`
(`flux-screenbuffer`), the last two with `--release`.

- The pre-commit hook (`.githooks/pre-commit`, turned on with
  `git config core.hooksPath .githooks`) runs `check.sh --commit`.
- Pixel tests and tests that start a shell on a PTY are skipped where no
  GPU or PTY opens, as in Claude Code's sandbox. The full check sets
  `FLUX_REQUIRE_GPU=1` and `FLUX_REQUIRE_PTY=1`, so there they must run.
  It also adds clippy for Linux, `cargo machete` and `cargo deny`.
- Every warning is an error in the checks. There is no CI.
- A source file past 400 lines of code warns, and past 500 fails (Matt,
  2026-12-22). Tests are not counted.
- The lints are as strict as they go without two asking for opposite
  things. The doc lints are off. `Cargo.toml` names each lint left off
  and why.
- Inside the sandbox the window server is blocked, no PTY opens, and
  `cargo deny` cannot write its cache: run `scripts/check.sh` outside it.
