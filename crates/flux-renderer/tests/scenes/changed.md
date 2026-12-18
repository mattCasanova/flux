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
- frames-*@*.png: the gap between panes is the app's 14 points (14 px at 1x, 28 px at 2x) where the scenes drew 9; the app now scales its gap with the screen
- window-split-*@*.png: the same gap between the two panes, 14 points
- window-everything@*.png: the same gap between the two panes, 14 points
- input-lines@*.png: the wide characters at the end of the third line take two cells each and no longer lie on one another
- input-lines-underline-cursor@*.png: the same text with an underline cursor: its wide characters take two cells each
- input-two-bars@*.png: the same text in the wide bar: its wide characters take two cells each
- history-many@*.png: the row "echo 日本語 ❯ ok": each wide character takes two cells, and what follows moves right
- history-narrow@*.png: the same row in the narrow panel
- history-no-hints@*.png: the same row in the panel with no hints
- history-none-lit@*.png: the same row with no row lit
- menu-at-the-top@*.png: the name "日本語.txt": each wide character takes two cells (the kind after it is placed by the menu, which still counts one, and now lies on the name's end)
- menu-many@*.png: the same name in a long menu
- menu-long-name@*.png: the same name beside a long one
- menu-narrow-pane@*.png: the same name in a narrow pane
- detail-by-the-top@*.png: the same name in the menu beside its card
- detail-last-row@*.png: the same name in the menu, its last row lit
- detail-no-room@*.png: the same name in the menu with no room for the card
- find-then-menu@*.png: the same name in the menu shown after the find bar
- cursor-off-grid-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-off-grid@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-dim@*.png: the lines under the underlined text, full and dim, go by the baseline and are whole under the tails
- cursor-on-header-row-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-header-row@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-hidden@2x*.png: the line under the two brackets goes by the baseline: a pixel lower on a 2x screen, the same pixels on a 1x one
- cursor-on-match-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-match@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-nul-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-nul@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-selection-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-selection-underline-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-selection-underline@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-selection@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-wide-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-wide-on-colors-right-half@*.png: the line under the underlined row of wide characters goes by the baseline and is drawn over them
- cursor-on-wide-on-colors-underline@*.png: the line under the underlined row of wide characters goes by the baseline and is drawn over them
- cursor-on-wide-on-colors@*.png: the line under the underlined row of wide characters goes by the baseline and is drawn over them
- cursor-on-wide-right-half-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-wide-right-half@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-wide-underline-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-wide-underline@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- cursor-on-wide-written-over@*.png: the line under the underlined row of wide characters goes by the baseline and is drawn over them
- cursor-on-wide@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- input-cursor-blinked-off@*.png: the line under the painted path goes by the baseline, as thick as the font says, and is whole under a letter's tail
- input-painted-cursor-on-underline@*.png: the line under the painted path goes by the baseline, as thick as the font says, and is whole under a letter's tail
- input-painted@*.png: the line under the painted path goes by the baseline, as thick as the font says, and is whole under a letter's tail
- input-underline-cursor@*.png: the line under the painted path goes by the baseline, as thick as the font says, and is whole under a letter's tail
- pane-anchored-no-cursor@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-anchored-on-its-text@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-cursor-blinked-off@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-cursor-block@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-cursor-hidden@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-cursor-not-shown@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-cursor-on-colors@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-cursor-underline-on-colors@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-cursor-underline@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-dim@*.png: the lines under the underlined text, full and dim, go by the baseline and are whole under the tails
- pane-header-failed-running-long@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-header-failed@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-header-running@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-header@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-hidden@2x*.png: the line under the two brackets goes by the baseline: a pixel lower on a 2x screen, the same pixels on a 1x one
- pane-styles-italic-font@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-styles@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- pane-wide-on-colors@*.png: the line under the underlined row of wide characters goes by the baseline and is drawn over them
- panes-one-driving@*.png: the same grid of styles: the lines under its underlined rows go by the baseline, as thick as the font says, and are whole under the tails
- detail-by-the-top@*.png: the card is level with the row stood on, at the menu's top, where it was pushed down to a margin from the window's top; a card with no room over the line being typed is no longer pushed down over it, it is not drawn
- places@*.txt: the place of that card in detail-by-the-top, 4 px from the top where it was a margin lower
- places@*.txt: the sidebar's rows and close button are told by the renderer's one hit function, swept over the window for each sidebar scene, in place of the close rectangles and row sizes it no longer hands out
- pane-styles*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- pane-header@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- pane-header-failed*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- pane-header-running@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- pane-header-wide@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- pane-cursor-*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- pane-anchored-on-its-text@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- pane-anchored-no-cursor@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- cursor-on-selection*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- cursor-on-match*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- cursor-on-nul*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- cursor-on-header-row*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- cursor-off-grid*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- cursor-on-wide@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- cursor-on-wide-driving@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- cursor-on-wide-right-half*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- cursor-on-wide-underline*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- panes-one-driving@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- window-split-*@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- window-everything@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- window-font-not-installed@*.png: the row of box lines, eighths and shades is drawn by rule, not by the font: its lines run to the cell's edges and meet the rows above and below, the eighths step up to a whole block, and each shade is one flat color
- pane-dim@*.png: the full block and the shades, full and dim, are drawn by rule: each fills its cell to the edges, and each shade is one flat color
- cursor-on-dim@*.png: the full block and the shades, full and dim, are drawn by rule: each fills its cell to the edges, and each shade is one flat color
- sidebar-bars@*.png: the rows start 28 pt lower, under a band that holds the plus button over the icons
- sidebar-bars-wide@*.png: the same rows, 28 pt lower under the plus button's band
- sidebar-floating@*.png: the same rows, 28 pt lower under the plus button's band
- sidebar-group*@*.png: the group and tab rows, 28 pt lower under the plus button's band
- sidebar-h*@*.png: the same rows, 28 pt lower under the plus button's band, the hovered row with them
- sidebar-just-open@*.png: the same rows, 28 pt lower under the plus button's band
- sidebar-more-than-fit@*.png: the same rows, 28 pt lower under the plus button's band
- sidebar-n*@*.png: the same rows, 28 pt lower under the plus button's band
- sidebar-one@*.png: the same rows, 28 pt lower under the plus button's band
- sidebar-rail*@*.png: the rail's icons, 28 pt lower under the plus button's band
- sidebar-statuses@*.png: the same rows, 28 pt lower under the plus button's band
- card-*@*.png: the sidebar under the card has the plus button's band, so its rows start 28 pt lower
- window-everything@*.png: its sidebar has the plus button's band, so its rows start 28 pt lower
- places@*.txt: the sidebar's rows start 28 pt lower, under the plus button's band; the sweep of its hits now meets the plus, each sidebar scene says where its plus is, and two menus let down from a point are swept with the overlays
- footer-*@*.png: each chip is a box with round corners in its own colors, its words upright at the UI's size, the terminal's line spacing kept out
- footer-*@*.png: more room above and below each chip's words, so the chips breathe
- pane-scrolled*@*.png: the scroll bar runs down the window's edge, past the padding, not against the text
- vote-2?@*.png: the scroll bar of a pane with no room past its text sits against its last column, a pixel to the left
- pane-scrolled*@*.png: no tint at the window's edge while scrolled up; the theme's background stays
- vote-2?@*.png: the padding film loses its tinted frame, so each frame after it comes one sooner
- block-dots*@*.png: the dots are an upright icon of three round dots, a few points in from the block's edge, not the terminal font's character
- input-*@*.png: the input box is sized in the UI's points, its top line a point under the output and eight points of room round its lines, not half a terminal row
- menu-below-bar@*.png: the input box is sized in the UI's points, so the menu under it hangs higher
- window-*@*.png: the input box is sized in the UI's points, and the output runs down to it
- cursor-on-*-driving@*.png: the renderer no longer anchors a grid on its cursor; the terminal lays out the band at the tail, and these grids have none, so they draw from the top as their twins do
- places@*.txt: the renderer works out no shift of its own, so the shifts it gave are no longer listed
- history-*@*.png: the history list's commands are in the code face at the UI's size, and its rows are sized by the UI, not by the terminal's line spacing
- menu-*@*.png: the completion menu's names are in the code face at the UI's size, and its rows are sized by the UI, not by the terminal's line spacing
- detail-*@*.png: the menu's card sets its path and mode in the code face at the UI's size, its path lines spaced by the UI
- find-then-menu@*.png: the completion menu's rows are the UI's, as in the menu scenes
- window-everything@*.png: the history list's and the completion menu's rows are the UI's
- places@*.txt: the completion menu's rows are the UI's, so its rows and card are placed anew
