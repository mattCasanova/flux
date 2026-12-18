# Flux — 1.21 gigawatts of terminal

> Where we're going, we don't need Electron.

Flux is a GPU-accelerated terminal emulator written in Rust with the
Warp-style workflow — command blocks, a real input editor, tabs and
splits, a sidebar that knows what each tab is doing — and none of the
Warp-style strings attached. **No telemetry. No account. No cloud.**
Everything runs and stays on your machine.

## Install

One line, no Rust toolchain needed. Detects macOS or Linux, Apple
Silicon/arm64 or x86_64, and installs the latest release into
`~/.local/bin`:

```sh
curl -fsSL https://raw.githubusercontent.com/mattCasanova/flux/master/install.sh | sh
```

Then run `flux`. Releases live on the
[Releases page](https://github.com/mattCasanova/flux/releases) with
checksums. Prefer building from source? `cargo install --git
https://github.com/mattCasanova/flux flux-app` (Rust stable).

> **Early days.** Flux is pre-1.0 and its author dogfoods it daily on
> macOS. Linux builds ship and pass CI but have had little desktop time
> yet (Omarchy/Hyprland is the first target). Expect rough edges; bug
> reports are very welcome (see below).

## What it does today (v0.4)

- **Blocks.** Every command is a unit: your own prompt becomes the
  block header, failures are marked red with the exit code, durations
  show on the header, a sticky header pins the command while its
  output scrolls. Click a block to select it, `Cmd+Shift+↑/↓` to walk
  blocks, `Cmd+C` to copy one, `Cmd+Shift+C` to copy the last output,
  `Cmd+R` (or double-click a header) to put the line a block ran back
  in the input box. Blocks survive `clear`, resizes, and splits.
- **Input editor.** Multi-line editing (`Shift+Enter`), history recall,
  path autocomplete (`Tab`), undo/redo. The shell's own prompt is hidden
  while you type — the input box *is* the prompt — and reappears as the
  block header once the command runs.
- **History you can see.** Up at the prompt opens a list above the
  input box: the commands you ran, each with when, the one you are
  on lit. Up and Down move, Enter runs it, Esc puts back what you
  were typing; a click on a row takes it. `Ctrl+R` searches: type a
  few words, in any order, and the list narrows to commands that
  hold them. As you type, the rest of the newest command that starts
  with what you typed shows dim after the cursor: Right or End takes
  it, Alt+Right takes its next word. The history is your shell's own
  (its history file is read, never written), with what you ran in
  Flux, shared by every pane. A command typed with a space before it
  is not kept.
- **A completion menu that says what things are.** `Tab` lists the
  folders and files that fit, each with an icon and its kind; a card
  beside the list gives the path, the size or how many items, when
  it last changed, and its permissions. Enter or a click fills the
  name in. A long list scrolls, under the arrows, `Tab` and the
  wheel. Names that start with a dot come last; `[completion]
  show_hidden = false` leaves them out until you type the dot.
- **An interface font of its own.** Flux's own screens (sidebar,
  settings, menus, panels) are set apart from the terminal's text:
  `[ui] font_size` (or Settings) grows and shrinks all of them
  together, and `[ui] font_family` names the font.
- **A colored command line.** As you type, a command your shell can
  run turns green and one it cannot turns red; options, strings and
  variables get their own colors, and a word that names a file or
  folder that exists is underlined. Aliases and functions count: the
  zsh integration tells Flux what the shell can run (names only).
  With bash and fish nothing is called missing. `[input] color =
  false` turns it off.
- **A sidebar you can size by hand.** Drag its right edge; the width
  is saved to `[sidebar] width` when you let go.
- **Tabs and splits.** `Cmd+T` tabs, `Cmd+Enter` / `Cmd+Shift+Enter` splits,
  each pane a self-contained terminal with its own input box. A new
  tab or split opens in the folder of the pane you were in. Drag the
  gap between two panes to resize them; the split is kept with the
  session.
- **The pane in focus** has a border all the way round, in the
  theme's `pane_accent`. The cursor is a block or an underline and
  can blink (`[cursor] style`, `blink`, or Settings); the lines and
  `❯` of the input box have theme colors of their own (`input_rule`,
  `input_prompt`).
