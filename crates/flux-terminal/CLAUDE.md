# flux-terminal

One pane's shell with no thread and no lock.

- `Output` (`output.rs`) owns the screen and the lines kept. It changes
  the screen in three ways only, `feed`, `resize` and `clear`, and each
  ends with the rows above the screen lifted (`settle`). A `Terminal`
  cannot reach the screen past it. (`clear`, the pane's own Cmd+K, was
  added by Claude on 2026-12-28; Matt has not read this line.)
- The switch in `feed.rs` names every kind of `Happened`, with no
  catch-all.
- A frame is given once for each change. A size told again gives none
  and copies no row.
- No byte a program wrote is sent back to it, where its shell would
  read it as typed. A color's answer is made from which color was asked
  (`ColorAsked`) and the palette alone.
- A program that asks what a color is is answered the theme's, as that
  is what is drawn.
- The program is told nothing of a header's strip: its screen has the
  whole pane's rows (Matt, 2026-12-22).
- Only a terminal made with a nonce reads marks.
- A scrolled view stays on its text while the program writes.
- Two tests are proofs, with 300 fixed seeds: `generated.rs` and
  `generated_marks.rs`. Where a pane is meant to differ from a plain
  terminal, `library.rs` and `marks_view.rs` pin each case.
