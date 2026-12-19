# Architecture rules

How Flux is put together, as rules the gate checks. The rules are
tests in `crates/flux-rules` (a rule here is one test or a few, named
under it); `scripts/gate.sh` runs them, and so do the pre-commit and
pre-push hooks. A rule that fails prints the file and line.

The source rules read text with comments and strings blanked. They
do not parse Rust and know no types: each looks for the ways a thing
is spelled, and a spelling nobody thought of gets past. What each one
is known not to see is said under it, and what none of them can see
is at the end. Only two things here are held by the compiler and not
by spelling: the edges between crates (rule 1) and writes to a PTY
from outside `flux-mux` (rule 5).

Where a rule lets something be, the exception is named in the rule's
own file: the file, the function when it matters, a few words of the
line, and why. An exception for a line says how many lines it is for
and fails when it matches more or fewer; one for a file or a function
fails when it matches nothing. Changing a rule or its list is a
change to a gate file, and `crates/flux-rules/loosened.md` must say
so.

That check (the tripwire, `nothing_is_loosened`) reads the folder as
it is, not what git has been told of. So a file not yet committed
that lies under a watched path (`scripts/`, `.github/workflows/`,
`crates/flux-rules/src/`) fails it, in every gate and in both hooks
(but for a push that only deletes, which runs nothing), until the file is committed with its line in `loosened.md` or moved
out of the tree. That is meant: a gate script that is there and
runs is part of the gate, whether or not git knows it.

## The shape

```
flux-app        the window, the event loop, everything on top
├── flux-renderer   draws what it is handed       → flux-types
├── flux-mux        tabs and panes                → flux-types, flux-terminal, flux-input
├── flux-changes    what git says changed, read into values
├── flux-git        asks git what changed, off the main thread → flux-changes, flux-work
├── flux-work       work off the main thread: the pool, the cancel, the stopwatch
├── flux-terminal   the grid, the PTY, the parsers → flux-types
├── flux-input      the prompt editor, history, completion → flux-types
├── flux-shell      which shell, its history file, its script
├── flux-theme      colors, each a theme file of its own → flux-types
├── flux-config     the config file                  → flux-types, flux-shell, flux-theme
├── flux-cards      the changes column               → flux-types, flux-changes, flux-git
├── flux-keys       chords, actions, the bytes a key sends → flux-types
└── flux-types      colors, numbers, small shared types
flux-rules      these rules; depends on nothing
flux-testlog    for tests: reads what the code under test logged
```

The model (`flux-types`, `flux-shell`, `flux-input`, `flux-terminal`,
`flux-mux`, `flux-changes`, `flux-work`, `flux-git`, `flux-theme`, `flux-config`, `flux-cards`, `flux-keys`) builds and is tested with no window and
no GPU. The renderer knows nothing of panes or shells. Only the app
knows both.

What an accessibility client reads goes through `accesskit` and
`accesskit_winit`, both in `flux-app` alone. One file holds the
adapter, `crates/flux-app/src/app/access.rs`; the tree it sends is
built in `access/text.rs` beside it, from the input box or from
`flux-terminal`'s `screen_text`, which reads the screen with no
colors. Nothing is built until a client asks, and with
`[accessibility] enabled = false` no adapter is made.

## 1. Crate edges

**Rule.** A Flux crate depends on another Flux crate only along an
edge in the table in `edges.rs` (the picture above); `flux-rules`
depends on no package at all.

**Why.** The edges are the design. One new edge (the renderer
reading a pane, the terminal calling the editor) is how layers
melt, and cargo accepts it without a word.

**Checked by** `a_crate_depends_only_on_the_crates_it_may`. It asks
`cargo tree` for each crate's direct dependencies, with every
feature on (so an optional dependency counts) and for every target
system, once for shipped code and build scripts and once with tests.
A crate that is not in the table fails, so a new crate has to be
placed. Two kinds of edge are for tests only: `flux-terminal` uses
`flux-shell` to run a real zsh, and the crates whose tests read
the log (`flux-types`, `flux-shell`, `flux-input`, `flux-terminal`,
`flux-mux`, `flux-git`, `flux-theme`, `flux-config`, `flux-cards`, `flux-keys`, `flux-app`) use `flux-testlog`, which no
crate ships.

**Cannot see.** What a crate does with a dependency it is allowed.
A Flux crate reached through a package from outside (none depends
on Flux today). Features are all on at once; a dependency behind
two features that cannot be on together would still be seen.

## 2. No GUI under the model

**Rule.** Nothing a model crate is built from, direct or not, is a
package whose name starts with `winit`, `wgpu`, `naga`,
`cosmic-text`, `arboard`, `muda`, `softbuffer`, `raw-window-handle`,
`objc2-app-kit`, `objc2-metal`, `accesskit`, `flux-renderer` or
`flux-app`.