- **Themes.** A theme is a file of colors and nothing else, so
  changing it never changes how Flux behaves. Thirty-five are built
  in: Tokyo Night (Storm, Night, Day, and Neon: Storm with purple
  text and hot pink accents), Catppuccin (Mocha, Macchiato, Frappé,
  Latte), Gruvbox Dark, Nord, Dracula, Rosé Pine, Everforest Dark,
  Kanagawa, Solarized (Dark and Light), One Dark, Ayu Mirage,
  Command Prompt (Windows Terminal's Campbell colors), and Flux's
  own: Harbor (a calm blue), Lagoon (an ocean green), Outatime (the
  1980s), Miami and Miami Sunset, Hoverboard and Hoverboard Bright,
  DeLorean, DS9 (with DS9 LCARS and DS9 Terok Nor), Mako, Grand
  Line, Bebop, Matrix and PowerShell. The others take their colors,
  chrome included, from the projects they are named for; Command
  Prompt takes only its sixteen colors, background and text from
  Campbell, and its chrome is Flux's. Where Flux changed a color so
  that it can be seen, the theme's file says which. Pick one with
  `Cmd+Shift+K` (or "Change theme" in the command palette):
  each theme shows in the live window as you move through the list.
  Enter keeps it and writes `[theme] name` in your config, comments
  untouched; Esc puts the old one back. To make your own, put
  `<name>.toml` in `~/.config/flux/themes/`, with a name no built-in
  theme has: a built-in name always means the built-in theme, and a
  file of that name (`miami.toml`) is not used. Only `background`
  and `foreground` are required, and
  [`resources/themes/tokyo-night-storm.toml`](resources/themes/tokyo-night-storm.toml)
  sets and explains every key. Save the config, or your own theme
  file, and the open window changes within a second: old output, the
  sidebar and menus included. A mistake in a theme file is named on
  screen and the rest of the file still applies. Bold text takes the
  bright color, as iTerm's does (`[theme] bold_is_bright = false`
  turns that off).
- **Settings screen.** `Cmd+,` opens Settings as a tab: text size,
  font, padding, sidebar, session, and every color of the theme with
  a swatch and an editable hex code. Each change shows at once and is
  written to your config with its comments kept. A built-in theme is
  never changed: the first color you edit makes a copy
  (`<name>-custom`) and edits that. Editing `config.toml` by hand
  works as before (`Cmd+Shift+,` opens it), and on save the same
  settings apply to the open window; the few that cannot (window
  size, key bindings) wait for the next launch, and Flux says so. A
  value Flux cannot draw with, such as a text size of 0, is refused
  and named on screen.
- **Menu bar** (macOS). Every action is in the menus, each with its
  current key.
- **Session restore.** The next launch brings back your tabs and
  splits, each shell in the folder it was in, after a quit and after
  a crash alike (the layout is saved within a second of any change). Shells start
  fresh; scrollback and running programs are not kept. Closing the
  last tab ends the session. With two copies of Flux running, the
  first keeps the session and the second says it keeps none.
  `[session] restore = false` turns it off.
- **Sidebar.** Tabs as a left panel showing the current folder, git
  branch, and the program in front (`claude · main`). A dot per tab
  says what is going on: filled green while something works, hollow
  when it has gone quiet and is waiting for you, blue when a command
  finished while you were elsewhere, red if it failed, yellow for a
  bell, purple when a program has stopped to ask you something. A
  working tab also has a thin bar along its entry: a piece that
  slides across, or, when the program says how far along it is, a
  bar filled that far. A
  program can say what it is doing itself: Flux speaks the Program
  Status Protocol (OSC 7501), which Claude Code uses, so its tab
  shows working, finished and "needs you" (a permission, a question)
  with no setup. Programs that say nothing are guessed at as before.
  While a program runs, a title it sets (an agent's session name)
  leads its entry. Hover an entry for a card with the folder in
  full, the branch, the last command and how it went. Hover a tab
  for its close button. Double-click a tab's row to name the tab,
  or the open group's row to name the group (Rename tab and Rename
  group in the Shell menu and the palette do the same; they have no
  key until you bind one under `[keys]`). You type in the row: Enter
  keeps the name, Esc drops it, and an empty name gives back the
  default. A tab's name leads its entry and the window title, with
  the program's title under it, and comes back at the next launch. A
  Flux from before names cannot read a session with a tab's name in
  it: it sets the file aside as `last.toml.bad` and starts fresh. The
  plus at the top of the panel opens a menu of two rows, New tab and
  New group, each beside its key
  (`Cmd+T`, `Cmd+Shift+T`). `Cmd+B` toggles the panel;
  `Cmd+Shift+B` shrinks it to a rail of icons that opens over the
  panes while the pointer is on it (`[sidebar] animate = false` for
  no motion).
