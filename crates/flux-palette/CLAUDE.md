# flux-palette

The colors a program on a terminal can ask for
and is drawn by. It is a crate of its own (Matt, 2026-12-23), so
that a shell's side names colors and no theme, with its file and
its 37 chrome colors. Of Flux's crates it names only
`flux-color`, and it depends on nothing else.
A `Palette` (`palette.rs`) is the colors a program can ask what
they are: the default text (`foreground`), what is behind it
(`background`), the cursor's (`cursor`) and the first sixteen of
the 256 (`sixteen`), a value with private fields. It is made by
`Palette::new`, which takes the two there is no palette without,
the foreground and the background, and changed by `with_cursor`
and `with_sixteen`, which give it back, as a `TerminalStyle` is;
each of the four is read back by its name. So a color a palette
comes to hold later is a field and a method, and changes nobody
who makes one. Where they are not set, the cursor is the
foreground, which is what a theme whose file names no cursor
has, and the sixteen are xterm's own with no settings
(`XTERM_SIXTEEN` in `constants.rs`), as the rest of the 256 are
xterm's in every palette. A theme sets both, and a test of
`flux-theme` holds its palette to its own four, so neither
stands in for a theme's color unseen. (What `new` takes the two
as is Claude's, not yet read by Matt.)
`indexed` (`indexed.rs`, its numbers in `constants.rs`) says
what each of the 256 colors a program asks for by number is,
handed the sixteen: those first, and the rest the same whatever
the sixteen, a cube of six levels each of red, green and blue
from the 16th, red slowest, and 24 grays from the 232nd (8, and
up by 10). It is the one table. `Theme::indexed`, which a cell
is drawn by, and `Palette::indexed`, which a program is answered
by, both ask it, so a program is told the color its cell is
drawn in. The cube's levels are xterm's (0, 95, 135, 175, 215,
255), a table of constants: every other terminal has them, and
color schemes are written against them. The old Flux's cube went
by even steps of 51. (The choice of xterm's is Claude's, not yet
read by Matt. So is the table's move here from `flux-theme`,
where it was.)
Its public tests are `tests/flux_palette_tests.rs`: the table,
what a palette reads back, what it has where nobody set it, and
that it names no window, GPU, view, engine, theme or reader of
a file.
