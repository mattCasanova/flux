# flux-blocks

The lines kept of what left a screen, in a block for each command.

- It is pure: no clock and no thread.
- `wrap` breaks a line where the terminal's library breaks a screen's
  own lines (`alacritty_terminal` 0.26.0, `grid/resize.rs`), so kept
  lines and the screen agree. Check it again at an upgrade.
- A `Place` is a line's number and cells into it, with no row and no
  float, so it is the same text at any width.
- Where a view rests is said in one place, `Column::rest`.
- Nothing counts every line, and a line is wrapped only to be shown.
- `Debug` says nothing a person typed or a program printed.
