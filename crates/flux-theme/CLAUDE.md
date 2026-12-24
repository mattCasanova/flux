# flux-theme

Themes, ported from the old Flux's: colors and nothing
else, one file each. The 35 built-in files (`themes/`, with their
licenses and `NOTICE.md`) are compiled in. A `Theme` holds every
color the format has: the background, the text, the cursor, the
sixteen terminal colors, the block headers, and the 37 chrome colors
of `UiColors` (`theme.ui.tab_bg`, under the file's own names).
`Theme::indexed` says what each of the 256 colors a program asks
for by number is: the first sixteen are the theme's own, and the
rest are the same in every theme. The table is `flux-palette`'s
(`indexed`, above), and not with whoever draws a cell, as it is
a fact of a palette: whoever answers a program that asks what a
color is reads the same table, and names neither the views nor
a theme. `Theme::palette` gives what a shell's side is handed of
a theme, a `flux-palette` `Palette`: its `foreground`, its
`background`, its `cursor` and its sixteen. It is made when
asked and not kept: the four are the theme's own fields, read
under the file's names by every view, and a palette kept beside
them would be a second home for each. So it is asked where a
shell is started, and not at each keep (`flux-engine`). Only
`background` and `foreground` must be set; whatever a theme leaves
out is worked out from its own colors and kept readable (`ui.rs`,
`shade.rs`). A file is read leniently and reported strictly: every
key that can be used is, and each mistake is a `Problem`, named,
while the rest still applies. The file itself is read by `flux-file`
(`FORMAT` in `constants.rs`). `Themes` finds a theme by name: a
built-in one, else `<name>.toml` in the person's themes folder. A
built-in name always wins, and a file it hides is named in the log.
Its public tests are `tests/flux_theme_tests/`, a file for each
subject. Most of its tests stay at the foot of their files, of
what is not public: the table of built-in themes (`BUILT_IN`),
the shades and the contrast (`shade.rs`), the chrome worked out
from a palette (`ui.rs`), and `parse` and `tidy`.