- **Shortcut sheet and command palette.** `Cmd+/` lists every action
  with its current key; `Cmd+Shift+P` runs any of them by name.
- **Links.** URLs in output are underlined; Cmd+click opens one in
  your browser. Cmd+click on a path that exists opens the file in
  your text editor (`src/main.rs:42` works: the line is left off) or
  shows the folder in Finder. Links a program marks itself (OSC 8)
  work the same way, and Flux says where a link leads before it
  goes there, host first. Only web, mail and file links are opened;
  a link that reads as one site and leads to another is refused; a
  file is only ever given to the text editor and a folder only ever
  shown, so nothing output names can be run by a click. Underlined
  text (SGR 4) is drawn underlined.
- **Keys reach programs as pressed.** Shift+Tab, Ctrl+arrows and
  function keys are sent with their modifiers, and Flux speaks the
  Kitty keyboard protocol for programs that ask for it: Shift+Enter
  is a new line in Claude Code, Ctrl+I is not Tab in Neovim. (Option
  types its characters, as on any Mac; it is not sent as Alt.)
- **Programs can copy, never paste.** A program in a pane may put
  text on the clipboard (OSC 52), which is how vim and tmux copy
  from the far side of ssh. Each write is noted in the log by its
  size, never its text, and one over 1 MiB is refused. A program
  that writes over and over is held to one write every tenth of a
  second for its pane; the last one is always kept.
  `[terminal] osc52_write = false` (or the switch on the settings
  page) refuses them all. A program that asks to read the clipboard
  is always refused.
- **Drop a file, paste a copied one.** A file dragged from the
  Finder onto the window puts its path where you would type: into
  the input box at the cursor, written as the shell reads it back
  (a quote you opened is closed after it, unless you closed it
  already), or to a running program such as Claude Code as a paste.
  `Cmd+V` with files copied in the Finder pastes their paths the
  same way. A name with a line break or another control character in
  it is refused, and said; so is any name but a plain one after a
  backtick or `$'`, which the box does not read through. A picture
  copied alone is not pasted: `Cmd+V` says that `Ctrl+V` pastes it
  into a program that takes pictures, as Claude Code does.
- **Find in scrollback** (`Cmd+F`), mouse selection across scrollback,
  a scrollbar while scrolled, full-screen programs (vim, less, htop,
  Claude Code) with mouse forwarding.
- **Shell integration** installed invisibly for zsh (nothing typed,
  nothing echoed); bash and fish get a visible fallback for now. Any
  other shell `SHELL` names (dash, nu, ksh) is run as a plain
  terminal: no input box, no blocks, every key straight to the
  shell. With `SHELL` unset or naming nothing that is there, Flux
  runs `/bin/zsh`, or `/bin/sh` where there is no zsh.
  On macOS every shell is a login shell, as in Terminal.app and
  iTerm2, so zsh reads `~/.zprofile` (where Homebrew sets the
  `PATH`) and bash reads `~/.bash_profile`; on Linux it is not, as
  in GNOME Terminal. `[shell] login` (`"auto"`, `true` or `false`)
  says otherwise.
- **Everything themed from one file** — the terminal palette and every
  chrome color (sidebar, input box, titlebar, popups, tints), plus every
  keyboard shortcut, in `~/.config/flux/config.toml`.
- **Accessibility clients** (macOS): Flux tells them the text you
  type into, as Terminal.app does. At a prompt that is the input
  box; while a program has the keys, the text on screen; the caret
  in both. A dictation app reads it to see that its text landed.
  macOS asks you before any app may read it, Flux reads nothing
  until one asks, and it does nothing a client asks of it.
  `[accessibility] enabled = false` offers it to none, from the
  next launch.

