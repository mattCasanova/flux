# Flux: notes for an agent

Read [CONTRIBUTING.md](CONTRIBUTING.md) first: it is the whole of
how work is done here, and it applies to you as it does to a person.
[docs/architecture-rules.md](docs/architecture-rules.md) says how the
code is put together and what checks hold it so.

What follows is only what an agent gets wrong that a person would
not.

- **Done means the commit hook passed.** That is `scripts/gate.sh
  --quick`: format, the lints, the rules on the source, and the fast
  tests. Do not run the full gate, `scripts/mutants.sh`, or
  `scripts/scenes.sh` on this machine. Do not push unless Matt asks.
  GitHub runs the full gate on each push to `master` and each pull
  request, and a failure there is the notification. Do not say a
  change works because it compiles.
- **The pre-commit hook checks the working tree, not the commit.**
  A series of commits can each be broken while the last is whole.
  Check each, or make one commit.
- **Never bypass the hook** (`--no-verify`), and never dodge a rule
  with another spelling. If a rule is in the way, loosen it in the
  open: see "Loosening a rule" in CONTRIBUTING.md.
- **No new third-party dependency without the owner's yes.** That
  includes dev-dependencies and tools.
- **No silent default.** `unwrap_or_default()`, `.ok()`, `_ => {}`
  on a state that should not happen is the bug this project is
  built to prevent. Log it or return it. The counts of these only go
  down (`crates/flux-rules/src/limits.rs`).
- **A refactor proves it changed nothing.** A test pins what the
  code returns. The scene pictures and the mutation tests run in CI
  on a push to `master`. Do not run them here.
- **A test for a fix asserts the right result,** not only that
  nothing crashed, and is seen to fail without the fix.
- **Split by meaning.** A function or file over its limit is cut
  where the parts have names, never at the line count.
- **In a shared tree, touch only your paths,** and never run
  `git stash`, `checkout`, `reset` or `clean` there. Scratch files
  go outside the repository.
- **Say what you did not verify.** A report lists what ran, what did
  not, and what is still open.

## Looks: Flux is a terminal plus

Flux is a modern, GPU-drawn blocks terminal: a terminal plus a
sidebar, menus, panels and tools. How it looks is as much a part of
the design as what it does. A feature that works and looks like a
TUI is not done.

- **Chrome is drawn as UI, never in terminal cells.** The sidebar,
  menus, the completion box, the bottom row, the changes column and
  every panel use the UI font or the code face (`UiFace::Code`) at
  the UI's size: boxes with round corners, padding, quiet borders,
  colors from the theme.
- **The terminal's `[font]` reaches the shell's text only.** Its
  line spacing, weight and slant never size or style the chrome.
- **Start from a picture.** Before building anything the owner will
  see, find or ask for a reference (Warp, or his sketch), and say
  what of it you will match.
- **Look before you hand it over.** Render the scene
  (`FLUX_SCENES_DIR=<dir> cargo test -p flux-renderer --test scenes
  scenes_are_written`) or capture the app, and read the PNG. The
  owner must not be the first to see it.
- **Look with his settings.** His config has a line height of 3 and
  a bold italic font: chrome that changes under those is wrong.
