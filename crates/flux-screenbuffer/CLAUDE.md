# flux-screenbuffer

The screen a program writes on, fed bytes.

- No type of `alacritty_terminal` or its parser is public.
- It is pure: no clock, file, environment or thread. The same bytes
  give the same screen, however they are split.
- A PTY is told the size the screen really took (`size`), which may not
  be the size asked for.
- Flux's own parser (`finder.rs`) reads the bytes before the library
  does. Each of its rules is the library's, read from its source: check
  them again when the library is upgraded.
- To lift rows is to move them out of the library, so every lift and
  `resize` is `#[must_use]`. Whoever lifts each time it is told
  (`Happened::RowsWait`) loses no row.
- The bound of 2,000 rows (`HISTORY_ROWS`) is how many can wait to be
  lifted. It is not `[scrollback] lines`.
- The library panics at the 4,096th push of Kitty keyboard flags. The
  protocol is off; the step that turns it on must cap the pushes, as
  the old Flux did at 32.
- The library's parser keeps an OSC of any length. What is told is cut
  at 2 MiB; the parser itself still needs a bound.
- A should-not-happen read at every frame is logged once a screen
  (`SaidOnce`). No line of the log holds a byte that was fed.
- `prompt.rs` and `zsh_draw.rs` keep zsh's prompt in place at a new
  size. They read zsh's bytes alone.
