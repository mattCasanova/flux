# Flux

A GPU terminal with command blocks, written in Rust.

Flux is being rebuilt from scratch, one step at a time. Today it opens
a window with a sidebar and a main area. The sidebar has a row for
each tab, named by its folder (`~` is home). Cmd+B (Ctrl+Shift+B on
Linux) hides and shows the sidebar, and so does the button at the
top left. Cmd+T opens a tab. Cmd+Enter splits the pane in focus to
the right and Cmd+Shift+Enter below it; Cmd and an arrow, or a
click, moves the focus to another pane, and the line between two
panes can be dragged. Each pane runs your shell (`SHELL`, else zsh,
else sh), started in the pane's folder, and shows what it prints,
at the pane's size as that changes. What you type goes to the shell
of the pane in focus, as in a plain terminal: a command runs, and
vim's arrows work. A key with Cmd is Flux's own and is never sent.
While the sidebar's search field has the keys, typing goes there.
A pane has no colors and no cursor yet. A shell that cannot be
started is said in a notice, and its pane is closed; in the only
pane there is, the reason is shown in the pane.
Cmd+W closes a pane, and with a tab's last pane the tab, and with
the last tab Flux. A split or a tab that Flux refuses (a pane too
small to split, too many tabs) is said in a notice at the top of
the main area for a few seconds. On a Mac all of these are also in
the menu bar, each beside its key, and Cmd+Q quits.
It logs the keys and mouse it gets (`RUST_LOG=info,flux=debug`).

## Build and run

```
cargo run
```

`rust-toolchain.toml` pins the compiler (Rust 1.100.1); rustup
installs it on the first build.

Logs go to `~/.local/state/flux/` (`$XDG_STATE_HOME/flux` when that
is set): `flux_rCURRENT.log`, and a report in `crashes/` for each
crash. Nothing is sent anywhere. `RUST_LOG` sets the level (`info`
when unset).

## Layout

- `crates/flux-math`: points, sizes, rects and the screen's scale,
  shared by every crate.
- `crates/flux-input`: Flux's own key, mouse and window events.
- `crates/flux-keys`: the actions, the keys that run them, and the
  bytes a key sends the program in a terminal.
- `crates/flux-mux`: tabs and panes, the model only.
- `crates/flux-color`: a color, four channels, read as `#rrggbbaa`.
- `crates/flux-font`: the font a view asks for: a face, a size, a weight.
- `crates/flux-drawlist`: the list a view hands the renderer: rects,
  text, and icon names.
- `crates/flux-cells`: what one cell of a terminal's screen holds,
  and a row of them.
- `crates/flux-paneframe`: what one pane's shell shows at a moment:
  its rows in view and its size in cells, with what its program
  asked of the keyboard.
- `crates/flux-screenbuffer`: the screen a program writes on, fed
  bytes: its rows, the modes a program set, and what happened at
  each byte (a mark, a clear, a switch to the alternate screen, an
  answer). It is built on
  `alacritty_terminal`, and is the only crate that names it.
- `crates/flux-terminal`: one pane's shell with no thread: its
  screen, fed bytes, and the frame a pane draws.
- `crates/flux-shell`: which program a pane's shell is and how it
  is started: its name as a login shell, and what is set in its
  environment.
- `crates/flux-pty`: opens a PTY and starts a program on it: read,
  write, a new size, and a hang-up when it is dropped. It is built
  on `pty-process` and `rustix`, and is the only crate that names
  them.
- `crates/flux-shellsession`: one running shell: its terminal behind
  a lock, fed by a thread that reads its PTY.
- `crates/flux-theme`: themes, and the 35 built-in theme files
  (their sources and licenses: `crates/flux-theme/themes/NOTICE.md`).
- `crates/flux-paths`: where Flux keeps its files: the settings folder
  and the one it writes for itself.
- `crates/flux-file`: reads Flux's own TOML files, and writes one
  line of one back, leaving the rest as you wrote it.
- `crates/flux-config`: the settings file, `~/.config/flux/config.toml`,
  the same one the old Flux reads. It is made, with every setting
  explained, the first time Flux starts with none. A sidebar width
  you drag to is saved there.
- `crates/flux-window`: the window and its event loop.
- `crates/flux-renderer`: drawing with the GPU: rects, text and
  icons (Lucide's, ISC licensed: `crates/flux-renderer/lucide/`).
- `crates/flux-views`: what Flux shows: views, drawn from the engine's
  state.
- `crates/flux-engine`: the app, and the `flux` binary.
- `crates/flux-log`: where log lines go, and crash reports.
- `crates/flux-testgpu`: for the pixel tests: skip where no GPU opens.
- `crates/flux-testpty`: for the tests that start a shell: skip
  where no PTY opens.
- `crates/flux-testdir`: for tests that need files: a folder made
  empty and removed after.
- `crates/flux-testlog`: for tests: read what the code logged.
- `crates/flux-testscene`: for tests of the views and the engine: a
  made-up text measure, the default theme, a keymap, tabs and keys.
- `old/`: the previous Flux (0.6.0), kept to port from. It still
  builds and runs on its own: `cd old && cargo run`.

## License

MIT