## Shortcuts (macOS defaults; all rebindable under `[keys]`)

| | |
|---|---|
| `Cmd+T` / `Cmd+[` `Cmd+]` | new tab / cycle the tabs of the group in front |
| `Cmd+1–9` | jump to a group; with one group, to a tab |
| `Cmd+Shift+T` / `Cmd+Shift+[` `Cmd+Shift+]` | new group / cycle groups |
| `Cmd+Alt+↑` / `Cmd+Alt+↓` | move the tab up / down the list: past its neighbour, or from its group's edge into the group beside it |
| `Cmd+Enter` / `Cmd+Shift+Enter` | split right / down |
| `Cmd+arrows` | move between panes |
| `Cmd+W` / `Cmd+Shift+W` | close the pane (or the tab, if it is the last pane) / close the whole tab |
| `Cmd+Q` | quit; asks first while a command is running in any pane (`[window] confirm_quit`) |
| `Cmd+Shift+M` | zoom: show the focused pane alone, the others keep running; again to restore |
| `Cmd+Shift+D` | show changes: the changes column opens at the tab's right edge with the focus; again from a shell to focus it, again to close it |
| `Cmd+B` / `Cmd+Shift+B` | toggle sidebar / shrink it to icons |
| `Cmd+=` / `Cmd+-` / `Cmd+0` | bigger / smaller / reset text size |
| `Cmd+/` | show every shortcut (reflects your rebinds) |
| `Cmd+,` / `Cmd+Shift+,` | settings / open the config file in your text editor |
| `Cmd+Shift+K` | change theme: move through the list to preview, Enter keeps, Esc puts back |
| `Cmd+Shift+P` | command palette: type a few letters, Enter runs the action |
| `Cmd+F` | find (`Enter`/`↓` next, `Shift+Enter`/`↑` previous, `Esc`) |
| `Cmd+Shift+↑` / `Cmd+Shift+↓` | select previous / next block |
| `Cmd+C` / `Cmd+Shift+C` / `Cmd+V` | copy selection or block / copy last output / paste |
| `Cmd+K` | clear the pane: the scrollback and blocks go; the prompt and what you typed stay |
| `Cmd+R` | re-run a block: the line it ran (the block picked out, or the last) back in the input box; Enter runs it |
| `Cmd+Z` / `Cmd+Shift+Z` | undo / redo in the input box |
| `PageUp` / `PageDown`, `Alt+↑/↓` | scroll |

One leader key: `Cmd`. Add `Shift` for the sibling of an action (split
right → split down, close pane → close tab, panes → blocks, tabs →
groups). On Linux
the leader is `Ctrl+Shift` and the sibling tier is `Ctrl+Alt`, since
`Super` belongs to the window manager; the digits are `Alt+1–9`, and
tabs cycle on `Ctrl+PageUp/PageDown` and move up and down the list on
`Ctrl+Shift+PageUp/PageDown`. The other group keys are on the sibling
tier: `Ctrl+Alt+T` and `Ctrl+Alt+[` `]`. Many Linux desktops keep
`Ctrl+Alt+T` to open a terminal; if yours does, rebind it under
`[keys]`. The generated config lists every action, and has the lines
that bring back the pre-0.5 layout (`Cmd+D` splits, `Cmd+W` closes
the tab, `Cmd+↑/↓` walks blocks, `Cmd+Shift+↑/↓` moves the tab).

The digits went from tabs to groups when groups came: `tab_1` to
`tab_9` under `[keys]` are no longer actions. Flux ignores them and
says so at launch, naming the `group_1` to `group_9` that has each
key now. With one group the digits still pick its tabs.

## Configuration

Created on first run at `~/.config/flux/config.toml`, fully commented:
`[font]`, `[window]` (size, padding), `[theme]` (palette),
`[theme.ui]` (every chrome color, individually), `[scrollback]`,
`[blocks]`, `[sidebar]`, `[keys]`.

## Bugs and feedback