**Why.** The model has to run in a test, on a server, or under
another front end. One window package anywhere beneath it ends
that, and it arrives through someone else's `Cargo.toml`.

**Checked by** `no_gui_is_beneath_the_model`: the whole tree
`cargo tree` prints for each model crate, every feature on,
every target system, tests and build scripts counted.

**Cannot see.** A GUI package under a name not on the list. The
list is thirteen names, not a definition of "GUI".

## 3. `wgpu` and `winit`

**Rule.** `wgpu` (and `wgpu_types`, `wgpu_core`, `wgpu_hal`, `naga`,
`raw_window_handle`) is named only under `crates/flux-renderer`;
`winit` only under `crates/flux-renderer` and `crates/flux-app`.
Tests included.

**Why.** One crate talks to the GPU. The app is handed a renderer,
not a device, so the renderer can change how it draws without the
app changing.

**Checked by** `the_gpu_is_named_only_in_the_renderer` and
`the_window_is_named_only_in_the_renderer_and_the_app`: the word,
anywhere in the code of any other crate.

**Cannot see.** A GPU type reached through a name the renderer
exports (`flux_renderer::Something` that is a `wgpu` type
underneath). The crate brought in under another name in a manifest
(`gpu = { package = "wgpu" }`); rule 2 would still see the package
under a model crate, but not under the app.

## 4. The view holds no model, the model no view

**Rule.** The renderer names no model crate. Inside the app, the
model files (`settings.rs` and its folder, `keys.rs`, and
`key_bytes.rs`) name nothing of `wgpu`, `flux_renderer` or `winit`.
The keymap, the bytes a key sends, and the menu plan live in
`flux-keys`. The keymap and the encoder speak Flux's own key names.
The bytes stay outside the action table. The menu plan says which
action is in which menu; the system menu bar stays in the app.
`keys.rs` and `key_bytes.rs` re-export the first two and are still
held here, so they cannot name the window. The operating system's
keys are read in `app/os_input.rs`. Themes have
moved to `flux-theme`, the config file to `flux-config`, and the
changes column to `flux-cards`. Each of those, and `flux-keys`,
ships no window and no GPU, and the rules on `wgpu` and `winit`
already cover them.

**Why.** The files still in the app are to move to a crate of their
own that the renderer does not sit under. Until then they are held
to what that crate will be held to, so the move gets no harder.

**Checked by** `the_renderer_names_no_model_crate` and
`the_model_files_of_the_app_name_no_view`. Tests included.

**Present exceptions.** None. The page, its rows, its controls, the
footer, the overlay panel and the notice tone are values in
`flux-types`. Settings names those. The renderer draws them. The
footer, the sidebar, the settings page, the palette, the
changes columns, the notice, the dialog, the title bar, the
find bar, the history panel, the sidebar card, the input
bars, the completion menu and the panes arrive on `Scene`, and
the renderer draws those from it. The frames round the panes still
arrive by their own calls.
`CursorConfig::look` has left: the app turns the config's word into
the renderer's cursor shape in `app/cursor.rs`, which is not model
code.

**Cannot see.** A view type that reaches a model file through
another module of the app (`crate::something::Alias`), or through
a `use` in a parent module. A file that is model code but not in
one of the named places (`theme_picker.rs` is view code and is not
held to this).

## 5. One door each

For each dangerous thing, the files whose shipped code may do it,
by name, in `doors.rs` and `doors/world.rs`. Anywhere else the
words are a fault. A file on a list that no longer holds any of the
words fails too.

