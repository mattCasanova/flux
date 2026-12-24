# flux-testscene

For tests only, as `flux-testgpu` is: what the
tests of the views and of the engine build a scene from, kept
once. `HalfItsSize` is the made-up `Measure`, each character as
wide as half the font's size, and the terminal's cell 8 by 16
points at any size (`CELL`). It is the made-up `CellPixels` too:
that cell is 8 by 16 pixels (`CELL_PIXELS`), a screen of scale 1.
`WithCell` is the same measure with
the cell a test gives it, for a test that changes the scale
between one call and the next, and `WithPixels` says the cell in
pixels a test gives it, which need be no multiple of any cell in
points: a test of what a shell is told hands in pixels nothing
could have worked out. `TERMINAL` is the default settings'
terminal face, for a test that draws with the real renderer.
`TERMINAL_FONT` is the default settings' terminal font, 14 points.
`TERMINAL_SIZE` is a shell's size for a test that turns on
none: 80 columns by 24 rows of `CELL_PIXELS`.
`KEYBOARD` is the keyboard of a test that turns on none, the
same on every machine: a Mac's with neither Option as Alt.
`default_theme` is the built-in default theme. A `Given` is what a view's `Context` borrows: that
theme, a keymap of one chord that is the same on every platform
(`SIDEBAR_CHORD`), tabs in a folder under `HOME`, and the frames
a test puts in for their panes (`frames`, none to start with: a
pane with none is drawn empty), made by
`given` and `given_tabs`. `typed` and `named` are the `KeyInput`
of a key that types and of one that does not. It names no type of
`flux-views` or `flux-engine`: a crate's own unit tests are another
build of the crate, whose types are not the ones a helper crate
was built against. So each side makes its own `Context` from a
`Given`, and `flux-keys`, which this crate depends on, keeps its
own key builders. The name is a stand-in until one is chosen.
