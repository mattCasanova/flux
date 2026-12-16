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

- detail-by-the-top@*.png: the card is level with the row stood on, at the menu's top, where it was pushed down to a margin from the window's top; a card with no room over the line being typed is no longer pushed down over it, it is not drawn
- places@*.txt: the place of that card in detail-by-the-top, 4 px from the top where it was a margin lower