| The thing | Words looked for | Where it may be |
|---|---|---|
| `unsafe` | `unsafe` | `flux-terminal/src/pty.rs` (libc on the PTY), `flux-app/src/app/session.rs` (one `flock`) |
| Starting a program | `process::Command`, `Command::new`, `CommandBuilder`, `process::{`, `process::*`, `process as`, `Command as` | `flux-terminal/src/pty.rs` (the pane's shell, through `portable_pty`), `flux-app/src/platform.rs` (the system's opener), `flux-app/build.rs` (git, at build time), `flux-git/src/ask.rs` (git, for the Changes page) |
| Starting a thread | `thread::spawn`, `thread::Builder`, `thread::scope`, `thread::{`, `thread::*`, `thread as` | `flux-terminal/src/pty.rs`, `flux-app/src/platform.rs`, `flux-work/src/pool.rs` (the pool's workers) |
| The running clock | `Instant::now`, `Instant>::now`, `Instant::elapsed`, `.elapsed()`, `Instant as`, `time as`, `time::*` | `flux-app/src/app.rs` (`App::now`), `flux-work/src/stopwatch.rs` |
| The calendar clock | `SystemTime::now`, `SystemTime>::now`, `SystemTime as` | `flux-input/src/history.rs`, `flux-app/src/app/typing.rs`, `flux-app/src/app/display/history.rs`, `flux-app/src/logging.rs` |
| Writing, moving or removing a file | `fs::write`, `fs::rename`, `fs::copy`, `fs::remove_*`, `fs::create_dir*`, `fs::set_permissions`, `File::create*`, `File::options`, `OpenOptions`, `hard_link`, `symlink`, `set_len`, `UnixListener::bind`, `tempfile`, `fs::{`, `fs::*`, `fs as` | config (`flux-config/src/lib.rs`), themes (`flux-theme/src/lib.rs`, `flux-theme/src/edit.rs`), session (`app/session.rs`), history (`flux-input/src/history.rs`), log (`logging.rs`), shell script (`app/initialize.rs`), Flux's folders (`platform.rs`), pictures (`flux-renderer/src/capture.rs`) |
| Reading the environment | `env::var`, `env::var_os`, `env::vars`, `env::vars_os`, `env::{`, `env::*`, `env as` | `flux-shell` (`lib.rs`, `fish.rs`), `logging.rs`, `app/initialize.rs`, `flux-input/src/autocomplete/listing.rs`, `flux-git/src/ask.rs` (the names alone, to take `GIT_*` off git) |
| Asking where the user's folders are | `dirs::`, `env::home_dir` | `platform.rs`, `flux-shell` (`lib.rs`), `flux-input/src/autocomplete/listing.rs`, and four files of the app that show or open `~` (`app/links.rs`, `app/display/input_bar.rs`, `app/sidebar/card.rs`, `app/sidebar/facts.rs`) |
| Reading the build's environment | `env!(`, `option_env!(` | `logging.rs`, `main.rs`, `menu.rs` (the version and the commit) |
| Waiting on the GPU | `block_on`, `wait_indefinitely`, `PollType::Wait` | `flux-renderer/src/core/gpu.rs`, `core/render_pass.rs` |
| Writing to a PTY | see below | `flux-mux/src/pane.rs` |

**Writing to a PTY.** `Pane`'s `pty` field is private to
`flux-mux`, so from the app the compiler refuses a write: bytes
reach a pane's shell through `Pane::send` and `Pane::reply` and
nothing else. Inside `flux-mux` (and anywhere else, for what it is
worth) a text rule looks for `.write(`, `::write(`, `.write_all(`
or `::write_all(` after the letters `pty` in the same statement,
and allows it in `pane.rs` only. Of those two doors, and
`Pane::send_setup`, the ones that say nothing of the line a block
keeps have one caller each (`.send_setup(` and `.reply(`, or
`::send_setup(` and `::reply(` by path): the
setup line in `app/initialize.rs`, the terminal's answers in
`app/terminal_events.rs`, and `Pane`'s own writes; the user's bytes
go through `send`, `paste` or `submit`.

**Making a program.** No code of Flux's, tests included, gives a
file an execute bit in its own process (`doors/programs.rs`): a call
of `from_mode(`, `set_mode(`, `.mode(` or `::mode(` whose number has
one, or whose mode is not a number the rule can read, is a fault. A
test that wrote a program and ran it failed on Linux, now and then,
with "Text file busy": a child another test started while the file
was open for writing still had it open. A test writes a program with
`write_program` (`flux-git/src/tests/repo.rs`), from a child
that has ended when it returns. Two lines are let be by name, for
files nothing runs: a mode git reads (`flux-git/src/tests/diff_real.rs`)
and a folder's (`app/menu_detail.rs`).

**Why.** Each of these is where a program hurts itself or its user:
memory, other processes, races, time that tests cannot move, the
user's files, the user's environment, bytes typed into a shell, a
frozen window. With one door, a review of that door is a review of
the thing, and a test can stand in front of it.

**Checked by** one test for each row (`unsafe_is_in_two_files`,
`a_program_is_started_in_four_files`, …,
`a_pty_is_written_to_only_by_its_pane`,
`no_program_is_made_in_flux_s_own_process`). Shipped code only, but
for `wgpu`, `winit` and making a program: tests may write scratch
files and read the clock.

**Cannot see.**
- A guarded module handed on under another name by another
  module of the crate: `pub use std::fs as disk;` is found where it
  is written, but once that line is let be (or sits in a file on
  the list) `crate::disk::write` anywhere else is not.
- A type alias of anything but `Command` (`type Clock = Instant;`
  then `Clock::now()`), and a clock, a file or a thread reached
  through a trait object or a generic.
- A file written through someone else's package: `toml_edit`,
  `flexi_logger` (which writes the log file itself), `arboard`.
  A file written by a program Flux starts.
- A thread started by a package (`portable_pty`, `winit`, `wgpu`).
- Inside `flux-mux`, a PTY held under a name without `pty` in it.
- A program made with an execute bit it had already: `fs::copy` of
  a program, a file written over one, or a mode copied from another
  file's metadata.
- Inside a file on a list, how much it does: the list says which
  files, the review says what. The lists are by file, not by
  function.

## 6. One place acts on an `Action`

**Rule.** In the app's shipped code, every place that names a
variant of `Action` (`Action::Copy`) or of `Area` (`Area::Tabs`)
either reads it or builds it.

- *Reading* (a `match` arm, `==`, `!=`, `if let`, `let … else`,
  `matches!`) is for twelve functions, named with their file and
  with the enum or enums each may read.
  - `Area`, in two. `run_action` in `app/keyboard.rs`, which
    matches on nothing but the category (`action.area()`) and hands
    each category its own: a variant of `Action` read there is a
    fault. And `on_surface` in `app/surface/keys.rs`, which may read
    both.
  - `Action`, in eleven. In `app/keyboard.rs`, the seven `run_action`
    hands the categories to, one for each category of the
    `actions!` table (`run_tab_action`, `run_group_action`,
    `run_pane_action`, `run_block_action`, `run_edit_action`,
    `run_scroll_action` and `run_view_action`), and `undo_or_redo`
    (handed its two actions by `run_edit_action`). Then `on_settings`
    in `app/settings.rs` (whether the action has anything to act
    on), `results` in `palette.rs` (leaves the palette out of its
    own list), and `on_surface` in `app/surface/keys.rs` (whether
    the action has anything to act on with a surface in focus: one
    match on the category, naming each action of the categories that
    act on panes, blocks and the prompt). A variant of `Area` read
    in any of them but `on_surface` is a fault.
- A category's own `Action`, which the `actions!` table writes for
  each category (`tabs::Action::NewTab`), is read and built as
  `Action` is: the rule reads `Action::` after any path. `Area`, an
  action as its category's own (`Area::Tabs(own)`), is read and
  built by the same rule, with `run_action` its only reader.
- *Building* (any other naming: an argument, a table entry) is for
  the places that hand an action on: `cheat_sheet` in `palette.rs`
  and `pressed` in `settings/control.rs`. The menu plan builds its
  items in `flux-keys` and hands each one on. It does not run them.
  This rule does not read that crate.
- Either enum under another name is refused everywhere: `Action
  as`, `Action::*`, `Action::{`, a `type` that names it (`type A =
  Action;`, an associated type too), and one of its variants under
  another name (`use …::Action::Copy as C`, refused even where it
  may be built); and the same for `Area`. The menu plan's
  `use Entry::Action as Do` lines moved with it. That is the menu's
  own `Entry::Action`, which shares the word.

**Why.** A key, a menu item and the palette must do the same thing
for the same action. They do when there is one function that does
it. A second place that reads an action and calls a handler is a
second answer to "what does this action do". `run_action` is cut
by category so that a new action is one arm in one function: the
category's own `Action` gains a variant, and the compiler asks the
function of that category, and no other, for its arm.

**Checked by** `one_place_acts_on_an_action` (`actions.rs`).

**By convention, not checked.** The enum's own methods in `keys.rs`
(`impl Action`) say `Self::Variant`, which the rule does not read.
They are to answer questions only: return a value from a `matches!`
or from a `match` to a literal (`is_global`, `toggles_overlay`,
`info`), never call into the app. A method there that acted would
get past this rule. `area` and the `From` that turns a category's
own `Action` back into an `Action` are such methods, written by the
`actions!` macro: it names each variant as `$variant`, which the
rule does not read.

**Cannot see.**
- An action read through a method (`action.is_global()` followed by
  a handler call is a decision made outside `run_action`; the
  router in `keyboard.rs` does this on purpose).
- A handler called directly with no action in sight
  (`self.toggle_palette()` from a mouse click).
- An action's category compared outside `run_action` through its
  info (`action.info().category == Category::Tabs`): `Category` is
  not read, as it is only the group an action is listed under.
- A category's own action already in hand, passed to one of the seven
  category functions by a second caller. They are private to
  `app/keyboard.rs` and the modules under it, so that caller would
  be there.
- An action held in a variable and compared with another variable.
- A variant named inside the braces of a pattern
  (`let Tool { run: Action::Copy } = x`): read as built, since the
  statement is cut at the brace.
- A variant brought in under its own name in a function that may
  build (`use crate::keys::Area::Tabs;` inside `cheat_sheet`), then
  matched bare (`Tabs(own) =>`): the `use` reads as a build, and a
  bare variant is not read. In any other place the `use` is itself
  a fault.
- `Self::Tabs` in a method of either enum written outside `keys.rs`
  (`impl Area { … }` in another module): the rule does not read
  `Self::` anywhere (see "By convention").

## 7. Our own enums get no catch-all

**Rule.** A shipped `match` on one of Flux's own enums has no arm
that takes "everything else" without looking at it: `_`, `_name`,
`_ if …`, `A | _`, `x @ _`, or a name its body never uses.

**Why.** Add a variant and the compiler lists every match that
must decide about it, unless a catch-all has already decided. This
is the cheapest review Rust offers and a catch-all turns it off.

**Checked by** `a_match_on_our_own_enum_has_no_catch_all`. Every
`enum Name` in the workspace is collected (the one the `actions!`
macro writes too). A match is held to the rule when at least one
arm is `Name::Variant` of one of those enums (or `Self::Variant`
inside an `impl` of one), and every other arm is such a variant, a
rest, or a plain name. `&`, `&mut`, `ref` and `mut` in front are
read past. A named rest that the body uses (`other => f(other)`) is
let be: someone chose to hand the rest on.

**Present exceptions** (in `matching.rs`, each one match in one
function): `title` in `menu.rs` matches four actions and shows the
rest by their plain label; `on_settings` in `app/settings.rs` names
the global actions that need a pane and lets every other global
action run.

**Cannot see.** No types are known, so:
- a match whose arms are all names and rests (nothing says which
  enum it is on);
- an enum reached by another name (`use Kind as K`, variants
  brought in with `use Kind::*`, a type alias);
- a match that mixes in `Some(…)`, a tuple, a number or another
  crate's enum (`match (a, b)`, `match opt`): left alone whole;
- `if let` and `matches!`, which are catch-alls by nature;
- `Self::NAME` in an `impl` of one of our enums that is an
  associated constant, not a variant: read as a variant;
- an enum of someone else's with the same name as one of ours:
  held to the rule wrongly (none today).

## Swallowed errors

**Rule.** Shipped code does not drop an error it has in hand. What
is refused:

a. **A closure handed the error** by `unwrap_or_else`, `or_else`,
   `map_err`, `ok_or_else` or `map_or_else`, when it names the
   error `_` or `_name`, or names it and never uses the name, and
   logs nothing. And `drop` handed to one of them
   (`.map_err(drop)`).
b. **An arm or an `if let` that takes any error**: `Err(_)`,
   `Err(..)`, `Err(_name)` or `Err(name)` in a `match` arm or an
   `if let`, when the body neither uses the name nor logs. And, in
   a `match` with an `Ok(…)` arm and no `Err(…)` arm, a `_` or
   `_name` arm that logs nothing (the rest is the error).
c. **A send on a channel whose result is thrown away**, wherever
   in its statement the `.send(` or `.try_send(` is: handed to
   `drop(…)`; bound to `_`, `_name` or `_: T`; or followed by
   `.ok()`, `.unwrap_or(())`, `.unwrap_or_default()`, `.is_err();`
   or `.is_err() {}`.

"Uses" means the name appears in the body (or the arm's guard), or
between braces in a string there (`"{e}"`). `drop(e)` and
`let _ = e;` are not a use. "Logs" means a `log::` macro at any
level, `trace!` and `debug!` included, or a bare `warn!`, `error!`,
`info!`, `debug!` or `trace!` in a file whose `use log::…` brings
that macro in.

**Why.** A dropped error is a wrong value passed on with nothing in
the log to say where it came from. The fix is one of two: log what
was expected and what came, or return the error.

**Checked by** `no_closure_drops_the_error_it_is_handed`,
`no_err_arm_drops_its_error` and `no_send_is_thrown_away`
(`swallowed.rs`, `swallowed/sends.rs`).

**Present exceptions** (in `swallowed.rs`, each one line): the
settings page shows a theme's name when the theme cannot be loaded
(the failure was said when it was loaded, and the page is rebuilt
often); `strip_prefix` in the sidebar card (a folder not under home
is the question asked, not a failure); the control byte of a chord
in `app/input.rs` (a character that is not one byte has none and is
typed as it is).

**Cannot see.**
- An error dropped in any other shape; the commonest are counted
  below (`.ok()`, `if let Ok` with no `else`, `let Ok … else`,
  `unwrap_or_default`, `.unwrap_or(x)`, `.map_or(x, …)`,
  `let _name = …`). Also `?` into a function whose caller drops
  it, `.is_ok()` as a condition, `while let Ok`, `.or(…)` and
  `.or_else(…)` with a closure that takes nothing.
- Whether a log line says anything useful, and a quiet level that
  is switched off in normal use (`trace!` counts).
- A name "used" only to be thrown away some other way
  (`std::mem::forget(e)`, `e;`; `let _unused = e;` is counted
  below, and there are none).
- A closure with a typed or destructured argument
  (`|(a, b)|`), and a named function handed in place of a closure
  (`.map_err(ignore)`): only `drop` is known.
- A helper that logs for the arm: the rule still wants the name
  used or a log in sight.
- An arm that picks out one error (`Err(Kind::NotFound) => …`) is
  let be: it looked.
- A send on something whose method is not called `send` or
  `try_send`, a result carried in a variable and dropped later, and
  `Pane::send` (which returns a `bool`; binding that to `_` is
  flagged all the same, since it too says the write failed).

## Counts that only go down

Some shapes are often right and sometimes a swallowed error, and
only a reader can tell. They are counted in shipped code, and the
numbers are in `crates/flux-rules/src/limits.rs`:

| Shape | Name in `limits.rs` |
|---|---|
| `.ok()`, and `Result::ok` (as in `filter_map(Result::ok)`) | `OK_CALLS` |
| `if let Ok(…) = …` with no `else` | `IF_LET_OK_NO_ELSE` |
| `let Ok(…) = … else { … }` whose `else` logs nothing | `LET_OK_ELSE_NO_LOG` |
| `unwrap_or_default()`, and `unwrap_or_else(Default::default)` | `UNWRAP_OR_DEFAULTS` |
| `_ => {}`, `_ => ()`, and the same with `_name` | `EMPTY_CATCH_ALLS` |
| `.unwrap_or(…)`, and `Option::unwrap_or` or `Result::unwrap_or` by path | `UNWRAP_ORS` |
| `.map_or(…)` and `.map_or_else(…)`, and either by path | `MAP_ORS` |
| `let _name = …` and `let _name: T = …` (a name, not the bare `_`) | `UNDERSCORE_NAMED_LETS` |

A call is counted with its types written out too
(`.unwrap_or::<u8>(0)`), and a binding under a raw name
(`let r#_x = …`). The last three are not only about errors: `unwrap_or` and `map_or`
are as often called on an `Option`, where a `None` may be the usual
case. They are counted because a should-not-happen `None` given a
value in passing looks the same. `UNDERSCORE_NAMED_LETS` is 0: a
value bound to `_name` is one the lints would have asked about had
it been bound to `_` (`let_underscore_must_use`). A guard that must
be held to the end of a block is the fair use; the first one raises
the number and says why.

**Rule.** Each count equals its number. One more fails. One fewer
fails too, until the number is lowered in the same change, so a
gain is kept. Raising a number is a loosening, and the tripwire
makes the change say so in `loosened.md`.

**Checked by** the eight tests in `counts.rs`. A failure lists the
count for each file.

**Cannot see.** Which of the counted places are wrong. One fixed
and another added in the same change (the count is the same).
`.ok()` on something that is not a `Result`, and whether an
`unwrap_or` is on a `Result` or an `Option`. A fallback under
another name (`.unwrap_or_else(|| x)` with a closure that takes
nothing, `.or(Some(x))`, `.then(…)`, `if let Some(…) = … else { x }`,
a `match` with a `None => x` arm). A binding in a pattern
(`let (_a, b) = …`, `let Some(_x) = … else`), a closure's or a
function's `_name` argument, and a value bound to a plain name and
never read where the compiler does not warn. An empty catch-all
written `_ => {\n // why\n}` is counted (the comment is blanked),
but `_ => { () }` or `_ => return` is not.

## Global state

**Rule.** Shipped code holds no `static` that can change, but for
those `globals.rs` names, each with its reason. Their number is
`GLOBAL_STATE` in `limits.rs`, held from above and from below like
the counts. The list is in `globals.rs`; this table is a copy of it
that nothing checks:

| Static | File | Why it is one |
|---|---|---|
| `NO_FONT_SAID` | `flux-renderer/src/atlas/ui_text.rs` | a missing UI font is logged once, not at every glyph |
| `NO_ICON_SAID` | `flux-renderer/src/atlas/ui_text.rs` | a missing icon font is logged once |
| `CRASH_DIR` | `flux-app/src/logging.rs` | the panic hook is handed nothing; where crash reports go is set once at start |
| `UNREADABLE` (thread-local) | `flux-app/src/app/sidebar/facts.rs` | a git file that cannot be read is logged once, not at every draw |

A `static` is state when its spelling says it can change: it is
`static mut`; or it stands inside `thread_local!`; or its type
names, anywhere in it,
`OnceLock`, `LazyLock`, `OnceCell`, `LazyCell`, `Once`, `Mutex`,
`RwLock`, `Condvar`, `RefCell`, `Cell`, `UnsafeCell`,
`SyncUnsafeCell` or a word that starts `Atomic`. Any other `static`
is a constant with an address and is let be, inside a function or
outside one: `static BLANK: CellData` in `flux-types` is the blank
cell that `TerminalGrid::get` hands out by reference. "Shipped" is as for
the other rules, less `flux-testlog`, which only tests link.

**Why.** A static that changes is an argument no signature shows.
Two tests in one process share it, a second window would share it,
and what a function does comes to depend on what ran before. Most
of those listed are "say it once" flags, which is the mild kind;
the rule is there so that the next one is a decision and not a
habit.

**Checked by** `global_state_is_named_and_only_goes_down`
(`globals.rs`). A static that is state and not on the list fails; a
name on the list with no such static fails; and the number must
equal `GLOBAL_STATE`. So a new one takes a line on the list and a
raised number, and the tripwire makes the change say both in
`loosened.md`.

**Cannot see.**
- State behind a type whose name is none of those words: a type
  alias (`type Flag = AtomicBool;`), a type brought in under
  another name (`use std::sync::Mutex as Lock;`), or a struct of
  Flux's own with a `Mutex` inside it. Only the type as written is read, not the
  value it starts with.
- A static declared in an `extern` block that is not `static mut`
  (`static environ: *const u8;`): it is another program's state,
  and its type says nothing of that. Flux has none.
- A static a macro writes (`lazy_static!`, which Flux does not
  use), and one in another package: the logger
  `flexi_logger` sets for the `log` macros, started once in
  `logging.rs`, is global state this rule does not count.
- State that is global without a `static`: a leaked `Box`, the
  environment, the working directory, a file.
- A `const` with a cell inside it (each use is a fresh copy, so it
  is not state, and clippy refuses it).
- Whether a `static` that only tests build should be there: test
  code is not read.
- What a listed static is used for. The list says which; a review
  says how.

## No copied code

**Rule.** The same run of code is not in two places. Copies are
counted in lines, shipped code and tests apart, and the two numbers
are at the top of `scripts/duplicates.sh` (`shipped_limit`, which
is 0, and `tests_limit`). Each count equals its number: one more
copied line fails, and one fewer fails too, until the number is
lowered in the same change. Raising a number is a change to a gate
file, and `loosened.md` must say so.

**Why.** A fix made to one copy is not made to the other. Flux had
five copies of the helper its tests read the log with (now one
crate, `flux-testlog`) and the same fifteen-field `Pane` written
out in three places.

**Checked by** `scripts/duplicates.sh`, a step of the full gate. It
runs [jscpd](https://github.com/kucherenko/jscpd) at a pinned
version over every `.rs` file under `crates/`. A copy is 50 tokens
or more over 6 lines or more, the same token for token; comments
are not compared, so a copy under a reworded comment is still one.
A copy counts as tests when either of its places is test code (a
crate's `tests` or `examples` folder, a module under
`#[cfg(test)]`); otherwise as shipped. jscpd is fetched with `npx`, so the step needs Node and
the network: with `FLUX_OFFLINE=1` it says copied code was not
checked, and passes.

**Let be.** Two things that read alike today and are not one thing
are named in the script's `excepted` list by their two places, with
the reason; an entry that fits no copy fails. There is one: the
loop that undoes `\n` and `\\` in fish's history file
(`flux-shell`) and in Flux's own (`flux-input`). They are two
files' formats, each free to change, in two crates with no edge
between them.

**Cannot see.** jscpd compares tokens, not meaning. Two functions
that do the same work under different names pass, and so does a
copy with one variable renamed part-way through, which cuts it
into pieces too small to count. A copy under 50 tokens or 6 lines
passes. One copy taken out and another of the same length put in
leaves the count as it was. The numbers for tests hold today's
repeats of set-up (each 7 to 10 lines): the rule stops more, and
does not say those are right.

## What is drawn does not change unseen

**Rule.** A change leaves every scene picture as it was, to the
byte, or names each scene it changes, with the reason, in
`crates/flux-renderer/tests/scenes/changed.md`.

**Why.** Drawing code is mostly numbers, and a wrong number still
compiles and still draws something. A refactor that moves a row by
one pixel is found by eye, weeks later, or never. The scenes
(`crates/flux-renderer/tests/scenes.rs`: 278 states of the
renderer's screens, each on five screens) turn that into a list of
files that differ. It is also why the mutation tests leave drawing
code out: the pictures hold it.

**Checked by** `scripts/scenes.sh`, a step of the full gate on a Mac
with `FLUX_REQUIRE_GPU=1`, which CI's macOS job is. It is a script
and not a test in `flux-rules`, since it builds the renderer twice.
It checks out the commit the change started from, renders the scenes
from that commit and from the tree on the same machine, and compares
the files by SHA-256. No picture is stored and nothing is "close
enough": the pictures are the same from run to run on one machine,
and on one machine only. A scene that differs fails unless a line
added by this change names it (`- find-*@*.png: the stripe is 3 px
wide`). A new line that names no scene that differs fails, and so
does an old line edited or removed. A scene on one side only is
listed and passes. When it fails, the tree's pictures of the failing
scenes are kept, and CI uploads them.

Nothing is drawn when nothing a picture is made from differs from
the base. The script takes that to be, and prints with
`scripts/scenes.sh --inputs`: the workspace crates `flux-renderer`
is built and tested from, whole (asked of `cargo tree`; today itself
and `flux-types`); every file outside them that their code embeds
with `include_str!`, `include_bytes!` and the like (today the shader
and the icon font under `resources/`), found by reading the code;
`Cargo.lock`, the top `Cargo.toml`, `rust-toolchain.toml` and the
script. The step then says which paths it compared and passes. This
rests on one claim: the same sources, embedded files, lock file and
compiler draw the same pictures. `FLUX_SCENES_ALWAYS=1` draws them
whatever changed.

Two things stand behind the skip. The rule
`what_the_renderer_embeds_is_compared_before_a_picture_is_skipped`
(`crates/flux-rules/src/embedded.rs`) finds the embedded files its
own way and fails if one is not on the script's list, or is named by
anything but one plain string. And once a week CI draws everything
against the tree of eight days ago (`scripts/scenes.sh --report`,
in `.github/workflows/mutants.yml`). That run covers many changes at
once, so it fails on one thing only, a scene that differs and that
no line added since names; a line that names nothing that differs
any more (a picture changed and changed back) is printed as a note.

A line cannot excuse everything: one with no plain character of a
scene's name before the `@`, or one that matches every scene, is
refused.

**Cannot see.**
- A draw path no scene uses: a state of a screen that is not on the
  list in `scenes.rs`, text in a font other than Menlo and the
  system's, and whatever the app draws by calling the renderer in an
  order no scene does.
- Other platforms. The comparison runs on macOS, on Metal. What
  Linux draws, or another GPU, is not compared anywhere.
- The real window. Scenes are drawn off screen by the renderer
  alone: no surface, no resize, no move between screens, no app.
- A change that reaches both sides alike. Both are drawn by today's
  system, driver and fonts, so a new macOS that moves every glyph
  shows nothing here.
- A picture changed by something outside the paths above is not
  drawn by the gate: a file read when the test runs and not
  embedded, a file a build script reads, a file embedded by a macro
  of another name. The weekly run draws it, up to a week late and
  without saying which change did it.
- Whether a change that was named is right. The line says someone
  meant it; only an eye on the picture says it is good.
- Anything at all where the step does not run: Linux, and a Mac
  where `FLUX_REQUIRE_GPU` is not `1`. The gate says in one line
  that the scenes were not compared. A base from before the scenes
  test existed is said and passed.

## What the rules cannot see, all of them

- **Macros.** Code a macro writes is not read: a `macro_rules!`
  that expands to `std::fs::write`, a `use … as` written inside a
  macro's body, anything a proc macro or a derive produces. The
  body of a `macro_rules!` is read as text and mostly does not look
  like what the rules look for.
- **Names.** The rules know the aliases listed under each
  (`fs as`, `Instant as`, `Action as`, …). Any other renaming, a
  type alias, or a re-export through another module, is not the
  word the rule looks for.
- **Types and values.** Nothing knows what type a value has, or
  follows a value from one function or file to another. Rules 6
  and 7 and the swallowed-error rules work from how the code is
  spelled at one place.
- **`match` reading.** Arms are cut at `=>` and at commas outside
  brackets. A closure with two arguments as a whole arm body
  (`X => |a, b| …`), or a match on a bare block
  (`match unsafe { … } { … }`), is read wrongly and its arms may
  be missed. So may a function whose signature holds a brace
  (`fn a<const N: usize = { 1 }>()`), for the exceptions that name
  a function.
- **Test code.** Rules 5 (but for `wgpu`, `winit` and making a
  program), 6, 7, the swallowed-error rules, the
  counts and the rule on global state read shipped code only. What is shipped is told by
  `#[cfg(test)]`, `#[test]` and cargo's `tests` and `examples`
  folders.

A real parser (`syn`, as a dev-only dependency of `flux-rules`)
would close the names within one file, the `match` reading, and
the spelling gaps of rules 6 and 7 and the swallowed-error rules.
It would not give types or follow values between files; that is
the compiler's work (private fields, as for the PTY) or a lint's.
It waits on the owner's yes.
