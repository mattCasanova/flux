# flux-engine

The app: a library, and the `flux` binary whose `main` only calls `run`.

## What must hold

- `run` and what it calls are all that read the environment.
- The engine meets the window, the renderer, a shell, the clipboard, the
  settings file and each worker at a trait. A new thing asked of one is
  a new method on its trait.
- No other thread touches the state. It puts a `News` in the `Inbox`
  and wakes the loop. A wake is always answered by a take.
- `State` is data and `Router` routes, two types, so the compiler keeps
  what fills the panes in step (Matt, 2026-12-23). The name `Router` is
  Matt's; `Door` is a stand-in.
- Only the door (`router/door.rs`) gives a `&mut State`, and every
  change ends with the panes kept (`panes::keep`). `tick`, the clock's
  way in, keeps none: it may not change a tab or the panes' room.
- No place that opens or closes a pane makes or drops a shell:
  `Contents::keep` does. The only pane left is never closed for a shell
  that could not start.
- A pane holds a shell's content or the settings page, never both
  (`contents/pages.rs`). What reads a pane's content asks the pages
  first. The page changes nothing itself: what it asks for is done at
  the next keep (`router/page.rs`), and `State.live` stays what the
  file last said. (Claude's, 2026-12-26; Matt has not read it.)
- The router and the views lay all out in Flux's own points, which the
  engine's camera makes of the window's (`camera.rs`, `[ui] font_size`).
  A new kind of `Input` that holds a place or a length, and a new place
  the router hands back for the window, go through it. Only the title
  bar is the window's (`Root`). (Claude's, 2026-12-26; Matt has not
  read it.)
- Errors are handled at the highest level that can. Then comes a
  switch, each arm one call into a file of its own (Matt, 2026-12-22).
  A rule lives in a part or a model crate, never in an arm.
- A key goes to the keymap first. Every way to do something ends in
  `actions::run`, and every way out in `way_out::quit`.
- The menu of one thing (a tab, a block) is one kind of `Over`. Who
  opens it hands it its rows, each row holds its `Deed`, and every deed
  ends in `deeds::run`. It holds its thing by an id, never by a place.
  A row holds what it copies from the open, but a block's own text,
  which is read at the pick. (Claude's, 2026-12-28; Matt has not read
  it.)
- Nothing typed, pasted or printed is logged, nor how much of it.
- A new public `&mut` method of `Router`, kind of `Input` or kind of
  `News` is added to the walk (`tests/flux_engine_tests/shells_walk.rs`).

## Paste

A paste reads the clipboard on the thread that draws, and copy, cut and
a program's own copy (OSC 52, `program_copies.rs`) write it there,
against the rule. What is pasted must be what was held
at the press, and the old Flux read it so. On X11 a read can wait 12
seconds with no frame drawn.

## For Matt

- The clipboard on the thread that draws (above).
- A shell's start checks its folder and forks on the thread that draws:
  a dead network folder can hold that up.
- Flux's history keeps a command that zsh is told not to keep.
