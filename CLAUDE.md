# Flux

A GPU terminal with command blocks, in Rust. Flux is being rebuilt
from scratch, one small step at a time. The repo root is the new Flux.

## Where things are

- The root (`Cargo.toml`, `crates/`, `clippy.toml`, `deny.toml`,
  `rust-toolchain.toml`): the new Flux. All work goes here.
- `old/`: the previous Flux (0.6.0), moved whole with `git mv`, so
  `git log --follow` reaches its history. Frozen: read it to port a
  piece, never edit it. It is its own Cargo workspace on its own
  toolchain (1.94.1) and still builds and runs: `cd old && cargo run`,
  for comparing the two side by side. `old/README.md` describes it.
- The plan and its checklist: `~/workspace/flux/plans/rewrite-plan.md`.
  The rest of `~/workspace/flux/plans/` describes the old code; its
  paths (`crates/flux-app/...`) are now under `old/`.

## Layers

Built like Matt's engines: Dilithium2D (`~/src/games/Dilithium2D`:
`engine/shell/Shell.cpp`, `Application`, `platform/Window`) and
LiquidMetal2D (`~/src/games/LiquidMetal2D`: `viewControllers/` beside
`engine/`). The operating system's side and the app's side never mix.

Flux works in points: one pixel on most screens, two on Retina. Only
the window and the renderer, the two edges, meet pixels: the window
turns the system's pixels into points as they come in, and the
renderer turns points back into pixels as it draws. One pixel value
goes further: the terminal's cell, in the pixels the renderer draws
it with, is told to each shell's PTY with the shell's size in cells,
as a program on a PTY may ask the system how many pixels its screen
is. That stands as long as screens of more than one pixel to a point
are handled correctly (Matt, 2026-12-23). Two sets of tests hold
that: the renderer's, that the cell it says in pixels is the cell it
draws at scales 1, 1.5 and 2 (`tests/capture/cell_pixels.rs`), and
the engine's, that a change of scale reaches each shell
(`tests/flux_engine_tests/pixels.rs`, and the walk). The renderer
says the cell, the engine asks for it and hands it on as it came,
and no view is handed it; nothing on the way does arithmetic on it
(how it is carried is Claude's, not yet read by Matt). Another pixel
value leaving the window and the renderer is a new exception, to ask
Matt for (Claude's reading of his answer, not yet read by Matt).

The crates, a line each. What a crate holds, why, and which choices
are whose is in `crates/<name>/CLAUDE.md`: read those of the crates
you touch, and no others.

- `flux-math`: points, rects, sizes, grids, and every number conversion.
- `flux-input`: Flux's own events: keys, mouse, input methods.
- `flux-keys`: actions, chords, the keymap, the menus, and what a key or
  a paste sends a program.
- `flux-mux`: tabs, panes and splits, the model only.
- `flux-notices`: the one notice showing, and for how long.
- `flux-color`: a color.
- `flux-palette`: the colors a program can ask for.
- `flux-font`: fonts, and measuring text and the terminal's cell.
- `flux-drawlist`: what a view asks the renderer to draw.
- `flux-cells`: a terminal's cell, row and cursor.
- `flux-paneframe`: what one pane's shell shows at a moment.
- `flux-screenbuffer`: the screen a program writes on; the only one that
  names `alacritty_terminal`.
- `flux-blocks`: the lines kept of what left the screen, in a block for
  each command, wrapped at any width.
- `flux-marks`: reads a shell's signed marks.
- `flux-terminal`: one pane's shell with no thread: screen, kept lines,
  marks, answers.
- `flux-shell`: which shell to start and how, and the script it is
  given.
- `flux-pty`: a PTY with a program on it; the only one that names
  `pty-process` or `rustix`.
- `flux-shellsession`: one running shell: a terminal, a PTY and its two
  threads.
- `flux-clipboard`: reads the system's clipboard; the only one that
  names `arboard`.
- `flux-file`: reads and writes Flux's own files.
- `flux-git`: the branch a folder's repository is on, and its branches,
  read from git's own files.
- `flux-history`: the commands run before, from the shell's file and
  Flux's own.
- `flux-lookup`: what is asked of the disk on threads of its own: the
  history's files, and what a folder holds.
- `flux-words`: a command line read as a shell reads it, and a name
  written into one.
- `flux-complete`: what the word at the caret can be completed to.
- `flux-theme`: themes.
- `flux-paths`: where Flux keeps its files.
- `flux-config`: the settings file.
- `flux-testgpu`: tests: a GPU, or skip.
- `flux-testpty`: tests: a PTY, or skip.
- `flux-testdir`: tests: a folder of their own.
- `flux-testscene`: tests: what a scene is built from.
- `flux-testlog`: tests: the lines a test logged.
- `flux-window`: the window and its event loop; the only one that names
  winit or muda.
- `flux-renderer`: drawing with the GPU; the only one that names wgpu.
- `flux-views`: what Flux shows: the sidebar, the panes, the title bar.
- `flux-engine`: the app: routes input, holds the state, starts the
  shells.
- `flux-log`: logging and crash reports.

Logging: every crate calls the `log` macros (`log::info!`, …) and
none chooses where they go. Only `main` does, first thing, through
`flux_log::start`: a rolling file,
`~/.local/state/flux/flux_rCURRENT.log` (or under `$XDG_STATE_HOME`),
with warnings and errors also on the terminal, and a crash report
per crash in `crashes/` beside it. Read both when something went
wrong. An error is logged whole, cause by cause, with
`flux_log::chain`. No line of the log holds what a person typed, at
any level: an input is logged as its `Debug` text, which leaves it
out (`flux-input`). Nor does one hold what a program printed. The
terminal's library and its parser log that themselves, at debug and
at trace (a title, a link's address, each OSC they have no use for),
and the library that shapes text logs what it shapes, so the lines of
`alacritty_terminal`, `vte` and `cosmic_text` are written only as
warnings and errors, whatever `RUST_LOG` asks for: `run` names them
in the `LogConfig` (`LOG_WARNINGS_ONLY`), and `flux-log` refuses
the rest. That the real logger refuses them is read, not run: only
its rule is tested.

A new crate is a new layer. A piece we know will stand on its own
gets its crate early, even with one user (the renderer, the log), so
it stays apart from the start. Where the old Flux already cut a piece
into a crate, that cut comes first, never a stand-in to move later:
read the old crate and port its shape (as `flux-keys` was). Many
small crates, each named for one thing. Matt decides.

## Whose rules these are

A line that ends "(Matt, a date)" is a decision Matt made that day.
A line with no name was written by a Claude. On 2026-12-22 Matt was
shown a list of every rule under "Code rules", "How the work goes"
and "Checks" as they stood, and signed off on them all, for now.
He decided the named ones and agreed to the rest: say so when
quoting one. A rule added after that day says whose it is, "Matt"
with the date or "Claude's, not yet read by Matt", and is not his
until he has read it.

## Code rules

- Fixed values (names, sizes, labels, colors, settings) live in the
  crate's `constants.rs`, never inline. Text in log and error messages
  stays where it is used.
- Errors are values: a crate's own error enum, written with
  `thiserror` (Matt's yes, 2026-12-22), with `Display` for its own
  message and `source()` keeping the cause. The message leaves the
  cause out, so a log that walks the chain shows each link once. No
  `unwrap`/`expect`/`panic!` in shipped code.
- No comment says what the code does: names, types and test names
  do that, and the checks keep them true. A comment says why, only
  when the code cannot (a limit of winit, a reason for a value). No
  doc comments on items, no file headers. A lint exception's reason
  goes in `#[expect(lint, reason = "…")]`.
- A value's unit is its type, not a comment. Every place and length
  outside the window and the renderer is in points; a pixel value has
  its own type (`PixelSize`, the renderer's `PixelRect`) and never
  leaves those two, but for one: the terminal's cell in pixels,
  which a shell's PTY is told, as long as screens of more than one
  pixel to a point are handled correctly (Matt, 2026-12-23). The
  tests that hold that are the renderer's at scales 1, 1.5 and 2
  (`tests/capture/cell_pixels.rs`) and the engine's on a change of
  scale (`tests/flux_engine_tests/pixels.rs`, and the walk). The
  value leaves the renderer as a `PixelSize` and goes on inside a
  `TerminalSize`, as its `cell_pixels`; no view is handed it, and
  nothing between the renderer and the PTY does arithmetic on it
  or lays anything out by it (how it is carried is Claude's, not
  yet read by Matt). Another pixel value leaving the window and
  the renderer is a new exception, to ask Matt for (Claude's
  reading of his answer, not yet read by Matt).
- No `unsafe`: the workspace denies it. One exception, Matt's yes
  on 2026-12-20: `flux-renderer`'s `metal.rs`, behind
  `#[expect(unsafe_code, reason = "…")]`. Another needs his yes; the
  rule itself stays.
- No bare `as` casts: a conversion is named (`f64::from`,
  `u32::try_from`). Where none exists (`f64` to `f32`), `as` sits in
  one small function in `flux_math::num`, with an `#[expect]` and its
  reason. Places are `f32` points from where they enter Flux
  (`os_input.rs`).
- Unit-test anything that can be tested without a window or a GPU
  (pull the pure part out into a function if needed). A test of what
  a crate makes public goes in the crate's `tests/` folder, where
  only the public face can be reached; a test of a private function
  stays in a `#[cfg(test)] mod tests` at the foot of its file. The
  public tests are the thorough ones, and the private ones are few
  and small (Matt, 2026-12-22). A crate's public tests are one
  program, named for the crate: `tests/flux_mux_tests.rs`, or
  `tests/flux_mux_tests/main.rs` with a file for each subject when
  one file would be hard to read. Nothing is made public only so
  that a test can reach it. A should-not-happen
  that is logged before a fallback is checked by a test that reads the
  log (`flux_testlog::logged`).

## How the work goes

- Two things that do work for each other (the engine and the
  settings file, the engine and the window) meet at a trait, so each
  is tested with a stand-in for the other (Matt, 2026-12-20). A
  value handed over (a `DrawList`, an `Input`) needs none: a test
  makes the value.
- Work that waits on something outside Flux (the disk; later the
  shell) is not done on the thread that draws. (One thing breaks
  this today: a paste reads the clipboard on that thread. The
  reason and the cost are under "Layers", `flux-engine`, "Paste":
  an exception, Claude's, for Matt to rule on; not yet read by
  him.)
- Only the engine reads the clock (`parts.rs`, `Clock`). Whatever
  else turns on the time is handed a moment, as a view is handed
  its bounds. (Claude's. It carried Matt's name until 2026-12-22,
  when he said he never made it: a Claude put the clock in the
  engine. He lets it stand.)

- One small step at a time. A step ends with something Matt runs and
  sees, the checks below passing, and a commit he says yes to.
- No screen captures and no screen-recording permission: what is drawn
  is checked by Matt looking, or off screen: a test in
  `crates/flux-renderer/tests/capture/` that reads pixels back, or
  a PNG from the snapshot example, which an agent can open and look
  at. Nor fake keys or clicks: they land in whatever app is in front.
  A test drives `Router` instead: it runs an `Action`, or hands
  in the
  `Input`s a key or a click makes, and reads the `DrawList` back.
- All work is in this checkout, built in its own `target/`. No copy of
  the source, no scratch crate, no build anywhere else (Matt,
  2026-12-23).
- No stress runs of a test without asking Matt first: rerun one that
  fails now and then a few times, and say what was seen. (He asked on
  2026-12-24; the wording is Claude's.)
- These files stay short. This one holds what is true of all of Flux,
  and a crate's holds what someone changing it must know and cannot
  see in its code: what it promises, its limits, and which choices are
  whose. Not how it works line by line, not a list of its tests, not
  what an earlier step did. A step leaves a crate's file no longer
  than it found it, or says why. (Matt, 2026-12-24, on this one at
  4,666 lines: "That seems unnecessary." The rest is Claude's.)
- One agent, on the main checkout. No worktrees, no parallel agents,
  no review rounds by other agents unless Matt asks for one.
- Port, don't drag: take an old piece only when a step needs it, read
  it whole, and bring over only what fits the new layers. Before
  building anything the old Flux had, read how it did it
  (`old/crates/`) and port that, rather than invent another.
- A new third-party crate waits for Matt's yes.
- No globals, singletons or mutable statics: everything hangs off an
  object that is passed in. One exception, Matt's yes on 2026-12-19:
  `flux-testlog`, which only tests depend on. The `log` crate sends
  every line to one logger per process, set once, so the logger that
  catches lines for tests is a static, and each test's lines are its
  thread's own.

## Checks

```
scripts/check.sh            # everything, before a push
scripts/check.sh --commit   # format, clippy, tests: what every commit runs
cargo run                   # opens the window
cargo run -p flux-renderer --example snapshot -- /tmp/flux.png
                            # draws a fixed scene to a PNG, no window
cargo run -p flux-renderer --example snapshot -- target/pictures/card-15x.png card 1.5
                            # a terminal's test card, at a scale:
                            # shapes (when none is named), card
cargo run -p flux-engine --example picture -- target/pictures/tabs.png tabs
                            # draws the app itself to a PNG, no window:
                            # start (when none is named), tabs, panes, notice,
                            # composing, vim, no-shell, scrollback,
                            # rail, scrolled, mascot, mascot-tall, boxes, boxes-tall,
                            # wide, and header, header-running, header-scrolled,
                            # header-panes, each also with -tall,
                            # box, box-empty, box-running, box-lines, box-wrapped,
                            # box-most, box-panes, menu, menu-branches, menu-panes,
                            # the same,
                            # and rows, rows-rail, rows-opening
cargo run -p flux-views --example rail -- target/pictures
                            # draws a rail closed, half open and open over a
                            # pane of text, with long titles: three PNGs
cargo run -p flux-shellsession --example prompt
                            # starts /bin/sh on a PTY, types a command and
                            # prints its screen as text (outside the sandbox)
cargo run -p flux-lookup --example tab_time --release
                            # prints how long a folder of 10,000 takes to list and fit
cargo run -p flux-screenbuffer --example lift_time --release
                            # prints how long a lift of every row a screen
                            # keeps takes (it reads a clock, so it is no test)
```

The pre-commit hook (`.githooks/pre-commit`, turned on with
`git config core.hooksPath .githooks`) runs `check.sh --commit`, a few
seconds. There the pixel tests pass without running when no GPU opens
(as in Claude Code's sandbox); the full run sets `FLUX_REQUIRE_GPU=1`,
so there they must run. The tests that start a shell on a PTY
(`tests/pty.rs`, and `flux-shell`'s `tests/pty/`) are the same: skipped where no PTY opens, and run
by the full check with `FLUX_REQUIRE_PTY=1`. It also adds clippy for Linux, `cargo machete`
(dependencies listed and never used) and `cargo deny` (`deny.toml`:
allowed licenses, no crate with a known security advisory, crates.io
only). Every warning is an error in the
checks; a build in progress only warns. There is no CI.

Every run also counts each source file's lines of code, down to its
`mod tests`: past 400 the check says so and passes, and past 500 it
fails (Matt, 2026-12-22). It is the one warning in the checks that
is not an error: a file is told it is getting long while there is
still time to plan the split. Files in `tests/` are not counted.

The lints are as strict as they go without two asking for opposite
things: every rustc lint group, clippy's pedantic, nursery and cargo
groups, and each restriction lint that contradicts nothing. The doc
lints are off: Flux is an app, and no one reads its API docs.
`Cargo.toml` names each lint left off and why. An exception in code is
`#[expect(lint, reason = "…")]`, never `#[allow]`.

Inside Claude Code's sandbox the window server is blocked (a run logs
"Connection invalid"), no PTY opens, and `cargo deny` cannot write its
advisory cache. Each needs a run outside the sandbox, so
`scripts/check.sh` does too.