Flux sends nothing anywhere. Logs and crash dumps stay local in
`~/.local/state/flux/`. To report a bug, open an
[issue](https://github.com/mattCasanova/flux/issues) with the version
line from `flux --version` and, if relevant, the latest log file from
that folder — you can read exactly what you're attaching.

## Roadmap

Done: GPU grid, daily-driver editor, blocks, tabs, splits, sidebar,
themes, keybindings, shortcut sheet and command palette, an
agent-aware sidebar, releases. Next: persistence and remote
sessions (mux daemon, SSH with integration), then a native SSH client
and the Kitty protocols for 1.0. Live progress:
[issues](https://github.com/mattCasanova/flux/issues).

## Architecture

A Cargo workspace of seven crates:

```
crates/
├── flux-types/       shared data types, resolved theme
├── flux-renderer/    wgpu pipeline: instanced cell quads, glyph atlas, chrome
├── flux-terminal/    alacritty_terminal + portable-pty, block tracking, search
├── flux-shell/       shell detection + integration scripts (zsh, bash, fish)
├── flux-input/       the input editor (buffer, history, undo, autocomplete)
├── flux-mux/         tabs, panes and splits: the model, with no window or GPU
└── flux-app/         window, event loop, config, keymap
```

Two more ship nothing: `flux-rules` (the gate's rules on the source)
and `flux-testlog` (lets a test read what the code under test logged).

The whole UI — grid, sidebar, titlebar, input boxes, popups — is one
instanced draw over a glyph atlas. Terminal emulation is
`alacritty_terminal`; Flux's own layer on top tracks command blocks by
absolute scrollback row and re-anchors them through reflow by content.

## Contributing

It's a solo, long-horizon project and forks are welcome. Issues with
real reproduction steps are the most useful thing you can send. How
the code is worked on, and what a change must pass, is in
[CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).

Flux ships a few things made by others, under their own terms: the
built-in color themes (see
[`resources/themes/NOTICE.md`](resources/themes/NOTICE.md)) and icons
from [Lucide](https://lucide.dev), ISC and MIT (see
[`resources/icon-font/`](resources/icon-font/README.md)).

---

The project is named after the flux capacitor. The default window title
is "Flux — 1.21 gigawatts." Yes, we're committed to the bit.

## The gate

A commit passes the fast gate, `scripts/gate.sh --quick`: format,
every compiler and clippy lint with warnings as errors (on a Mac for
macOS and for Linux; on Linux for Linux alone), the rules on the
source, and the fast tests. Those tests leave out the app harness,
the git crate, the tests that start a shell, and the picture tests.
A push runs that same fast gate. CI runs the whole of
`scripts/gate.sh` on each push to `master` and each pull request, on
macOS and on Linux: the fast gate, then the checks on dependencies,
the count of copied code, a docs build with no warnings, every test,
mutation tests on the lines the change touches, and, on a Mac with
`FLUX_REQUIRE_GPU=1`, the renderer's scene pictures before and
after. It ends with what each step took. Which lints are on is in `Cargo.toml` under
`[workspace.lints]`; one is switched off only there, by name, with
its reason. The compiler is pinned in `rust-toolchain.toml`, and
every cargo call takes `--locked`.

Limits on size only go down. The length, complexity and argument
count of a function are in `clippy.toml`. What clippy cannot check
is in `crates/flux-rules`, a crate of tests that read the source and
ship nothing:

- no file over 500 lines (tests included, and no list of
  exceptions), no line over 250 characters, no `#[rustfmt::skip]`,
  `include!` or `#[path]`;
- every Rust file in a workspace crate and declared by a `mod`, and
  no module switched by anything but `test` or the target;
- every crate taking the workspace's lints whole, and no second
  place that sets them (another `clippy.toml`, a `.cargo` config, a
  crate excluded from the workspace);
- no `assert!` in shipped code, under its own name or another;
- no `cfg` that names clippy or `debug_assertions`, or is always
  true or always false;
- the architecture: which crate may depend on which, no window or
  GPU package under the model, one named set of files for each
  dangerous thing (`unsafe`, starting a program or a thread, the
  clock, file writes, the environment), a PTY written to only by
  its pane, one place that acts on an `Action`, no catch-all over
  Flux's own enums;
- no error dropped without a log, and counts of the shapes that
  may hide one (`.ok()`, `unwrap_or_default()`, `unwrap_or`,
  `map_or`, `let _name =` and three more) that only go down;
- global state by name: each `static` the rule can see may change
  is on a list with its reason, and their number (`GLOBAL_STATE` in
  `limits.rs`) only goes down.

The last three are written out, each with its reason and what its
check cannot see, in
[`docs/architecture-rules.md`](docs/architecture-rules.md).

These rules read text with the comments and strings taken out. They
do not parse Rust, so a macro that writes code can get past one.

Dependencies are checked by `cargo deny` (rules in `deny.toml`: no
known advisory but the two it lists with their reason, no yanked
version, only licences an MIT program may link, only crates.io) and
`cargo machete` (nothing declared and unused). Both are steps of the
full gate, and so is `cargo mutants` (below); install them with
`cargo install --locked cargo-deny@0.21.0 cargo-machete@0.9.1 cargo-mutants@27.1.0`.
The gate fails if one is missing. The advisory check needs the
network. `FLUX_OFFLINE=1 scripts/gate.sh`
leaves that one check out and says so in its last line.

The tests must be able to notice a break. `scripts/mutants.sh`
breaks the shipped code one small way at a time (a `<` made `<=`, a
function's body replaced with a plain value) and runs the tests on
each; a break no test notices fails. It covers the crates with no
window, GPU or child process in them, and the like files of
`flux-terminal`. The full gate, in CI, runs it on the lines a change
touches (`scripts/mutants.sh --changed`); the whole of it, about 45 minutes
on a fast machine, runs weekly in CI
(`.github/workflows/mutants.yml`), which also prints how much of the
code the tests run. That number is printed and never judged.

Code is not copied. `scripts/duplicates.sh` runs jscpd (fetched with
`npx`, so it needs Node) over every Rust file and counts the lines
that are in two places, shipped code and tests apart. Each count is
pinned in the script and only goes down; shipped code is at 0. With
`FLUX_OFFLINE=1` it is left out, and says so.

What is drawn does not change unseen. On a Mac, with
`FLUX_REQUIRE_GPU=1` (as CI's macOS job has), the gate runs
`scripts/scenes.sh`: it renders the renderer's 1,140 scene pictures
from the commit the change started from and from the change, on the
same machine, and fails if one differs, unless the change names that
scene and why in `crates/flux-renderer/tests/scenes/changed.md`.
Elsewhere the gate says the pictures were not compared.

Nothing is loosened quietly. One of the rules compares the tree with
the commit the change started from (`FLUX_BASE`, or where the branch
left `origin/master`) and fails unless the same change adds a line,
with its reason, to `crates/flux-rules/loosened.md` for each of:

- a key added to, taken from or changed in `clippy.toml` (unless the
  change can only be stricter), or a banned call let back in;
- a lint in `Cargo.toml` turned down, taken away or newly allowed,
  or its priority changed;
- an `#[expect]` that was not there before, known by its file, its
  lints and the line it stands on;
- a number in `crates/flux-rules/src/limits.rs` raised;
- any change at all to the gate's own files: `scripts/`,
  `.github/workflows/`, the code of `crates/flux-rules` itself,
  `deny.toml`, `rust-toolchain.toml`, a `rustfmt.toml`;
- the workspace's members or a build profile changed.

The record in that file is only added to: the rule fails if an old
line is edited or removed. It fails, too, when it has no commit to
compare with. This is a tripwire, not a lock: a change could take
the rule away and say so in one line among others, and nothing in
the repository can prevent that. What it does is put every loosening
in one file, one line each, where a reviewer will see it.

Two hooks run the gate for you, once they are turned on:

```
git config core.hooksPath scripts/hooks
```

| When | What runs |
|---|---|
| a commit | `scripts/gate.sh --quick`: format, lints, the rules, the fast tests (about 35 s once the build is warm) |
| a push of any branch | `scripts/gate.sh --push`: the same fast gate |

A push that only deletes a branch runs nothing. A hook checks the
folder as it is, not the commits, and `--no-verify` skips it; CI
runs the whole gate at each push to `master` and each pull request,
and that cannot be skipped. A failure there is the notification.
