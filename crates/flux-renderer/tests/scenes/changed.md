# Scenes that changed on purpose

`scripts/scenes.sh` draws every scene of `../scenes.rs` from the
commit a change started from and from the change, on one machine,
and fails if a picture differs. A change that means to move a pixel
says so here, in the same change, with one new line at the end:

    - <scene file>: <why, in three words or more>

The scene file is the name the script prints, such as
`sidebar-rail@2x.png` (the part after `@` is the screen it was drawn
on). `*` and `?` stand for any run of characters and any one, so a
line can name a family: `- menu-*@*.png: the menu's rows are 2 px
taller`.

A line has to say which scenes: the part before `@` must have at
least one plain character of a scene's name in it, and a line that
matches every scene there is, is refused. `- *@*.png: …` excuses
nothing.

Only lines that are new since the base count. A new line must name
at least one scene that differs, or the script fails: a line cannot
be written ahead of time or left to cover a later change. Lines
already here are never edited or removed; the script checks that
too. A scene that is new, or gone, needs no line.

Once a week CI draws everything against the tree of eight days ago
(`scripts/scenes.sh --report`). There a scene that differs must be
named by a line added in those days; a line that names nothing that
differs any more is only noted.

The lines below that start with `- ` are the record. The gate runs
the script on a Mac with `FLUX_REQUIRE_GPU=1`, which is what CI's
macOS job is.

## The record


- pane-styles*@*.png: a wide character keeps its right half, which the next cell's background covered; the row flagged dim and hidden is not drawn, as hidden text shows only its background
- pane-header@*.png: the same grid under a header: wide characters are whole, the hidden row is not drawn
- pane-header-running@*.png: the same grid under a running command's header: wide characters are whole, the hidden row is not drawn
- pane-header-failed@*.png: the same grid under a failed command's header: wide characters are whole, the hidden row is not drawn
- pane-header-failed-running-long@*.png: the same grid under a long header: wide characters are whole, the hidden row is not drawn
- pane-cursor-*@*.png: the same grid with a cursor: wide characters are whole, the hidden row is not drawn
- pane-anchored-no-cursor@*.png: the same grid anchored at the foot: wide characters are whole, the hidden row is not drawn
- pane-anchored-on-its-text@*.png: the same grid anchored on its text: wide characters are whole, the hidden row is not drawn
- cursor-o*@*.png: the same grid: wide characters whole, the hidden row not drawn; and a cursor on a wide character covers both its cells from either half (#70)
- panes-one-driving@*.png: two panes of the same grid: wide characters are whole, the hidden row is not drawn
- window-everything@*.png: the same grid in a window: wide characters are whole, the hidden row is not drawn
- window-split-*@*.png: the same grid in split panes: wide characters are whole, the hidden row is not drawn
- places@*.txt: the number of a stepper is now a place to press, to type over it
- page-beside-a-sidebar@*.png: the number field is as wide as its longest value
- page-crowded@*.png: the number field is as wide as its longest value
- page-hover-choice@*.png: the number field is as wide as its longest value
- page-hover-chosen-section@*.png: the number field is as wide as its longest value
- page-hover-field@*.png: the number field is as wide as its longest value
- page-hover-field-being-typed@*.png: the number field is as wide as its longest value
- page-hover-focused-row@*.png: the number field is as wide as its longest value
- page-hover-less@*.png: the number field is as wide as its longest value
- page-hover-more@*.png: the number field is as wide as its longest value
- page-hover-page@*.png: the number field is as wide as its longest value
- page-hover-row@*.png: the number field is as wide as its longest value
- page-hover-section@*.png: the number field is as wide as its longest value
- page-hover-swatch@*.png: the number field is as wide as its longest value
- page-hover-toggle@*.png: the number field is as wide as its longest value
- page-narrow@*.png: the number field is as wide as its longest value
- page-top@*.png: the number field is as wide as its longest value
