# Flux

A GPU terminal with command blocks, in Rust. Flux is being rebuilt
from scratch, one small step at a time. The repo root is the new Flux.

## Where things are

- The root (`Cargo.toml`, `crates/`, `clippy.toml`, `deny.toml`,
  `rust-toolchain.toml`): the new Flux. All work goes here.
- `old/`: the previous Flux (0.6.0), moved whole with `git mv`, so
  `git log --follow` reaches its history. Frozen: read it to port a
  piece, never edit it. It is its own Cargo workspace on its own
  toolchain (1.94.1) and still builds and runs: `cd old && cargo run`,
  for comparing the two side by side. `old/README.md` describes it.
- The plan and its checklist: `~/workspace/flux/plans/rewrite-plan.md`.
  The rest of `~/workspace/flux/plans/` describes the old code; its
  paths (`crates/flux-app/...`) are now under `old/`.

## Layers

Built like Matt's engines: Dilithium2D (`~/src/games/Dilithium2D`:
`engine/shell/Shell.cpp`, `Application`, `platform/Window`) and
LiquidMetal2D (`~/src/games/LiquidMetal2D`: `viewControllers/` beside
`engine/`). The operating system's side and the app's side never mix.

Flux works in points: one pixel on most screens, two on Retina. Only
the window and the renderer, the two edges, meet pixels: the window
turns the system's pixels into points as they come in, and the
renderer turns points back into pixels as it draws. One pixel value
goes further: the terminal's cell, in the pixels the renderer draws
it with, is told to each shell's PTY with the shell's size in cells,
as a program on a PTY may ask the system how many pixels its screen
is. That stands as long as screens of more than one pixel to a point
are handled correctly (Matt, 2026-12-23). Two sets of tests hold
that: the renderer's, that the cell it says in pixels is the cell it
draws at scales 1, 1.5 and 2 (`tests/capture/cell_pixels.rs`), and
the engine's, that a change of scale reaches each shell
(`tests/flux_engine_tests/pixels.rs`, and the walk). The renderer
says the cell, the engine asks for it and hands it on as it came,
and no view is handed it; nothing on the way does arithmetic on it
(how it is carried is Claude's, not yet read by Matt). Another pixel
value leaving the window and the renderer is a new exception, to ask
Matt for (Claude's reading of his answer, not yet read by Matt).

- `flux-math`: the pure types every layer shares, as the math module
  of Matt's engines: `Point` (a place), `Size`, `Rect` (a `Point` and
  a `Size`, with `contains`, `intersection`, what two rects share,
  and `inset`, what is left inside a `Padding`), `Padding` (the
  room kept empty just inside a rect's edges: `across` at its left
  and again at its right, `down` at its top and again at its
  bottom), all in points; `Scale` (pixels to a
  point); `GridSize` (whole cells across and down, a terminal's
  columns and rows, so whatever holds a grid need not name the font
  crate to say its size); `PixelSize` (whole pixels, for the window
  and the renderer, and for the one pixel value that leaves them,
  the terminal's cell on its way to a PTY); `TerminalSize` (a
  shell's size as its PTY is told it: its `grid`, a `GridSize`,
  and its `cell_pixels`, one cell of it as a `PixelSize`, named
  for its unit as a cell elsewhere is in points); two of a
  terminal's rows, each its own type so a part of a row is no
  bare number (`rows.rs`): `RowPart`, a part of one row, from none
  to just under all of it, and `RowsUp`, how far a view is
  scrolled, in rows and parts of one, toward older lines where it
  is more than none (`applied_to` says where a view is once it has
  gone that far, `and` adds two, `whole` gives the whole rows and
  what is left over); and `num`, every number conversion that
  needs an `as`. Parts of a row do not add up in an `f32`: a
  tenth up three times and three tenths down leaves a hair of the
  row above, and a trackpad sends such parts, its points over a
  cell's height. So `applied_to` takes a view within a thousandth
  of a whole row as at that row, with none of it off
  (`NEAR_A_ROW` in `constants.rs`: far more than the sums are off
  by, far less than a pixel), and `whole` counts a row a
  thousandth short as whole. No view is left a hair off a row. It
  depends on nothing. (The two row types, that they are here, and
  the thousandth are Claude's, not yet read by Matt.)
- `flux-input`: Flux's own events, pure: `Input` (`input.rs`), keys
  and `Modifiers` (`key.rs`), mouse buttons and the wheel
  (`pointer.rs`), and what an input method sends in place of the
  keys it took (`compose.rs`): `Composing`, the text it is still
  putting together (a dead key's accent waiting for its letter, the
  sounds a Chinese word is picked from) with the part of it the
  method marks, in bytes, which is its caret where that part is
  empty; and `Composed`, the text it made. `Composing` with no text
  says nothing is being composed any more. No window type is in
  them; the window makes them.
  One thing goes the other way: `PointerShape`, what the pointer is
  drawn as (an arrow, or resize arrows across or up and down: the
  old Flux's shapes, one by one as a step needs it), which the
  engine hands the window.
  A key's input never prints what was typed, so no line of the log
  can hold it: `Debug` for `KeyInput` and `Key` is written by hand
  (`key.rs`) and says only that a key typed and how many characters,
  with Space as any other character. A key that types nothing a
  person reads (Enter, an arrow) is printed by name. Text from an
  input method is typed text too: `Debug` for `Composing` and
  `Composed` says how many characters, and of a marked part only
  that there is one, as its bytes beside that count would tell one
  alphabet from another. `hidden.rs` is the one place that says
  how hidden text is printed. Its public
  tests are `tests/flux_input_tests.rs`.
  (The old Flux's `flux-input` was its command-line editor; that
  comes back under another name.)
- `flux-keys`: what Flux can do and which keys do it, ported from the
  old Flux's. Every `Action` is one row of the table in
  `constants.rs`, with its name in the settings file, its label and
  its group (`Category`); the enum and its list come from that table.
  A `Chord` is modifiers and a key, read from text like
  `"cmd+shift+b"` and shown as `Cmd+Shift+B`, or `⇧⌘B` where room is
  tight. The
  `Keymap` turns a key press into an action, with the defaults of
  each platform (Cmd on a Mac, Ctrl+Shift on Linux), rebound by the
  settings file's `[keys]` (`with_overrides`). A line there naming
  one of the old Flux's actions that Flux has not yet
  (`LATER_ACTIONS`) is no mistake: it waits for the action. A
  key is asked of the keymap once (`key_is`), and the answer is
  one of three (`KeyIs`): the press of a chord, which runs its
  action; the rest of a chord, held down or let go, which is
  nobody's; or typing. So whoever types what is no action's
  cannot type a held chord's repeats, and need not remember to
  ask. The answer goes by the modifiers held at that moment: a
  chord's key still held after its modifiers are let go repeats
  as typing. The views
  use `Action` for buttons, and the window for the menu bar. An
  action is something worth a key, a menu line or a palette line: a
  setting's control, or a press on one tab's row, is not one.
  `menu.rs` says which action is in which menu (`MENUS` in
  `constants/menus.rs`, the old Flux's plan less the lines whose actions
  Flux has not yet; Edit is back with Paste, its one line, third
  as the old Flux had it, and Help comes back with its first
  action): plain data, the same on every system, with the lines the
  system provides itself (`SystemItem`: About, Hide, Minimize).
  Every action is in one menu and no more, and a test keeps a new
  one from being left out. Quit is Flux's own action, never the
  system's line, which would end Flux without asking.
  `key_bytes` (`key_bytes.rs`, the old Flux's, ported with its
  tests) says what a key sends the program in a terminal: a
  `flux-input` `KeyInput`, the modifiers held, what the person's
  side says of the keyboard (`Keyboard`, `keyboard.rs`) and what
  the program asked of it (`Asked`) in, the bytes
  out, or none. It is pure: it knows no window, PTY or screen,
  and reads no platform. The keyboard is handed in, so every
  keyboard's bytes are tested on any machine. A `Keyboard` is a
  Mac's, with which of its Option keys are Alt (`OptionAsAlt`:
  `Neither`, `Left`, `Right` or `Both`), or Linux's, where Alt is
  Alt and there is nothing to choose: an enum, so no keyboard
  holds a choice that means nothing. `OptionAsAlt` is here, beside
  the encoder it is a fact for, and the window is handed the same
  type, as it is handed the `Keymap`. There are two ways
  of saying a key. The old one (xterm's) sends a key that types as
  its text, and a key that does not as an escape sequence with the
  modifiers as a number in it (`CSI 1 ; 5 C` is Ctrl+Right); the
  arrows, Home and End are `ESC O A` and not `ESC [ A` while the
  program asked for that (`Asked`'s `app_cursor`, DECCKM). The
  newer one, the Kitty keyboard protocol
  (`CSI code ; modifiers u`), is spoken as far as the old Flux
  spoke it (`tell_apart`, `all_keys`, `with_text`; no key
  releases, no alternate layouts), and nothing sets those three
  yet (`flux-screenbuffer`, below). Three rules are its own. A key
  with Cmd held sends nothing: Cmd is Flux's own. (The old Flux
  let Cmd+Backspace through as Backspace; that is not ported.) A
  key let go sends nothing, and a key held down sends again.
  Whether Alt held with a key that types is Alt turns on the
  keyboard (`alt_is_alt`; the rule and its four cases are
  Claude's, not yet read by Matt). On Linux's it always is, and
  on a Mac's with both Option keys as Alt. On a Mac's with
  neither it never is: Option types characters, and what it typed
  is sent as itself (Option+B is `∫`). With one Option as Alt the
  encoder is told that an Option is held and not which. The
  window has the system leave out what the Option that is Alt
  would have typed, so Alt is Alt when the text is the key's own
  character, in either case whatever Shift is, and otherwise the
  text is sent as it is. (Either case, as Caps Lock gives a
  capital with no Shift held, and the Option that types gives a
  key's own letter in neither: Option+B is `∫`, with Shift `ı`.
  So Caps Lock with Alt+B is `ESC B` here as on Linux.) Two
  limits of that. On a layout where the other Option
  types a key's own character, that one is Alt for it too. And
  with Control held the system leaves nothing out and neither
  Option types a character, so with Control and a control
  character as the text either Option is Alt.
  Where Alt is Alt, the old way sends an escape and then the
  text (Alt+B is `ESC b`, Ctrl+Alt+C is `ESC` and the control
  character); the newer way has it in the modifiers' number, a
  key told apart is sent the new way for Alt as for Ctrl, and no
  text goes along with a chord. Where it is not, it is left out
  of the number. Option
  alone with Left or Right on a Mac's keyboard sends the shell's
  own "back a word" and "forward a word" (`ESC b`, `ESC f`),
  whichever Option keys are Alt: Terminal.app, Ghostty and
  WezTerm keep the two so, and `ESC b` is what Alt+B sends. A
  key that does not type says Alt on every keyboard, as before
  (Alt+Enter is `ESC` and Enter). A
  named key with
  no form of its own (F13, a media key) sends whatever text the
  system gives with it, as in the old Flux. Each key's bytes are
  rows of tables in `constants.rs` (`CONTROL_KEYS`, `OLD_FORMS`),
  searched from the first row.
  `Paste` is a row of the action table, in the group `Edit`, with
  the old Flux's name, label and key: the leader and V (Cmd+V on a
  Mac, Ctrl+Shift+V on Linux). What a paste sends is said beside
  `key_bytes`, pure, in `paste.rs` (its marks and signs in
  `constants.rs`). `paste_bytes` is
  handed the text and whether the program asked for marks round a
  paste (mode 2004). Where it did, the text goes between
  `ESC [ 200 ~` and `ESC [ 201 ~`, its line ends as they were
  copied, with three characters first taken out of it, in one
  pass (`NOT_IN_A_MARKED_PASTE`): every escape (U+001B), the one
  character that means `ESC [` (U+009B), and every Ctrl+C
  (U+0003). With no escape left there is no end mark in the text,
  whole or in halves, and nothing for the closing mark to join
  with: left in, an end mark would end the paste early and the
  rest would reach the program as typed. Ctrl+C goes as some
  shells end a marked paste when one comes. Marked text with
  nothing left in it sends nothing. Where the program asked for
  no marks, each line's end, a line feed alone or after a return,
  is sent as one return, the key that ends a line: a program that
  reads keys raw takes a line feed as Ctrl+J, and for one that
  reads lines the PTY turns the return into a line feed. Nothing
  else is changed there, an escape neither. No text sends
  nothing. Both rules are Alacritty's (its `event.rs`, `paste`),
  with U+009B added, and both differ from the old Flux's, which
  took out the end mark alone, reading all the text again for
  each layer of marks nested in it, and sent a line feed as it
  was (its `Pane::paste`). (Both are Claude's, not yet read by
  Matt.) `paths_as_typed`
  writes copied files as the old Flux typed them to a program:
  each path with a backslash before every character that is not
  plain (a letter, a digit, a letter past ASCII, or one of
  `_ - . / , : @ % +`), and a space after each. A path that is
  not text, holds a control character or has no characters at
  all is left out and counted
  (`TypedPaths`' `left_out`); a `TypedPaths` prints only that
  count. How a path is quoted is no matter of keys: it sits here
  as a stand-in until the input box, which will quote a path by
  the quote open at its cursor, or dropped files need it, when it
  gets a crate of its own, which is Matt's to decide (Claude's,
  not yet read by Matt). `keyboard_report_bytes`
  (`keyboard_report.rs`) says what a program that asked to be told
  of the keyboard (mode 1004, "focus reporting") is sent: `ESC [ I`
  for `KeyboardReport::Gained` and `ESC [ O` for
  `KeyboardReport::Lost`. It is named for the keyboard, as the
  window's own gain and loss are, and is no focus of the mux's.
  Its public tests are `tests/flux_keys_tests/`, a file for each
  subject (`paste.rs` is a paste's bytes and files' paths,
  `keyboard_report.rs` the two reports; `alt.rs` is the table of
  what Alt sends, a row a key,
  on Linux's keyboard and a Mac's with each choice). The few left at the foot of `keymap.rs`, `chord.rs` and
  `key_bytes.rs` name what is not public: each platform's leading
  modifiers, `LATER_ACTIONS`, the table of named keys, a keymap's
  bindings, a chord's label or signs for a platform asked for, and
  that no key has two rows in the tables of what a key sends.
- `flux-mux`: tabs and panes, the model only, ported from the old
  Flux's (which was 12,000 lines; a piece comes over when its step
  does). A `Mux` holds every `Tab` in the sidebar's order and which
  is in front. A new tab goes to the end, comes in front, and starts
  in the folder of the tab that was in front; a closed tab gives way
  to the one that takes its place, else the new last; next and
  previous go round the list; 64 tabs is the most (`TabsFull`). A
  `Tab` has an id that outlives its place in the list, its panes,
  how its room is shared among them, and which has the focus; it is
  called by the pane in focus. A `Pane` is a place and no more: a
  `PaneId`, its own for as long as it is open and never used again,
  and the one fact every pane has, its folder, where its shell will
  start and what it is called by (`~`, the folder's name). What
  fills a pane (a shell, later a diff or a file) is not the mux's:
  that is kept outside it, by the id (Matt, 2026-12-20), in the
  engine's `Contents`. The old
  Flux's pane held its shell, its program and its activity, and
  none of that is ported here. How the room is shared is the old
  Flux's tree (`tree.rs`): a pane, or a split `Across` or `Down`
  into two sides that each are one of these, holding ids only. A
  split has a `ratio`, its first side's share of the room less the
  gap: even when made, and from a twentieth to nineteen twentieths
  once its gap is dragged (`divider.rs`, the old Flux's, with its
  tests). A `Divider` is a gap taken hold of (`Tab::divider_at`),
  named by the pane just before it and the pane just after, so it
  is the same gap while panes elsewhere change and `Gone` once
  those two have no split between them; it keeps how far into the
  gap the press was, so the gap does not jump to the pointer.
  `Mux::move_divider` gives that one split the ratio that puts its
  gap under the pointer, as far as leaves each pane the floor it is
  handed (a split inside a side keeps its own ratio, and sets that
  side's least), and says `Moved`, `Stayed` or `Gone`. A ratio is
  not saved: that waits for saved layouts.
  `Mux::split` cuts the pane in focus, of the tab in front, in half:
  the new pane goes on its right or below, starts in its folder and
  takes the focus. `Mux::close_pane` gives a closed pane's room to
  the other side of its split and the focus to the pane after it,
  else the one before; a tab's only pane takes the tab with it.
  `Mux::close_pane_by_id` closes any pane, of the tab in front or
  of one behind, by the same rule (`Tab::close`, which
  `close_pane` goes through too): the focus moves only if it was
  that pane's, a tab's only pane takes its tab with it, and an id
  no tab holds changes nothing. It is for a pane whose shell could
  not be started, as two more are. `Mux::holds_one_pane` says
  whether one pane is all there is, the only pane of the only tab.
  `Mux::put_back` puts the tab in front and the pane in focus back
  as they were: the tab named comes in front and the pane named is
  given its focus; a tab that has gone changes nothing, and a pane
  that is no longer that tab's leaves its focus where closing put
  it.
  The focus moves by `Mux::focus_toward` (`toward.rs`, the old
  Flux's rule: to the pane whose middle is nearest that way in the
  room given, a step sideways counting double, and of two as near
  the first) and by `Mux::focus_pane`, to a pane of the tab in front
  by its id.
  `Tab::pane_ids` lists a tab's panes as they lie, for whoever
  keeps something by a pane's id and has no room to lay them out
  in. `Tab::places` says where each pane is in a room, and `Tab::gaps`
  where the 14 points left between two sides are (a `Gap`: its rect
  and its `Axis`). A split is refused (`NoSplit`) where each half
  of the pane in focus, as the panes lie in the room given, would
  be under the floor it is handed: a pane too small to use is not
  made (Matt, 2026-12-21). A tab holds 32 panes at most, as a
  backstop: the old Flux held only a saved layout to that, and to
  128 in all, which is dropped here as the size refuses long
  before. The least a pane may be is its `floor` in every name (the
  old Flux's `PaneFloor`); `least` is what a side of a split works
  out to from it. Of Flux's crates it names only `flux-math`, and a
  test keeps it from naming the window, the GPU or the views.
  Its public tests are `tests/flux_mux_tests/`, a file for each
  subject, that test among them (`seam.rs`). Most of its tests stay
  at the foot of their files, as what they test is not public: the
  tree, a gap's drag, the nearest pane, a `Tab`'s own changes, and
  the number in a `PaneId` or a `TabId`, which most of `mux.rs`'s
  name.
- `flux-notices`: what Flux has to say for a few seconds, the rules
  only, ported from the old Flux's `notices.rs`. A `Notice` is one
  line of words and a `Tone` (a warning for a thing refused or
  failed, or information). `Notices` holds the one showing: `say`
  puts a notice up in place of any other, `current` gives the one
  showing at a moment, which is none once it has been up 4 seconds
  (`SHOWN_FOR`), `expire` takes down one whose time is up and says
  whether it did, and `deadline` is the next moment that changes
  what shows. It never asks the time: each of these is handed the
  moment, so its tests use made-up ones. The words are not its
  own: each error says its own (`NoSplit`, `TabsFull`), and the
  engine hands them over. Not ported yet, each with the step that
  needs it: a notice that waits its turn behind the one showing,
  and the question a second press answers. A toast and a notice
  are one thing, and "notice" is the word (Matt, 2026-12-21). It
  depends on nothing.
- `flux-color`: a color, four channels from 0 to 1, read from and
  written as `#rrggbbaa`, or made of three bytes as a program names
  one (`from_rgb`) and given back as three (`to_rgb`: each channel
  as its nearest byte, and how opaque it is left out). It depends
  on `flux-math`. Themes use it.
  The draw list uses it. A theme does not depend on the draw list.
- `flux-palette`: the colors a program on a terminal can ask for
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
- `flux-font`: the font a view asks for, and the terminal's cell. A
  `Font` is a `Face`, a size in points, a `Weight` (`Regular`,
  `Semibold` or `Bold`) and a `Slant` (`Upright` or `Italic`). A
  `Face` is a family and no more: `Ui`, that of Flux's own screens,
  and `Mono`, the terminal's, which the settings name. The
  terminal's four looks are its face at two weights and two slants.
  `Font::ui` makes a font of Flux's own screens, upright. The match
  on `Face` in the renderer is exhaustive. A header and a row are
  one face at two sizes. `Measure` is what a view asks before it
  draws, as it lays text out and never shapes it: a line's width in
  points (`width`), the terminal's cell (`cell`), and how tall a
  line's box is (`line_height`). The cell is asked by size and not
  by `Font`: every weight and slant of a monospace family is one
  width, and the font of Flux's own screens has no cell, so there
  is no face to ask it of and no `None` for a caller to handle. A
  line's height is asked of the measurer and not of the `Font`: in
  the terminal's face it is the cell's height, which turns on a
  setting a `Font` does not hold; in `Face::Ui` it is the size
  times `LINE_SPACING`, 1.3, the old Flux's, and the rasterizer
  uses the same number. The trait says both itself, so no measurer
  writes the rule again. A `CellSize` is one character's room, in
  points: a whole number of pixels each way at the scale it was
  measured at. `CellSize::fit` says how many whole columns and rows
  a room holds (`flux-math`'s `GridSize`): none where the room is
  smaller than one cell or the cell has no size. A room a
  thousandth of a cell short of one more still holds it
  (`FIT_SLACK`): a room of whole cells, turned from pixels to
  points, divides to a hair under the count. `CellPixels` is a
  second trait, beside `Measure` and no part of it: `cell_pixels`
  says the terminal's cell at a size in the whole pixels it is
  drawn with (`flux-math`'s `PixelSize`), for a shell's PTY and
  for nothing that lays out or draws. A view is handed a
  `&dyn Measure`, so it cannot ask. It is here and not the
  engine's own so that one made-up measurer of the tests says the
  cell both ways. A `TerminalFace` is
  what the renderer is told of the terminal's font when it is made,
  the two things a `Font` does not hold: the family's name, and how
  far apart its lines are as a multiple of the size. Loading the
  font stays in the renderer. Of Flux's crates it names only
  `flux-math`.
- `flux-drawlist`: what a view asks the renderer to draw. A `DrawList`
  holds colored rects, lines of `Text`, `Icon` names and grids of a
  terminal's cells, in points, in the order added. `Text` holds a
  `Font` and a `Color`. An
  `Outline` is a stroke just inside a rect. An `Icon` is a name
  (`PanelLeft`, `Plus`, `Search`,
  `SquareTerminal`); the renderer maps the name to Lucide's SVG.
  A `CellGrid` (`cells.rs`) is a terminal's cells as one item: where
  the top left of row 0, column 0 is, the size of the terminal's
  font, its rows and its fills. It is one item, and not a row an
  item, as a cell is a whole number of pixels: only the grid as a
  whole can be put on the screen's pixels, and a view, which does
  not know the scale, could not keep rows it placed in points a
  whole cell apart. A `CellRow` says which row it is and holds its
  cells; a `Cell` says its column, what it draws (`CellText`: a
  character, or a cluster, the few code points that draw as one,
  shared so a copy of it copies no letters), its color, its weight
  and its slant. A row or a cell that draws nothing is not in its
  grid. Each character is drawn in its column's cell, never where
  the font would have moved the pen. `Cell::new` takes a `char` or
  a cluster's `&str` and is regular and upright; `bold()` and
  `italic()` give the cell back changed. A cell is made that way
  and not field by field, so a field a later step adds (a line
  under it) changes no cell already written. `within(columns)`
  keeps its ink to that many columns from its own: two for a wide
  character, one for a wide one that has lost its second cell. A
  letter says nothing, and may lean past its cell (Claude's, not
  yet read by Matt). A `Fill` is a color on some columns of one row (a
  cell's background, a cursor, later a selection), made by
  `Fill::new`. Which part of those columns it colors is its
  `FillKind`: all of them (`Whole`, what `Fill::new` makes), a
  line along their foot (`Foot`), a line down their left edge
  (`LeftEdge`), or a line round them with the middle left clear
  (`Border`); `of_kind` gives the fill back as another. Each of
  the three lines says how thick it is (`thickness`), in points
  as every length of a draw list is: how thick a line is, is a
  look, and so its view's to say, and the next lines to come
  (under text being composed, under underlined text) will each
  say their own. Whoever draws it makes that whole pixels of the
  cell's own. A cursor is such
  a fill, and no rect of a view's. A fill is drawn under the
  grid's characters, or over them where it asks to be
  (`over_text`): the fills under, then every character, then the
  fills over, each in the order added, a later one over an
  earlier. Which side is a fact of the fill and not of its kind,
  and its view's to say.
  (Claude's, not yet read by Matt. The old Flux drew its
  underline cursor over the letter too.) Whatever must line up with
  cells is the grid's and never a rect of the view's: a rect is
  placed in points, and its edge can fall a pixel off a cell's.
  `DrawList::clip` takes a rect and a closure: whatever the closure
  adds shows only inside the rect, and inside another clip only
  where the two overlap. A closure, and not a clip set and later
  unset, so none can be left on for what is added next. Each item
  keeps the rect it shows inside, worked out when it is added
  (`clipped` gives each item with its own), so whoever draws the
  list has one rect for each thing and no nesting to work out.
  Clips that share nothing leave a rect with no size, and what is
  added in it shows nowhere.
  Views depend on this and on `flux-font`, not on the renderer. The
  renderer walks the list and never sees a view.
- `flux-cells`: what one cell of a terminal's screen holds, a row
  of them, and the cursor among them, as the old Flux's
  `flux-types` had its `cells.rs`. A
  `Cell` is one character and how a program asked for it to look,
  with private fields. It is made by `Cell::new`, in the default
  colors and with no mark, and changed by methods that give the
  cell back: `with_foreground`, `with_background` and `with`, which
  takes a `Mark`. Each is read back (`character`, `foreground`,
  `background`, and `has` for a mark), so what a later step adds
  changes no caller. A color is the program's word and not a color
  to draw (`CellColor`, `color.rs`): `Default`, one of the 256 by
  its number (`Indexed`), or a red, a green and a blue (`Rgb`).
  There is one way to say a color: red asked for by its name
  (`CSI 31 m`) and color 1 of the 256 are one color, and compare
  equal. `Ansi` is names for the first sixteen (`ALL` of them in
  order, each one's `number`, and `color`, or `CellColor::from`,
  which makes the color of it), for whoever writes a color by hand
  and reads it better by name: no cell holds one. What a color is
  drawn as is the theme's to say, by whoever draws: this crate
  names no theme, so a theme changed later recolors what is
  already on screen. A `Mark` (`marks.rs`) is one thing a program
  asked of a cell's text besides its colors, a value: `Bold`,
  `Italic`, `Dim`, `Inverse` (its two colors swapped) and `Hidden`,
  with `ALL` of them, so whoever has a table of marks (the screen's
  flags, the test card's names) holds a `Mark` in it and no
  function. A cell's marks are bits of one byte, private, so a
  cell is 16 bytes, where one character was 4. Underlines, a line
  through, blinking and a link are not a cell's yet.
  A cell's two colors and its marks are one value besides, a
  `Style` (`style.rs`), with private fields: `Cell::style` gives
  it, `styled` gives the cell back in another, and a `Style` says
  its `foreground`, its `background` and whether it `has` a mark.
  It is what a stretch of text in one look holds once
  (`flux-blocks`' `Span`), where a row holds it cell by cell. The
  default is a plain cell's. It says nothing of a cell's character
  or its kind. A cell holds its look as that one value, beside its
  character and its kind, and its color and mark methods hand on
  to it: so `styled` leaves out no part of a look, one added later
  among them.
  A cell also says what it is of a wide character (`kind`, a
  `CellKind`, `kind.rs`; `of_kind` gives the cell back as another):
  `Ordinary`, which is what `Cell::new` makes; `Wide`, the first
  cell of a character two columns wide, which holds the character;
  `WideSpacer`, the blank after it, which is that character's
  second column; and `EdgeSpacer`, the blank a screen leaves in a
  row's last column where a wide character did not fit and went to
  the next row. The two spacers are told apart as they go two ways
  when a line is wrapped at another width: the first goes with its
  character wherever that goes, and the second is the wrap's own
  and is at no other width. Neither is a character of its line's
  text. A spacer is the space it holds, blank or not as any space
  is. A `Wide` with a `WideSpacer` after it is one whole character.
  One whose second cell was erased, or pushed past the screen's
  edge, is cut: it has its one cell. `wide.rs` is the one place
  that says so, over a row's cells: `is_whole`, asked of the cells
  from the character on, and `columns_of`, the columns of the
  character over a column. `Row::trimmed`, the lines kept
  (`flux-blocks`) and the views ask it. (That the rule's home is
  here is Claude's, not yet read by Matt.)
  `Cell::BLANK` is the space. `is_blank` says a cell draws
  nothing: a space on the default background with no mark a space
  shows. A space with a background of its own is a part of a
  colored bar, and a space with its colors swapped stands on the
  text's color: neither is blank. A space's foreground and its
  other marks show nothing, and such a space is blank. A hidden
  character is not: it is still there. `shows_its_character` says
  whether a cell's character is drawn: not a space's, and not a
  hidden one's. Which marks a space shows and which keep a
  character from being drawn are said once, beside the marks
  (`Mark`'s two private matches, with every mark named), and both
  questions are asked of the cell: `is_blank` by whoever trims a
  row, `shows_its_character` by whoever draws. A mark added later
  (a line under the text) stops the build there, in the one place.
  A `Row` is one line's cells
  from its first column, as many as were written: it may be shorter
  than the screen is wide. `Row::trimmed` makes one of a line's
  cells as far as the last that is not blank, so a bar that runs to
  the screen's edge is kept whole. The blank after a wide
  character is kept with it though it is the row's last cell: it
  is half of what the program wrote, and a row's cells do not
  turn on what color that half is in. `Row::from` makes one of a
  line of text, a cell a character. A row says whether its line
  goes on in the row after it (`wraps`), as text that met a
  screen's edge does. Every way of making a row makes one that
  ends its line, and `wrapping` gives the row back as one that
  goes on, as `with` gives a cell back: `Row::new(cells).wrapping()`
  is every cell it was handed, with none trimmed. A blank at the
  end of such a row is a space in the middle of its line, and
  trimmed it would be gone from it. So a row that wraps is as
  many cells as the screen was wide when it wrapped, and whoever
  joins rows into a line needs no width told beside them. The
  blanks draw nothing,
  so nothing drawn turns on it. A `Cursor` (`cursor.rs`) is where
  a program's cursor is and how the program left it, a value with
  private fields: its column and its row on the screen in front,
  whether the program shows it (`shown`), and the shape the
  program asked for, if it asked (`asked`, a `CursorShape`:
  `Block`, `Underline` or `Bar`). It is made
  by `Cursor::at`, shown and with no shape asked for, and changed
  by `hidden` and `asking`, which give it back. `on_row` gives it
  back on another row, as it was otherwise: a pane that draws
  rows above its screen's own draws the cursor that many rows
  down (`flux-terminal`). Whether a shape
  blinks is not said: blinking is not built. It is here, and not
  a type of each crate it passes through as `Modes` is, as a
  `Row` is: the screen makes it, the frame carries it and the
  views read it, each the same four facts. It depends on nothing,
  and a test
  keeps it from naming the window, the GPU, the views or the engine
  (`tests/flux_cells_tests.rs`, with its other public tests).
- `flux-paneframe`: what one pane's shell shows at a moment, as a
  value. A `PaneFrame` is the screen's size in cells (`flux-math`'s
  `GridSize`) and its rows in view, top first (`flux-cells`' `Row`):
  whoever draws one needs nothing else of the shell, and a test
  makes one by hand. The rows in view are not all the screen's
  own: where the screen has room, the first of them are lines
  kept from above it, and the cursor's row is counted from the
  frame's top (`flux-terminal`, "The frame"). A frame says
  nothing of which rows are which. A frame of a view scrolled to
  between two rows says how much of its first row is off the
  view's top (`scrolled_off`, a `flux-math` `RowPart`, none
  unless `with_scrolled_off` says), and holds one row more than
  its screen has, as that much of the row after the last is in
  view. That rule is said once, by the frame: `rows_drawn` gives
  how many rows are drawn of a screen of so many with a part off
  its top, for whoever makes a frame, and `drawn` gives a
  frame's own columns and rows drawn, for whoever draws one. It
  also holds the program's cursor
  (`cursor`, a `flux-cells` `Cursor`, or none): `PaneFrame::new`
  makes a frame with none, as what stands where a shell could not
  be started has no program, and `with_cursor` gives the frame
  back with one. A `Latest` is what a shell gives each time it
  is asked, one value: the frame, and whether the shell has ended
  (`ended`, true at the take after its end and at every take
  after), so that what happened since the last asking comes with
  the frame it belongs to. A title and a bell are fields added
  later. Its frame is an
  `Option`: none says the screen shows what the last frame given
  did, so a shell with nothing new copies no rows. It also says
  what the shell's program has asked for (`modes`, a `Modes`:
  `app_cursor`, the arrows in their application form; `in_front`,
  which `Screen` is in front, the crate's own enum; `mouse_reports`,
  whether it asked to be told of the mouse; `alternate_scroll`,
  whether the wheel is arrows on the alternate screen;
  `bracketed_paste`, whether it asked for marks round a paste; and
  `focus_reports`, whether it asked to be told of the keyboard
  gained and lost), at
  every take, with a frame or with none: whoever holds the pane
  keeps the last and turns a key into bytes by it, and says where
  a turn of the wheel goes, on the thread
  that draws, with nothing asked of the shell. `Modes::default()`
  is what a new screen has, the wheel as arrows on. `Modes` is this
  crate's own type and not the encoder's `Asked`, so this crate
  names no `flux-keys`, and not the screen's, so the views name
  no screen. Of Flux's crates
  it names only `flux-cells` and `flux-math`, and a test keeps it
  from naming the window, the GPU, the views or the engine
  (`tests/flux_paneframe_tests.rs`, with its other public tests).
- `flux-screenbuffer`: the screen a program can reach, fed bytes:
  the grid it writes on, the modes it sets and the alternate screen
  behind it. The only crate that names `alacritty_terminal`, and no
  type of that library or of its parser is in the public API. The
  parser, `vte`, is reached as the library hands it on
  (`alacritty_terminal::vte`) and is named in no manifest. It is
  pure: it reads no clock, file or environment and starts no
  thread, so the same bytes give the same screen. It uses neither
  the library's `tty` nor its event loop. Of Flux's crates it names
  only `flux-cells` and `flux-math`. There is no trait over it: it
  is a value, and a test feeds a real one.
  `TERM` and `COLORTERM` (`constants.rs`) are what a program on
  this screen is to be told the terminal is, `xterm-256color` and
  `truecolor`, the old Flux's. They are written once, here, beside
  what answers a program that asks what the terminal is, so the
  two cannot come to disagree. `flux-terminal` and
  `flux-shellsession` hand them on, so whoever starts a shell
  names neither this crate nor the library.
  A `ScreenBuffer` is made at a `GridSize` and told a new one
  (`resize`, which gives back the rows the new size moved past
  the bound on what is kept, below); it gives its size, its rows
  (`rows`: a `flux-cells`
  `Row` for each row of the screen in front, top first, each as far
  as its last cell that is not blank, `Row::trimmed`, but for a
  row whose line goes on in the next, which is whole and says so,
  `wrapping`. That a wrapped row is handed out untrimmed, and so
  that a `PaneFrame` now holds such rows of the screen, blanks
  and all, is Claude's, not yet read by Matt: nothing drawn
  changes, as a blank draws nothing) and which
  `Screen` is in front (`in_front`: `Main` or `Alternate`). A size under the
  library's least is held at two columns and one row (`size.rs`),
  and `size` says the size the screen really took: whoever tells a
  PTY its size must tell it that one.
  `cursor` says where the cursor of the screen in front is, a
  `flux-cells` `Cursor` (`cursor.rs`): the cell the next character
  goes in, by column and row of the screen; whether the program
  shows it (`CSI ? 25 h` and `l`); and the shape it asked for
  (`CSI n SP q`: 1 and 2 a block, 3 and 4 an underline, 5 and 6 a
  bar), or none. The place is the library's own. After a character
  in the last column it is still the last column: the library
  wraps only when the next character comes, and the cursor is
  never past the screen's edge. Each screen has its own place, and
  leaving the alternate one puts the main screen's back; hidden or
  shown and the shape are one for both. `CSI 0 SP q` and a full
  reset take the asking back. The library does not say whether a
  program asked: it gives the shape of its own settings where none
  did. So it is handed a shape no sequence can set as that default
  (`SHAPE_NOT_ASKED` in `constants.rs`, its hollow block), and
  that shape read back is "none asked for". Two things besides a
  shape's sequence would else read as an asking, and tests hold
  that they do not: turning blinking on or off (`CSI ? 12 h`, `l`)
  and asking whether it is on. Whether a shape blinks is not
  read: a blinking shape is its steady one. A place on no screen,
  or the library's word for a hidden cursor as a shape, is an
  error in the log, and the cursor is taken as at 0 or as asking
  for none. Each is said once a screen (`NoSuchCursor`), as a
  color no program can ask for is, and by the one guard
  (`said_once.rs`, `SaidOnce`): the cursor is read at every
  frame, as the rows are.
  `modes` says what a program has asked for that outlasts the
  bytes that asked (`Modes`, `modes.rs`, the screen's own type),
  each read from the library's own mode bits: `app_cursor`, the
  cursor-key mode (DECCKM, `CSI ? 1 h` and `l`); `in_front`, the
  screen in front; `mouse_reports`, whether it asked to be told of
  the mouse in any of the three ways (`CSI ? 1000 h`, `1002`,
  `1003`: how a report is written, `1006`, asks for none); and
  `alternate_scroll`, the wheel as arrows on the alternate screen
  (`CSI ? 1007 h` and `l`); `bracketed_paste`, marks round a paste
  (`CSI ? 2004 h` and `l`); and `focus_reports`, to be told of the
  keyboard gained and lost (`CSI ? 1004 h` and `l`). The wheel as
  arrows is on where no program
  said: it is the library's default (`TermMode::default`), and
  xterm's is off. The recorded vim asks for the last two while it
  shows, and takes them back as it leaves. `Modes::default()` is what a new screen has. Each
  mode is said for both screens, and a full reset takes them
  back. The Kitty
  keyboard protocol is off (the library's `kitty_keyboard`): a
  program that pushes flags changes nothing, and one that asks
  (`CSI ? u`) gets no answer, so it takes the terminal as having
  none. It is not one switch to turn on: the library keeps every
  set of flags pushed, and at the 4,096th push it panics (seen: a
  test with the switch on). The step that turns it on (T6c) must
  hold a program to fewer, as the old Flux did (32, counted for
  each screen by its own parser, the pushes past that popped), add
  the three flags to `Modes`, and tell of each answer.
  Bytes come in one way, `feed`, which gives a `Feed` (`feed.rs`):
  a stepper that holds the screen for as long as it lives. Each
  `step` feeds the screen up to and including the last byte of the
  next thing that happens in the bytes, and no further, and gives
  that thing (`Happened`); until the step after, `Feed::screen` is
  the screen as it was at that byte. Nothing else can read the
  screen or feed it while a `Feed` lives, which the borrow checker
  holds, so nobody is told of a thing with the screen behind it or
  ahead of it. The things one sequence holds (a clear and a switch
  in one set of modes) are told one after another with the screen
  at that sequence's last byte. Whoever is told can read the screen
  at a thing, and can lift the rows that have left its top
  (`Feed::lift`, below) or, at a mark, those still on it, and no
  more: it cannot stop there, as
  nothing gives the bytes not yet fed. It is a stepper and not a
  function called back so that the one who is told is the one who
  lifts, between two steps, with the screen in its hands. The feed
  also stops where no thing happened, to say that rows wait
  (`Happened::RowsWait`, below). A `Feed` let go before its end still feeds every byte,
  and says so as an error in the log: what happened in them was
  told to nobody.
  Two parsers read the same bytes. Flux's own (`finder.rs`, the
  parser with Flux's `Perform`) reads first and stops at the last
  byte of the first sequence it finds something in; the library is
  then fed that far; then what was found is told (`tell.rs`), the
  screen's answers first. Both parsers keep their place from one
  feed to the next, so bytes split anywhere tell the same things
  with the same screens as bytes fed whole. The library drops every
  OSC it has no use for, a shell's marks among them, and says
  nothing of a clear or a batch: that is why Flux reads them
  itself. Each rule of the finder is the library's own, read from
  its source, as what is found must be what the library then does.
  What happens (`happened.rs`, shown in the log by kind and length
  and never by its bytes):
  `Osc`, every OSC, with nothing read into it and whether or not
  the library knows it: its payload, and how it was ended (`OscEnd`:
  `Bell` or `St`), as an answer made from one ends as the question
  did. The payload is what the parser gives, its parts joined by
  the `;` it took out (`OSC_BETWEEN_PARTS`, public, so whoever
  takes a payload apart splits it by what it was joined by, as
  `flux-terminal` does), and that is not always the bytes as sent. A
  control character inside an OSC is left out (a line feed or a
  tab in a title); a delete is kept. An OSC cut short by a cancel,
  a substitute or an escape that begins something else is told as
  if it were whole, ended by `St`: the parser says only whether a
  bell ended it. An OSC ended by ST is told at the escape of
  `ESC \`. The parser keeps 16 parts of one and drops what follows
  with no word, so an OSC that comes with 16 parts or more is told
  as `OscNotWhole` (`TooManyParts`) and not told cut short, and
  one past 2 MiB is `OscNotWhole` (`TooLong`). That bound is on
  what is told: built as an app the parser itself keeps an OSC of
  any length (its 1024-byte bound is for builds without `std`),
  which a later step must bound.
  `Cleared`: `Screen` at an erase of the whole screen (`CSI 2 J`)
  and at the 132-column mode set or reset (`CSI ? 3 h`, `l`), which
  the library answers by clearing; `Scrollback` at `CSI 3 J`. An
  erase of part of the screen is no clear.
  `Reset` at `ESC c`, after a `Switched` to the main screen if the
  alternate one was in front.
  `Switched`, only when the screen in front changed: the library
  knows mode 1049 and neither 47 nor 1047, which it ignores, so
  those two switch nothing and tell nothing (a test holds it to
  that).
  `Batch`, `Began` and `Ended`, at mode 2026 set and reset. The
  library knows no DCS form of it. Its parser would hold a batch's
  bytes back itself, on a timer that reads the clock; it is handed
  a timer that is never pending (`never_holds.rs`), so every byte
  reaches the screen as it is fed. The hold is not built: it is
  for whoever is told.
  `Replied`: what the screen answers the program, as bytes, in
  order, none dropped, and written nowhere by this crate. An
  answer is one of the things told, in its place among them, and
  not kept in a list of its own: a color question is answered
  from its OSC by whoever is told (`flux-terminal`), and that
  answer must leave in order with the screen's own. The
  library hands its answers to a listener (`listener.rs`, which
  names every event the library can send), and the feed stops at
  each sequence the library may answer (what the terminal is, a
  status, the cursor's place, a mode's state, the screen's size in
  cells), so an answer is told with the screen at its question. An
  answer found at any other stop is still told, with a warning. A
  question about a color is answered by nothing here, as the
  screen holds no colors. The library sends its own word of one
  to the listener (`ColorRequest`), which leaves it, on purpose:
  the question is told as its OSC, as any OSC is, and whoever is
  told answers from that, so an answer from the screen too would
  be a second one. A question about the size in pixels is not
  answered yet: the screen is not handed a cell's pixels.
  `RowsWait`: no byte's doing, and the one thing told that is not
  in the bytes. It says that rows above the main screen go, the
  oldest first, unless they are lifted now, before the next step
  (below, the rows kept). It falls where the room runs out, which
  turns on how the bytes were split, so bytes split anywhere tell
  the same things in the same order, this one left out. (That it
  is told as a `Happened`, though no byte made it, is Claude's,
  not yet read by Matt: the feed's one stepper then says all
  there is to act on, and the terminal's switch has an arm for
  it that the compiler asks for.)
  A wide character is in its first cell with a blank in its
  second, so a cell's place in its row is its column. Each cell
  says which it is (`flux-cells`' `CellKind`, from the library's
  flags: `KINDS` in `constants.rs`): the character's cell, the
  blank after it, or the blank the library leaves at a row's edge
  where a wide character did not fit. The library puts that last
  one in and takes it out as it wraps a line again. The blank
  after a wide character that ends its line stays with it, on a
  colored background and on the default one (`Row::trimmed`). A
  row says whether its line goes
  on in the next (`rows.rs`, `wraps`): the library says so in the
  row's last cell, and reads it nowhere else when it wraps the
  lines again, so what a row says is what the library then does.
  It wraps only when the next character comes, so a row just
  filled does not wrap yet. A mark that
  combines with a letter is not in the row yet: a `Cell` holds one
  character.
  A cell has the colors and the marks the library's cell has
  (`style.rs`), each as the program asked: its foreground and its
  background (the library's `Foreground` and `Background` are
  `Default`; each of its sixteen names is the `Indexed` color of
  that number, as a number is; three bytes are `Rgb`), and its
  marks from the library's flags (`MARKS` in `constants.rs`, a
  flag against a `flux-cells` `Mark`). The library reads a color
  written with colons as it reads one with semicolons
  (`38:2:r:g:b`, `38:2::r:g:b`, `38:5:n`). Its other names for a
  color (the cursor's, a dim one of each) are for whoever draws
  its cells, and no sequence puts one in a cell: one found there
  is an error in the log, and the cell is in the default color.
  It is said once a screen, by the first such cell (`Unasked`, a
  `Once` the screen holds): the rows are read at every frame, and
  a line for each cell each time would be thousands a frame.
  Where the library's cell and Flux's meet, here, the library's
  is imported as `LibraryCell`.
  The library's erase leaves blank cells with the background a
  program has set and nothing else of its style (its
  `Cell::reset`), so a bar erased to the screen's edge is cells
  that are not blank, and its row runs to the edge. A tab's cell
  is a blank that keeps its colors. Underlines, a line through
  and a link are left in the library's cell. The colors are the
  program's words only: a program that sets the palette itself
  (OSC 4, 10, 11) is told as any OSC is and changes nothing, as
  the sixteen and the default colors are the theme's. One that
  then asks what a color is is answered the theme's, which is
  what is drawn (`flux-terminal`).
  The main screen keeps the rows that leave its top, up to 2,000
  of them (`HISTORY_ROWS`, the library's history). Nothing scrolls
  to them: `rows` gives the screen's own rows and never one kept
  above it. What they are turns on who holds the screen. Where
  nobody lifts, they are kept so that a screen made larger shows
  them again, as a plain terminal does. Where a caller lifts
  (below), they are the rows that wait to be lifted, and the bound
  is how many can wait. `flux-terminal` lifts, so in a pane they
  are the second. The bound is what a new size can take
  back, and has nothing to do with `[scrollback] lines`, which is
  how many lines the terminal keeps of what it lifted: a screen
  of 100 rows by 400 columns,
  every row full, is 2,000 rows in a pane 20 columns wide. The
  library makes the rows as they leave and not before, a thousand
  at a time, so a bound under a thousand would save nothing. A
  row is 32 bytes and 24 more for each column: with all 2,000
  kept, 3.9 MB for a pane of 80 columns and 24 MB for one of 500.
  Past the bound the oldest row goes: with no word where nobody
  lifts, and never before whoever lifts was told.
  `lift` (`lift.rs`; `ScreenBuffer::lift`, and `Feed::lift` inside
  a feed) takes the rows above the main screen out of the library
  and gives them, oldest first, as `flux-cells` `Row`s, with their
  cells, colors, marks and kinds. To lift is to move: the library
  holds none of them after, no row is in two stores, and a larger
  screen shows nothing of what was lifted. So both lifts are
  `#[must_use]`: a result dropped is rows in no store. Every row
  given is older than the thing told last and newer than every
  row given before.
  `above` reads the rows that wait and takes none: the newest of
  them, as many as asked for at most, oldest first, as a lift
  would give them. After a lift they are the start of the line
  that goes on onto the screen, and whoever draws lines above the
  screen draws these between the two. None with the alternate
  screen in front.
  What a caller is given, by a lift or by a new size (below), is
  this and no more. The rows come oldest first. Every line given
  is whole but, it may be, the last: its last row then says that
  it wraps, and the rest of that line comes with a later lift or
  a later new size. So whoever joins rows into lines always holds
  one line not yet ended. A line is given open in two cases. In a
  feed, a line with 1,000 rows or more above the screen
  (`LINE_ROWS_HELD`, half the bound) is given a thousand rows at
  a time, counted off from its first row, so what is given of it
  does not turn on when the lift was asked for, and bytes split
  anywhere give the same rows. And a new size gives whatever it
  moved past the bound, at the width of that moment and cut where
  the bound fell: so the pieces of one line may be of two widths,
  each row as wide as it says. Short of those two, the rows of a
  line that goes on onto the screen stay, so that the library
  wraps that line again with the screen at a new width, and a
  taller screen takes them back. (That a line is ever given open
  is the design's, `shell-design.md`, restated here; that it is
  cut at half the bound is Claude's. Neither is read by Matt
  yet.)
  Nothing is lifted while the alternate screen is in front: it
  keeps no row, and the main screen's wait behind it until it is
  back. `CSI 3 J` and a full reset empty the rows that wait,
  lifted or not, as a program asked for that: it is told after,
  as any clear is.
  At a shell's mark rows are taken that are still on the screen
  (`on_screen.rs`), by two verbs that only a `Feed` has, as a mark
  is acted on at its own byte. Both give the rows that wait, all of
  them, and then the screen's own from its first, as a lift gives
  them. `lift_above_cursor`, for a command's start, takes the rows
  above the cursor's: that row becomes the first, with what is on
  it and under it, and the cursor keeps its column. `lift_all`,
  for a command's end, takes them down to the lower of the
  cursor's row and the last with anything on it, and leaves the
  screen empty with the cursor at its top left. A cursor at the
  first column of an empty row is where the next thing goes, and
  that row is not given. Both give none (`None`, and not an empty
  list) with the alternate screen in front, and touch neither
  screen. Nothing calls them yet but tests.
  The mark is a line's end: the last row given never says it
  wraps, and is trimmed, though its line went on onto the
  cursor's row, which now begins a line. A line an earlier lift
  gave open may have no row left to give: whoever holds it ends
  it at the mark all the same.
  What the program set is as it was: modes, origin mode, scroll
  region, colors, tab stops, the cursor's shape. The cursor is at
  the screen's first row though that be outside the region: line
  feeds then go down to the region's foot before it scrolls. A wrap
  still owed goes with the cursor's row where that stays, and is
  gone where it was taken. A saved cursor (`ESC 7`) stays on its
  row, and where that was taken is held at the first row in its
  column, owing no wrap. A program that asked where its cursor is
  before a mark, and goes there by number after it, is off by the
  rows taken.
  Nothing taken is left in the library, `lost` and the bound are as
  they were, and the rows that come in at the foot are plain blanks
  whatever colors are set. How is said in `on_screen.rs`, with a
  fault of the library's that a program's own erase still meets: a
  row blanked in a color and then made wider keeps it. (The two
  verbs, their names, `None`, what becomes
  of a saved cursor and of a wrap, and which row is not given are
  Claude's, not yet read by Matt.)
  The library has no verb that takes its oldest rows. They are
  read through its grid, a row above the screen being the grid
  at a line under nought, each read a sum and a turn round a ring.
  They are taken out by the bound: told a lower one, the history
  lets go of its oldest rows down to it (`Grid::update_history`,
  which is how the library itself empties the history), so the
  bound is told the rows that stay, and then what it was. That is
  a count changed, and rows freed only once more than a thousand
  lie unused. The bound has one owner, `bound.rs` (`Bound`):
  whether it is in its place or out of the library's way, the
  library's settings it is a part of, and the one way the library
  is told of it, `Term::set_options`, which reaches the main
  screen's grid whichever screen is in front, as the grid's own
  `update_history` does not. The lift, a new size and the feed
  all ask it, and nothing else tells the library a bound. Out of
  the way it is `NO_BOUND`, two to the thirtieth rows: more than
  a machine holds, and a number the library's arithmetic keeps,
  which makes an `i32` of how many rows are kept. What a lift
  costs is the copy of each cell: all 2,000 rows at 80 columns
  take about 13 ms in a build for tests and about 1 ms in an
  optimized one (the `lift_time` example prints it; no test reads
  a clock).
  So that no row goes past the bound before whoever lifts was
  told, the feed shows the library no more bytes at once than
  there is room for the rows they could move, and where there is
  not room it first says that rows wait (`room.rs` is the rule).
  One byte moves one row off the top at most: a line feed does,
  and a character that wraps, which wraps once. Four sequences
  move more rows than they have bytes, and Flux's parser finds
  them (`Found::MayPush`, with a `Pushes`, the finder's word for
  what the sequence says; what that comes to in rows on a screen
  of a size is `room.rs`' to say, `most`): `CSI n S` and `CSI n M`, n rows and no
  more than the screen has; `CSI 2 J`, the screen's rows; and
  `CSI n b`, which types the last character again n times, a row
  for every half a row's columns of them, as wide characters fill
  a row with half as many. Such a sequence moves its rows at its
  last byte, which is shown by itself. The rule, with W rows
  waiting and so room for 2,000 less W: what can move no more
  rows than there is room for is shown. Else, where W is 1,000
  or more, rows are said to wait: a lift then takes some. Else a
  lift may take none, as all that wait may be rows of the one
  line that goes on, and to ask would be to ask for ever: of
  plain bytes as many are shown as there is room for, which is
  over a thousand, and a sequence that may move more rows than
  that is shown with the bound out of its way, and rows are said
  to wait straight after it. Whoever lifts each time it is told
  loses no row, whatever the bytes and however they are split.
  Whoever is told and does not lift is told once a feed, and is
  then shown the rest as it always was: the oldest rows go past
  the bound, and its screen is the one it always had. They go
  with the bound out of the way and put back after each piece
  shown (`Next::ShowAndLose`), so that the screen can count them:
  `lost` says how many rows have gone past the bound unlifted
  since the screen was made. For whoever never lifts that is
  every row past the bound, as it always was. For whoever lifts
  each time it is told it is none, and the terminal says a count
  that is not none as an error (`flux-terminal`). The rows a new
  size gives back are not counted: they were given. The rule
  takes the most a byte could do, so rows are often said to wait
  with room still left.
  A new size moves rows too, with no feed to stop and nobody to
  tell first. So `resize` has the bound out of the library's way
  while it works, and gives back the rows the new size moved
  past it, oldest first, taken out of the screen as a lift takes
  them: it is `#[must_use]`, as those rows are then in no store
  but the caller's. Whoever drops them has the screen it always
  had, as the library dropped those rows itself. `flux-terminal`
  keeps them. They are whatever went
  past the bound, so the last may be a row of a line whose rest
  still waits above the screen (above, what a caller is given).
  Whoever lifts does so after each new size too, for the whole
  lines the new size left waiting. New rows and new columns are
  told one after the other, the rows first, as the library does
  them, and the rows past the bound are taken out between the
  two: so the lines above the screen are wrapped from where they
  always were. Nothing is set aside in the screen.
  Behind the alternate screen the main one is out of reach: the
  library gives the grid in front and no other, so its rows can
  be neither given, lifted nor counted there. A new size there
  gives back nothing, and the bound stays out of the way until
  the main screen is back, when rows are said to wait straight
  after the switch; whoever does not lift then is told once more
  by the next feed, and has them from the next new size. One
  thing follows for whoever never lifts (Claude's, not yet read
  by Matt): a main screen made narrower and then wider behind
  the alternate one keeps rows the bound would have cut, as
  nothing cuts them until it is back in front and a byte is fed.
  Its own rows are the same.
  One blank row comes of the library's erase where nobody would
  look for it: `CSI 2 J` on a screen with nothing on it moves
  one blank row off the top where no row is kept above it, and
  none where one is. Whoever lifts is given it, and as lifting
  empties what is kept, how many such blank rows come of erases
  of an empty screen turns on when the lifts were. No written
  row turns on that.
  The library keeps whatever it moves up from the main screen's
  first row, and asks nothing of why. Output goes past the
  screen's foot, or past the foot of a scroll region that starts
  at the first row (a row that leaves a region that starts lower
  is gone). Rows are scrolled up (`CSI S`), or lines deleted
  (`CSI M`) with the cursor on the first row. The screen is made
  shorter, or narrower. Or the whole screen is erased
  (`CSI 2 J`), which the library does by moving its rows, down to
  the last with anything on it, off the top: what was erased is
  kept, and a taller screen shows it again. `clear` on a Mac
  writes `CSI 3 J`, `CSI H` and then `CSI 2 J` for
  `xterm-256color` (its `/usr/bin/clear` was run and its bytes
  read; the terminfo entry's `clear` is the last two and its `E3`
  the first), so the rows above the screen are emptied and then
  the screen's own are kept: after `clear`, a taller screen shows
  the last screenful again. The column mode's clear blanks the
  rows where they are and keeps none. `CSI 3 J` empties the rows
  kept, and so does a full reset: a taller screen then shows
  nothing old. With the alternate screen in front `CSI 3 J`
  empties nothing, though it is told as `Cleared::Scrollback` all
  the same: the library empties what the screen in front has
  kept, and that one keeps nothing.
  `resize` is the library's own, rows first and then columns,
  with its bound out of the way and the rows past it given back
  (above). What follows is the screen by itself, as where
  nobody lifts. In a pane the whole lines above it were lifted:
  a taller screen has only the rows that wait to take back, then
  empty rows at its foot, and the terminal's frame draws the
  lines kept above the screen in their place (`flux-terminal`,
  "The frame"), so a pane made smaller and as large again still
  shows what it did. A shorter main screen lets rows go off its top
  only as far as keeps the cursor's row on it: the rows under the
  cursor that no longer fit are cut and are not kept, so with the
  cursor near the top they are gone. A taller one takes back as
  many kept rows as it gained, the cursor going down with them,
  and has blank rows at its foot only once none is left. A
  narrower one wraps each line again, the kept ones too, and
  makes room at the top: the cursor's row stays where it was on
  the screen. A wider one joins the lines again, and kept rows
  come back down. So a main screen made smaller and then as large
  as it was shows what it did, a prompt after `ls` or a command
  half typed. One case does not, and it is the library's: its
  cursor never goes above the screen's first row, so a wrapped
  line whose last row is the screen's first, with the cursor on
  it, is joined on a wider screen into the row above the screen.
  The line is kept, the screen shows a blank row where it was,
  and it is seen again once the screen is taller.
  The alternate screen keeps no row: one that leaves its top is
  gone, a narrower one is cut and not wrapped, and an erase blanks
  it where it is. The main screen behind it is told each new size
  and wrapped as it is in front, and keeps its rows.
  The library logs what it is fed, at debug and at trace, under
  its own targets (`alacritty_terminal`, `vte`): a title, a link,
  and each OSC it has no use for. A test holds Flux's own lines to
  hold no byte fed and the library's to those targets, which the
  log writes only as warnings and errors (below, "Logging").
  Its public tests are `tests/flux_screenbuffer_tests/`, a file
  for each subject, with `tests/tapes/vim-80x24.bin`: a real vim
  recorded with the system's `script` (`vim.rs` says how), 2,277
  bytes with no path, user or host name in them. `history.rs` is
  the rows kept where nobody lifts: a test for each way a row
  leaves and each way it comes back or does not. `wraps.rs` is
  which rows say they wrap, at each new width too, what each
  cell of a wide character is, and that a row ending in one has
  both its cells in any color. `lift.rs` is the lift: each way a
  row leaves, lifted once with its cells as written, its kinds
  and whether it wraps; that a lift takes the oldest rows and
  leaves the rest, which a taller screen then shows; a wrapped
  line, whole and not before; a line past the bound, open; the
  alternate screen; what each new size gives back, that the
  library holds none of it after, and that whoever drops it has
  the rows it always had; and a line cut by a new size in both
  dimensions, whole again in what the new size gave and the
  lifts after it. `lift_at_mark.rs` is the two lifts at a mark:
  each at its edges, and all the program set.
  `lift_at_mark_and_waiting.rs` is the same two with thousands of
  rows waiting: none lost, and each given once and in order.
  `draws_in_place.rs` is programs that do (a bar, a menu, a
  prompt), which show the same with the rows above them taken.
  `lift_at_mark_generated.rs` cuts made-up
  programs at random, with new sizes, and holds what is given and
  what stays to a second screen never lifted from, which is
  brought to the same place by a program's sequences alone; and
  holds each character written to be in one place and in order.
  It pins a fault of the library's too: a narrower screen may
  put the cursor on the last character of a line with a wide one
  in it, and not after it. `above.rs` is the rows that wait, read and not
  taken, and the count of rows lost: every row past the bound
  where nobody lifts, none where a caller lifts when told, and
  none for what a new size gave. `rows_wait.rs` is that no row is lost to
  whoever lifts when told: a made-up program writes numbered
  lines, scrolls, deletes, erases and repeats, at three sizes,
  fed whole and split by dice with a fixed seed, and what comes
  out is held, row for row and the blank ones too, to what comes
  out of the same bytes fed one at a time with a lift after
  each, which turns on no rule of the feed's; a second program
  writes anything at all (tabs, reverse line feeds, lines
  inserted, regions, origin mode, the column mode, the alternate
  screen) and is held to the same; the rule's edge, one row more
  than there is room for, is come to on purpose; rows come
  before the same things however the bytes are split; and
  whoever never lifts has the screen of one who does
  (`lifting.rs` is what the three share, among it the count that
  fails a feed which says rows wait for ever, where the test
  would else never end).
  `colors.rs` is a cell's style: each way
  a program asks for a color or a mark, each reset, and what an
  erase leaves. `cursor.rs` is the cursor: its place after text,
  after each move, at the right edge after a full row, on each
  screen and after each new size; hidden and shown; each shape
  asked for and each way the asking is taken back. The few at
  the foot of `feed.rs`, `room.rs` (the rule as a table, its
  edge a row either side),
  `tell.rs`, `listener.rs`, `cursor.rs` and `screen_buffer.rs` are
  of what is not public: a count no parser gives, an answer at a
  stop that asked for none, the listener's two should-not-happens,
  the cursor's two, and that a second reading of such a cursor
  adds no line,
  that as many rows are kept as the bound says, after a new size
  too, that the rows a new size left past it behind the
  alternate screen stay until the main one is back and then go
  at the next byte where nobody lifts, and a color no
  program can ask for, put in a cell by hand: that it is the
  default color and an error in the log, and that a second such
  cell and a second reading of the rows add no line.
- `flux-blocks`: the lines Flux keeps of what has left a screen's
  top, pure: rows joined into lines, a line wrapped at a width,
  and the store of them. It is the design's crate
  (`shell-design.md`), named for the blocks that join it at T2c;
  today it holds no block. Of Flux's crates it names `flux-cells`,
  and `flux-math` for the two types of a terminal's rows, and no
  other; it reads no clock and starts no thread. (Everything
  in it is Claude's, not yet read by Matt, where it is not the
  design's.)
  A `Line` (`line.rs`) is one line as a program wrote it, at no
  width, with private fields: its text (`text`); how the text
  looks, as spans (`spans`, each a `Span`: how many characters,
  in one `flux-cells` `Style`, all wide, all cut or neither; the
  design's
  `Run` is a command's run, which comes with blocks); how many
  cells it takes on a screen wide enough for all of it (`cells`,
  a wide character two); and whether it is open (`is_open`), its
  rest not yet come. A screen's row is sixteen bytes a cell, and
  a line of plain text is its bytes and one span. A line is made
  by joining rows, and `Line::from` makes one of plain text for
  whoever writes one by hand. Its `Debug` is written by hand, as
  a line is what a program printed: it says how many characters,
  cells and spans and whether it is open, and none of its text.
  So a comparison of two lines that fails prints their counts,
  and a test that needs the text asserts on `text`.
  `join` (`join.rs`) makes lines of rows that left a screen,
  oldest first, by what each row says: a row that wraps
  (`Row::wraps`) is joined with the row after it, and one that
  does not ends its line. It is handed the open line the rows go
  on with, if there is one, and the last line it gives is open
  where the last row wraps. A row need not be as wide as the one
  before: the pieces of a line may be of two widths, where a
  screen changed width between two lifts, and no width is told. A
  wide character is one character of two cells, and its spacer
  (`CellKind::WideSpacer`) is no character. The spacer at a row's
  edge (`EdgeSpacer`) is dropped: it is one width's wrap and no
  part of the line. A wide character that is cut is one character
  of one cell, so all after it stays in its column. It still asks a
  row for two columns of room, as the library has it do, and with
  one left goes to the next row; one that was the last of its row
  asks for its one (`Takes`). So any line wrapped at the width it
  was written at is the rows it was, with the one exception that
  follows. (Claude's, not yet read by Matt.) Not solved: a wide
  character that did not fit its row, and was then erased whole
  from the start of the next, leaves its spacer at the edge; the
  spacer is dropped, and what follows on the line is kept a column
  to the left. A blank at the end of a row that wraps is a
  space in the middle of its line and is kept; the blanks a line
  ends in were trimmed by the screen. A spacer with no wide
  character before it, what an overwritten half leaves, is kept
  as the blank it is, so the cells after it stay in their
  columns.
  `wrap` (`wrap.rs`) gives a line as rows at a width, and its
  rule is the one the terminal's library wraps a screen's own
  lines by at a new width (`alacritty_terminal` 0.26.0,
  `grid/resize.rs`), so the lines kept and the lines on screen
  break at the same places. A row takes cells until it is full.
  A wide character that would have its first cell in a row's last
  column leaves a spacer there and starts the next row
  (`shrink_columns`, lines 289 to 298; `grow_columns`, lines 149
  to 162), and a spacer another width left is gone (lines 136 to
  143 and 300 to 312), which a line holds none of. The spacer is
  a plain cell, as the library's own wrap makes it. Every row but
  the last is the width's cells and says it wraps; the last is
  what is left, and one row of no cells for an empty line; an
  open line's last row says it wraps too. A width under two is
  taken as two (`LEAST_WIDTH`). `rows_at` says how many rows a
  line is at a width with none made, counted a span at a time.
  A `Scrollback` (`scrollback.rs`) is the store: lines oldest
  first. `keep` takes rows a screen gave up and joins them on,
  the first onto the last line where that one is open (the
  screen's `lift` takes rows out of it, and this takes them in).
  It holds
  a budget of lines, which it is made with, and past it the
  oldest go: said at debug, once until there is room again and
  not once a line. A budget of none keeps nothing: no line, and
  no open part of a line still being written, so what comes of
  that line later is joined onto nothing and is not kept either.
  A line kept has a number: how many lines were kept before it,
  counted since the store was made, those since gone among them.
  So a line's number outlives the budget, and outlives a `wipe`:
  it is the number of the lines gone and the line's place among
  those still kept, and none is stored with a line.
  It has a
  floor: `floor_here` puts it after the last line, and the lines
  under it are kept and are not where a view rests, which is what
  a program's clear of its screen asks. The floor is a line's
  number, so nothing changes it as the oldest lines go; `floor`
  gives it as a `Place`, the oldest line kept where its own has
  gone. `wipe` empties the store and puts the floor at its end.
  `foot` gives the last rows of the lines since the floor at a
  width, as many as asked for, with only the lines it shows
  wrapped: what a view at rest draws above its screen.
  A `Place` (`place.rs`) is a place in the text kept: a line's
  number and how many cells into that line, and nothing else. It
  has no part of a row and no `f32` in it, so two are equal or
  one is before the other (`Eq`, `Ord`, an earlier line first and
  in one line the fewer cells in): a block's start, a selection's
  end and a search hit will each be one. Cells into its line, and
  not a row of it, so it is in the same text at any width: at a
  new width it is in the row that holds that cell. It is a value
  that is only handed back. Where a view's top is, is a type of
  its own, a `ViewTop` (`view_top.rs`): the place its first row
  starts at, and how much of that row is off the view's top
  (`part`, a `flux-math` `RowPart`); `ViewTop::at` makes one
  with none off.
  A `Column` (`column.rs`; `Scrollback::column` makes one; the
  name is a stand-in until Matt chooses) is all
  there is to scroll through at a width, top first: every line
  kept, under the floor or not, wrapped at that width, and under
  them rows it is handed as they are, which are the rows that
  have not left the screen yet. Those rows have places too, each
  the place it will have once kept (the number its line will
  have, and its cells into that line, after the open line where
  it goes on with one). So a place is the same place before a
  lift and after, but only while the rows not yet lifted leave
  the screen by its top as they are: a program that inserts or
  deletes lines, scrolls a region or erases changes which line
  each of them is. For scrolling that is harmless, a view a few
  rows off; it will matter for a selection, which must stay on
  its text. `rows_from` gives the rows from a place down,
  as many as asked for (an `InView`, which also says which of
  them a row of those handed in is, for a cursor). `moved` gives
  the view's top so many rows from another (`flux-math`'s
  `RowsUp`, parts of a row and all), or none where it stays: up
  no further than the column's first row with none of it off,
  and down no further than its last. `top_of_last` is the place
  a view of so many rows has its top at with its foot at the
  column's foot, and `is_above` says whether one place's row is
  above another's. A
  place is found as the last row that starts at or before it,
  and the first row where none does: so a place whose line went
  past the budget is the oldest row kept.
  Nothing counts every line, and a line is wrapped only to be
  shown. A place's line is found by its number, with nothing
  walked, and its row of that line is counted, a span at a time
  as `rows_at` counts (`wrap.rs`: `row_of`, the row that holds a
  cell, and `start_of`, the cells a row starts at, each held to
  what `wrap` makes by a test at that file's foot). A move walks
  only the lines it crosses, counted and not wrapped. Rows from
  a place wrap the lines in view, each once, and no others. So a
  scroll, and the look at a scrolled view after each feed, wrap
  nothing; a frame wraps what it shows. One cost is left: a line
  is wrapped whole, so one very long line in view is wrapped in
  full, once a frame, for the rows of it that show.
  `Scrollback`'s `Debug` says
  how many lines and none of them, as a line is what a program
  printed. (The floor is the design's, and that scrolling
  reaches under it. How a place is made, the two types, and that
  the rows under the lines kept have places, are Claude's, not
  yet read by Matt.)
  What is lost on the way: a cell holds one character, so an
  accent that combines with a letter and a link are not in a
  lifted row, and do not reach the lines kept until a cell holds
  them (the design's, restated).
  Its public tests are `tests/flux_blocks_tests/`, a file for
  each subject: `join.rs`, `wrap.rs` (among them that any line
  wrapped at any width and joined again is the line, and that any
  rows of a screen, cut characters among them, joined and wrapped
  at its own width are those rows, with dice of
  a fixed seed), `scrollback.rs`, `seam.rs` and `column.rs`: a
  line's number once older lines have gone, the floor after
  that, a place at a new width, the rows under the lines kept
  and their places before and after they are kept, a move up
  and down across wrapped lines to both ends, tenths and thirds
  of a row that come back to the row they left, a place whose
  line has gone, and, with dice of a fixed seed, that a move
  through any lines at any width lands on the row that many
  away. Those at the foot of `scrollback.rs` and `column.rs`
  count the lines wrapped: by a foot and by the rows from a
  place, of a hundred thousand kept, and none to find a place in
  a line of forty rows, which is wrapped once to show it. The
  one at the foot of `wrap.rs` holds the two counts to `wrap`.
- `flux-marks`: reads the marks a shell's script sends, pure. `read`
  is handed an OSC's payload and the pane's `Nonce`, and gives a
  `ShellMark`, none, or a `MarkError`. `flux-shell`'s script for
  zsh sends them, and a pane's `flux-terminal` reads them. The
  grammar is
  written down in one place, at the top of `read.rs`:
  `133;KIND;flux=NONCE;what is said;COUNT`. `A` is a prompt's start
  and `B` its end, with nothing said. `C` is a command's start, with
  `line=LINE`, or `line-too-long`, or nothing where the shell does
  not know its line (`CommandLine`: `Said`, `TooLong`, `NotSaid`).
  `D;CODE` is its end, the exit code before the signature, where
  every reader of 133 looks for it, and then `ms=TIME`, left out by
  a shell with no clock. `F` is the shell's folder, `folder=FOLDER`.
  In a line and a folder a byte that is not printable ASCII, a `%`
  and a `;` are `%` and two hex digits, and any other byte may be:
  so both are any bytes at all, no part holds a `;`, and the parser
  drops none of it. zsh, bash 3.2 and fish can each write that with
  builtins (fish's `string escape --style=url` is it): zsh's real
  script is run over every byte by `flux-shell`'s tests, and the
  other two were tried by hand.
  `COUNT` is how many bytes of the payload are before it, `${#mark}`
  of a mark built so far. What a background job prints can land in
  the middle of a mark, and the parser hands that on as part of it,
  as it hands on a mark cut short as if it were whole: the count
  then does not match, so an exit code of 1 is never read as 12. It
  covers the whole payload. Damage to the signature itself makes a
  mark forged, or none: missed, and never misread.
  The nonce is a password, sent whole in each mark, and no signature
  worked out from what a mark says: whoever sees one mark can forge
  any. It keeps out text sent to the screen (a hostile file, a far
  machine's banner). It does not keep out a program running as the
  same user, nor a recording of this pane's own raw output played
  back in it. A `Nonce` is made of 16 bytes it is handed, so none is
  empty or short, and is written as 32 hex digits (`as_text`); this
  crate reads no random source and no environment (the engine makes
  one for each shell).
  A payload that does not say it is Flux's, with no part that begins
  `flux=`, is none and no fault: another OSC, or a mark of fish's
  own or iTerm2's. One that says so and cannot be read is one of two
  errors, which hold nothing of the payload, and whoever holds them
  logs each its own way. `Forged` is at debug, once a pane, as a
  hostile file can hold thousands. `Broken` is a warning: it is
  the pane's own shell's, and says `why` (a `Fault`) and its `kind`,
  where its letter says one, so that a command whose end is broken
  can still be ended. The signature is looked at first, so of a
  forged mark nothing more is told.
  A line past 64 KiB, as read (`MOST_BYTES`), is `TooLong`, and its
  command still started; a folder past it, or one not named from the
  root, is a fault. Every byte escaped, that is a tenth of the 2 MiB
  past which the screen hands on no OSC.
  A line and a folder are a person's: they are `ShellBytes`, bytes
  and not text, and `Debug` says only how many. A `Nonce`'s says
  nothing of it. Text to show is made of the bytes by one function,
  in one place, in the step that first shows them; running a line
  again and opening a folder use the bytes, never that copy, which
  may have lost some.
  How it grows: the script and the reader ship as one, a script's
  folder is named by a hash of what is in it, so two versions of Flux
  whose scripts differ never share one, and a far machine is sent this Flux's own. So the grammar may
  change. A key of another name (`flux2=`) would be no mark to an
  old reader. The line a shell has not run yet, handed back when
  asked for, will be a new kind.
  It names none of Flux's crates, and a test keeps it so. (The
  grammar, the letter `F`, the escapes, the bound, the count, the
  two errors and how each is logged, how it grows, and that a nonce
  is 16 bytes are Claude's, not yet read by Matt.)
  Its public tests are `tests/flux_marks_tests/`, a file for each
  subject, with the shell's side, which escapes and counts, in
  `helpers.rs`: every byte in a line and a folder, every shape of
  mark cut at every place and with text printed into it at every
  place, good marks under another nonce, foreign marks, and lines
  made with dice of a fixed seed.
- `flux-terminal`: one pane's shell with no thread and no lock:
  what whoever runs a shell wraps, and what a test holds bare. A
  `Terminal` holds its `Output` (`output.rs`), which is a
  `ScreenBuffer` and a `flux-blocks` `Scrollback`, the lines it
  keeps of what has left its screen (below, "The lines kept"),
  a `flux-palette` `Palette`, and what reads its shell's marks,
  where it sends any (below, "The marks");
  blocks join them as their step comes. It is
  made at a size and with a `TerminalSetup` (`setup.rs`), what a
  terminal is made with, one value with private fields: the
  palette, how many lines it keeps, and the nonce its shell signs
  its marks with, if it signs any. A setup is made by
  `TerminalSetup::new`, which takes the palette, as there is no
  terminal without colors, and has the rest as the settings have
  it where their file says nothing (10,000 lines,
  `SCROLLBACK_LINES` in `constants.rs`, which a test of the
  engine holds to the default settings); `with_scrollback_lines`
  gives it back with another count, and `with_nonce` with a nonce,
  as a `TerminalStyle` is changed. So what a terminal comes to be made with later is a
  field and a method there, and whoever starts a shell hands on
  the one thing. (The value and its name, a stand-in, are
  Claude's, not yet read by Matt.) A terminal is told a new size
  (`resize`), says the size its screen really took (`size`, the
  one a PTY is to be told), is fed bytes (`feed`) and gives a
  `flux-paneframe` `Latest` (`latest`). `feed` steps the screen's
  `Feed` and acts on each thing that happens, the screen then at
  that thing's byte (`feed.rs`): the one place that can, so no
  list of what happened is handed up, and no type of the screen's
  is in its public face. Its switch names every kind of `Happened`
  with one call each and no catch-all, so a new kind stops the
  build there. Some of those calls do nothing yet, and each says
  which step fills it (a switch and a batch at
  B2a; a copy at T6d; a title at T9); rows that wait are kept
  and a clear moves the floor or wipes (below); an
  OSC that did not come whole is said at debug, by its kind. Two
  OSCs are read: a question about a color, and a shell's mark
  (both below). What
  `feed` gives back is only what its caller must do: the bytes the
  program is answered, the screen's own and a color's among them,
  in the order it asked, to be
  written to it. The frame is taken, not read: it is given once
  for each change, a feed, a new size or a scroll that moved the
  view (below, "The view scrolled"), and a take with none of them
  since the last gives none. Each frame carries the screen's
  cursor as it then is (`PaneFrame`'s `cursor`), so a feed that
  only moves the cursor, hides it or asks for a shape is a change
  as any other and gives a frame. A new size is one other than the
  size last told, which the terminal keeps, as the screen may
  have taken another. Told that one again, the screen is left
  alone and no frame is given for it: whoever holds a terminal
  may be telling a size for its PTY's sake alone, the same cells
  of other pixels, and that must copy no row. A new size the
  screen could not take is a frame all the same. The rule is
  here, where frames are promised, so the session and every
  shell of a test that wraps a terminal live by the one. `end` notes that its shell has ended:
  every `latest` from then on says so (`Latest`'s `ended`), and
  the end alone is no new frame. Every `latest` also says what
  the program has asked for (`Latest`'s `modes`): the screen's
  `Modes` turned into `flux-paneframe`'s, every field by name, so
  one the screen gains stops the build there.
  The lines kept. The terminal lifts the rows that have left its
  screen's top and keeps them as lines (`Scrollback::keep`), so
  its screen holds above it only the start of the line that goes
  on onto it. It lifts in three places: at each `RowsWait`, inside
  the feed, as the screen asks; at the end of every feed; and
  after every new size, when it first keeps the rows the new size
  gave back and then lifts the whole lines it left waiting. So no
  row goes past the screen's bound unlifted. One that does is a
  should-not-happen: after each feed and each new size the
  screen's count is read (`ScreenBuffer::lost`), and
  rows lost are an error in the log with how many, once an
  episode and not once a feed (`lost.rs`, `Lost`: said at the
  first loss, counted while each feed after loses more, and the
  rest said when one comes that loses none). No bytes fed through
  a terminal's public face lose a row, so that line is tested at
  the foot of `lost.rs`, with made-up counts.
  That order is held by one owner and by no comment: `Output`
  (`output.rs`) holds the screen, the lines kept and the count of
  rows lost, in fields private to its file, as the engine's door
  holds the state. It changes the screen in two ways only, `feed`
  and `resize`, and each ends with the whole lines above the
  screen kept, the loss counted and a scrolled view looked at
  (its one private function, `settle`); a new size keeps the
  rows it gave back first. It holds where the view is scrolled
  to besides, changed by `scroll` and `rest`. The
  rest is reading: the size, the modes and the frame. A
  `Terminal` holds the one value and cannot reach the screen
  past it, so it cannot feed and leave rows waiting. The switch
  of `feed.rs` is handed the screen and the lines by `Output`
  and by nobody else. (The owner and its name, a stand-in, are
  Claude's, not yet read by Matt.)
  How many lines are kept is `[scrollback] lines`, in the setup
  the terminal is made with: none keeps nothing, not the open
  part of a line still being written either.
  A clear, on the main screen (`cleared` in `feed.rs`; each rule
  here is Claude's, not yet read by Matt, where it is not the old
  Flux's). A clear of the screen (`Cleared::Screen`) puts the
  floor after every line there is, so the pane shows nothing
  from before the clear, however tall it is made. There are two.
  An erase of the whole screen (`CSI 2 J`) moved its rows off
  its top: they are kept first, under the floor with the rest,
  so the erased screen is a scroll away. The old Flux
  did the same, with its view's floor at the screen's top; it
  also kept the block of a command like `clear` in view, which
  waits for blocks. The column mode's clear (`CSI ? 3 h`, `l`)
  blanked the rows where they were and moved none: there the
  floor alone keeps the lines above from being drawn over a
  screen their program has just cleared, which the frame's rule
  would else do. The old Flux put no floor there. One thing the
  floor does not hide, and it is let stand: the rows that wait
  above the screen are no line kept, so the start of a line that
  went on onto the screen when the column mode cleared it is
  still drawn above, where there is room (a test pins it). An
  erase of the scrollback (`CSI 3 J`) wipes
  the lines kept. The old Flux did not: it held that sequence
  back from its screen and wiped nothing, and only its own Cmd+K
  wiped. Here a program that asks for its scrollback to go has
  it gone, as in a plain terminal, and `clear`, which writes
  `CSI 3 J`, `CSI H`, `CSI 2 J`, leaves nothing to scroll to but
  the last screenful, under the floor. A full reset (`ESC c`)
  wipes too, as the old Flux's did by the library's hand. No
  clear told with the alternate screen in front changes anything
  kept, as that screen
  has nothing above it: it lifts nothing, and what was
  kept is as it was once the main screen is back.
  The frame (`frame.rs`; that kept lines are drawn above a screen
  with room is the design's, `shell-design.md`, and the rule as
  it is written here, with the two things that follow from it
  and are let stand, is Claude's, not yet read by Matt). A pane
  draws a column: the lines kept
  since the floor, wrapped at the screen's width; then the rows
  that wait above the screen (`ScreenBuffer::above`), the start
  of the line that goes on onto it; then the screen, down to the
  lower of the cursor's row and the last row with anything on
  it. The screen's empty rows under that are the room. Where the
  column is taller than the pane, the frame is its last rows;
  where it is shorter, it starts at the pane's top. The cursor
  is drawn as many rows down as rows are drawn above the screen
  (`Cursor::on_row`). So a full screen is the frame, and nothing
  kept is read. A screen made taller has empty rows at its foot,
  as the library has no rows above to take back, and the frame
  shows that many more kept rows above: what was at the pane's
  foot stays there, as in a plain terminal. A frame at rest is as
  many rows as the screen has, with its cursor; only a view
  scrolled to between two rows holds one more (below). With the alternate screen in front the
  frame is that screen and no more. A lift costs no frame of its
  own: one happens only inside a feed or a new size, which are
  changes already, and a frame is made only when one is taken.
  A frame with room wraps the kept lines it shows and no others.
  The rule is two functions of values, with no screen in them
  (`frame.rs`): `room`, the empty rows under the cursor and under
  the last row written, counted off by the size's own rows, so
  it is a `u16` with no conversion; and `frame`, which is handed
  the size, the screen's rows, the cursor and the rows there are
  to draw above, and gives the column's foot whatever it is
  handed: as many of the rows above as there is room for, the
  newest of them. So there is no count that cannot be and
  nothing to log, and the tests at the file's foot hand it rows
  made by hand. `Output::frame` gathers the values: where there
  is no room it asks for no row above, and else for as many as
  the room, of the rows that wait first and then of the lines
  kept.
  What follows from the rule, and is let stand: a program on the
  main screen that moves its cursor to the top and erases
  downward has room under its cursor, and for as long as it
  leaves it so the pane shows kept lines above. And with a very
  long line as the newest kept, a frame with room wraps all of
  that one line to show its last rows.
  The view scrolled (`scrolled.rs`, and `Output`'s `scroll`,
  `rest` and `hold_the_view`; each rule is Claude's, not yet read
  by Matt, where it is not the design's). All there is to scroll
  through is one column (`flux-blocks`' `Column`): every line
  kept, under the floor or not, wrapped at the screen's width;
  then the rows that wait above the screen; then the screen,
  down to the lower of the cursor's row and its last row with
  anything on it. A view at rest shows what the frame's rule
  says, so its top is the floor where all that is over the floor
  fits in the pane, and else as many rows above the column's
  foot as the pane has. A view scrolled has its top (a
  `flux-blocks` `ViewTop`) at a place above that, and is nothing
  else: `Output` holds the top or none, and the test for "above
  the rest, else none" is one function (`Under::scrolled_to`),
  so there is no view scrolled to its own rest. The rest is so
  said twice, by the room in `frame.rs` and by the place in
  `Under::rest`, and a comment in `scrolled.rs` names the tests
  that hold the two to one: `generated.rs`, and `scrolling.rs`
  for the floor.
  `Terminal::scroll` moves the view by a `flux-math` `RowsUp`, a
  part of a row and all: up as far as the column's first row,
  which is the oldest line kept, and no further, and down until
  the rest is reached, where it is at rest again. The floor is
  no bar: what a program erased is a scroll away (the design's).
  `Terminal::rest` puts it back at rest. Each is a change, so
  the next `latest` gives a frame, only where the view moved: a
  scroll at the top, a scroll down at rest and a rest at rest
  give none. Parts of a row that do not add up in an `f32` still
  come to rest: a view within a thousandth of a row is at that
  row (`flux-math`), so a tenth up three times and three tenths
  down is the rest, and follows what is written.
  A frame of a scrolled view is the rows from its place, as many
  as `PaneFrame::rows_drawn` says, the pane's and one more where
  a part of the first is off the top (`scrolled_off`); where the
  column ends sooner, empty rows. The cursor is in it only where its row is, on that
  row of the frame, so a cursor scrolled out of view is drawn
  nowhere.
  A scrolled view stays where it is while its program writes:
  its place is a line's number and cells into it, so the same
  text is at its top after a feed, after rows are kept, and at a
  new width, where it is the row that holds that cell. (After
  rows are kept, that is so while they left the screen by its
  top as they were: `flux-blocks`, above.) New
  output does not bring it back. After every feed and new size
  it is looked at once: where its place is no longer above the
  rest (a taller pane, or what was under it erased) it is at
  rest. A place whose line went past the budget is the oldest
  row kept. A wipe (`CSI 3 J`, `ESC c`) puts the view at rest,
  as what it showed is gone (`Fed`'s `wiped`).
  The alternate screen has nothing to scroll through: with it in
  front a scroll moves nothing and gives no frame, and the frame
  is that screen. The main screen's place is kept behind it,
  neither looked at nor moved, and is where the view is once the
  main screen is back; `rest` behind it puts it at rest all the
  same, and is no change to what is shown.
  Where the lines kept are not, row for row, what the library
  would have kept had nobody lifted, each case with a test of
  its own (`library.rs`). A spacer at the edge of a colored row
  is in no color once lifted: written, the library leaves it in
  the look of the moment, and wrapped again by `wrap`, as by the
  library's own wrap, it is plain. A line written after a taller
  size is not filled with its background: the library fills a
  row that comes in at the screen's foot, and after a lift a
  taller screen has empty rows to write on, so none comes in. A
  line that fills its row and ends on a blank is one row where
  the screen had two, the second a row of nothing: the screen
  trims a row's blanks, and the line has no such row. A cut wide
  character that ends its line, brought up by a wider screen to
  where one column is left, goes to a row of its own in the library
  and is its row's last here. And the
  library's own case of a cursor's row joined above the screen's
  first row (`flux-screenbuffer`, above): the screen is blank,
  and the joined row is kept with the blanks the library padded
  it with, what was typed after it a line of its own. And a seam
  in a very long line, pinned and not mended (Claude's, not yet
  read by Matt). A line with 1,000 rows or more above the screen
  is kept in part, open, while it is still being written, and
  its rest is still the screen's. Each part is wrapped by its
  own keeper: at a new width the part kept ends on a short row,
  and the library wraps the rest from its own first column. So
  until the rest has left the screen the pane shows one short
  row in the middle of the line, with no character lost or
  drawn twice. Once the rest has left the screen it is joined
  on, and the line is one again and wraps whole.
  A program's question about a color is answered here
  (`color_question.rs`, its codes in `constants.rs`), from the OSC
  as the screen tells it. Four are answered: the default
  foreground (`OSC 10 ; ?`), the default background
  (`OSC 11 ; ?`), the cursor's color (`OSC 12 ; ?`) and one of the
  256 by its number (`OSC 4 ; n ; ?`). The old Flux answered none:
  it left the library's event unanswered, and a program went
  without. So the form is xterm's, which is also what the library
  would have its holder say: the question's OSC with the color in
  the place of its `?`, as `rgb:rrrr/gggg/bbbb`, each channel four
  hex digits, a byte said twice (ff is `ffff`, 80 is `8080`),
  ended as the question was, by a bell or by ST (`OscEnd`). Which
  parts of an OSC ask are the library's rules too, read from its
  source (`vte/src/ansi.rs`). `OSC 4` holds pairs, a number and
  what is asked of it, each read by itself: several are each
  answered, in the order written, and a pair that sets a color or
  names no number costs the others nothing. A part after the
  first of `OSC 10` to `12` is of the next color in xterm's order,
  so `10 ; ? ; ?` asks the background too, and is answered both.
  One OSC holds seven pairs at most, where xterm answers as many
  as are asked: the parser keeps sixteen parts, and an OSC with
  that many is one that did not come whole. (That `10 ; ? ; ?`
  answers the next color too, and that seven pairs is the most,
  are Claude's, not yet read by Matt.)
  The colors are the palette's, which the terminal is handed when
  it is made: its `foreground`, `background` and `cursor`, and
  `Palette::indexed` for a number, the table a cell is drawn by.
  A program that has set a color itself (OSC 4, 10, 11 with a
  color and no `?`) is still answered the palette's, as that is
  what is drawn. (The form, the library's rules for which parts
  ask, and that a program that set a color is answered the
  theme's are Claude's, not yet read by Matt.) Nothing changes a
  terminal's palette: no theme
  changes while Flux runs. The step that changes one adds the way
  to tell a terminal, here, and with it a session and a shell of
  the engine's.
  The answer leaves in its place among the screen's own: it is
  put with them where its OSC is told, so a program that asks its
  cursor's place, a color and then what the terminal is reads
  three answers in that order, wherever the bytes are split. A
  question is answered once: the library's own event for it is
  left unanswered by the screen's listener.
  No byte a program wrote is sent back to it, where its shell
  would read it as typed, and the shape holds that, not care. A
  question is first read into a value that holds which color and
  nothing of the OSC (`ColorAsked`: one of the three by name, or
  a number read as one from 0 to 255), and the answer is made of
  that value and the palette alone. `color_question.rs` gives one
  function, `answers`: the payload, how it was ended and the
  palette in, and out an `Answer` for each color asked. An
  `Answer`'s text is private to that file, so nothing else makes
  one. What a feed gives back is gathered by `Answers`
  (`answers.rs`), which takes two things and no third: what the
  screen answers by itself, and an `Answer`. Only the loop of
  `feed` holds it. `osc`, the function in `feed.rs` that is handed
  a program's bytes, and where a copy and a title will be read,
  is not handed it, and gives back `Answer`s alone. So what a
  later step reads of an OSC is told to whoever holds the
  terminal as a value of its own, and cannot be put among the
  answers by a slip. An OSC that names no color is read no
  further than its first part: it is split into parts only where
  that part names one, as a title or a copy may be megabytes. The
  number answered is the one read, so `4 ; 007 ; ?` is answered
  as 7. A part that asks nothing is answered nothing and said at
  debug, by its kind alone (`Unanswered`): no `?` in a color's
  place, a color to set among them; no number from 0 to 255,
  which is digits and nothing else, no sign and no space; numbers
  and questions not in pairs; or a part past the cursor's color.
  An OSC that names no color Flux has says nothing. Not answered,
  and not read: `OSC 13` to `19`, the resets (`OSC 104`, `110`,
  `111`, `112`), the light-or-dark report (`CSI ? 996 n`) and
  XTGETTCAP. The old Flux answered none of those either. One
  thing is the parser's: a question cut short by a cancel, or by
  the escape of another sequence, is told as one ended by ST, and
  is answered so. (That such a question is answered all the same
  is Claude's, not yet read by Matt.)
  The marks (`marks.rs`; what is said of each is Claude's, not yet
  read by Matt). A terminal made with a nonce has a `MarkReader`,
  which `feed.rs` hands each OSC at the OSC's own byte. One
  made with none has no reader, so no mark in it is read. The
  reader acts on nothing: it gives back what it read (`MarkRead`,
  a whole mark, or a broken one's kind), and `feed.rs` acts, as it
  does for a clear. A whole mark goes to `marked`, which today says
  at debug where the cursor is and the mark, as `flux-marks`'
  `Debug` shows it, and does nothing else. A broken one's kind goes
  to `mark_broken`, which does nothing yet: a command whose end is
  broken is still to be ended. Both are for the step that cuts
  blocks (B2a), and what they are handed is not all it needs: it
  must take rows that are on the screen, down to the mark, by
  `Feed::lift_above_cursor` and `Feed::lift_all`
  (`flux-screenbuffer`), and is handed only the screen to read.
  The reader says in the log what it could not read: a forged mark
  at debug, once a pane, and a broken one of the shell's own as a
  warning, once a pane for each kind and fault, as a fault of the
  script comes back at every prompt. At a shell's end (`end`) it
  says at debug that a shell given a nonce never sent a mark, as
  where an `/etc/zshenv` sets `ZDOTDIR`; a pane closed by hand is
  dropped before that end, and nothing is said.
  Of Flux's crates it names
  `flux-screenbuffer`, `flux-blocks`, `flux-cells`, `flux-marks`,
  `flux-paneframe`, `flux-palette`,
  `flux-color` and `flux-math` (and
  `flux-testlog` for its tests), and a test keeps
  it from naming the window, the GPU, the views, the engine, a
  theme or the
  library. Its public tests are `tests/flux_terminal_tests/`, a
  file for each subject: `terminal.rs`, that test among them, and
  `colors.rs`, with a made-up palette whose colors differ in
  every channel: each question and its answer's exact bytes, both
  endings, each of the 256 against the palette, each kind of part
  that asks nothing with what is said of it, that nothing a
  program wrote is sent back in an answer, the order among the
  screen's own
  answers with the bytes split at every place and fed one at a
  time, and that a question is answered once. `marks.rs` reads each
  mark by the line it logs, which says where the cursor was: whole,
  split at every place and a byte at a time; forged, broken and not
  signed; with no nonce; among questions about colors; and that no
  line of Flux's holds a nonce, a typed line or a folder.
  `scrollback.rs` is
  the lines kept and the frame: a full screen alone, a taller
  pane with kept lines above and the cursor as far down, a line
  wrapped at a narrower width and whole again at the first, the
  rows that wait drawn above, each clear and the reset (the
  column mode's with a taller pane after it, and the start of a
  line it cleared the rest of), the
  alternate screen, a flood: 64 KiB of numbered lines in one
  feed, which loses no line while the budget holds them and
  keeps exactly the budget's last lines past it, and a budget of
  none, which keeps no line and no part of a line of a thousand
  rows still being written. `scrolling.rs` is the view scrolled:
  up by rows and by a part of one, with the row more; both ends;
  a scroll that moves nothing, which gives no frame; a view that
  stays while lines are written under it, and `rest`; tenths,
  thirds and a trackpad's seventeenths of a row, up and back to
  rest; under the
  floor; each wipe; a new width, a taller pane and the budget;
  the rows that wait; the alternate screen, and a rest behind
  it; and the modes at each take. `generated.rs`
  is the proof that the lines kept are the rows a terminal that
  kept its own would show: with dice of 300 fixed seeds a program
  writes text, wide characters, tabs, looks and long lines, and
  between its writes the screen changes width and height; a
  second screen, fed the same and never lifted from, is at the
  end made tall enough for all of it, and the terminal's frame
  is held to it row for row, cursor and all, with the frame
  before that held to be the column's foot. The same run scrolls
  too, with dice of its own so the bytes written are the same:
  at half its steps the view is scrolled to a place a quarter
  row at a time, and after every write and every new size the
  frame is held to the second screen's rows from that place,
  made tall enough: the same rows, the same part off the top,
  and the cursor where its row is in view. The 300 are run once
  more with wide characters cut among what is written. It leaves
  out five things, each the library's and each pinned in
  `library.rs` (above): a wide character in a color, a background
  set, a line ended on a blank, a cut character that ends its line
  (a wider library may leave it on a row of its own), and a new
  size that would join the cursor's row above the screen's first.
  It writes no line of a
  thousand rows, so the seam is `library.rs`' alone: the short
  row while the line's rest is on the screen, and the line whole
  once it has left. The few at the foot of `frame.rs` are the
  frame's rule on rows made by hand, and those at the foot of
  `lost.rs` the line that says rows were lost.
- `flux-shell`: what to start as a pane's shell, pure. `launch`
  turns what is known (`Known`: the shell's program, whether it is
  a login shell, the folder, and what the terminal says it is) into
  what to start (`Launch`: the program, the name it is started
  under, its arguments, what is set in its environment and taken
  out of it, and the folder), all plain values. A login shell is
  started under its own name with a dash before it (`-zsh`), which
  is how every shell is told, so no argument is passed. `TERM` and
  `COLORTERM` are set to what it is handed (the old Flux's
  `xterm-256color` and `truecolor` are the caller's to hand in:
  `flux-screenbuffer`'s `TERM` and `COLORTERM`).
  The old Flux also wrote `LANG` over the person's: that is not
  ported, and the locale is handed on as it is. Taken out is what
  the terminal or multiplexer Flux itself was started from says of
  itself, one list in `constants.rs` (`TAKEN_OUT`), grouped by why,
  a test a group. The list is Claude's choice, not the old Flux's,
  which took nothing out. Its size and how to draw on it:
  `COLUMNS` and `LINES` (believed over the PTY's own size: bash
  3.2 never works them out again, and xterm takes the two out
  itself), `TERMCAP`, `TERMINFO`, `TERMINFO_DIRS`. Which terminal
  it is: `TERM_PROGRAM`, `TERM_PROGRAM_VERSION`, `TERM_SESSION_ID`
  (with them a Mac's zsh loads Terminal.app's own setup). Which
  window or session of it this is: `TMUX`, `TMUX_PANE`, `STY`,
  `ITERM_SESSION_ID`, `KITTY_WINDOW_ID`, `KITTY_PID`,
  `WEZTERM_PANE`, `WEZTERM_UNIX_SOCKET`, `ALACRITTY_WINDOW_ID`,
  `ALACRITTY_SOCKET`, `GHOSTTY_RESOURCES_DIR`, `WINDOWID`,
  `VTE_VERSION`. Left as they are, the person's own: `PWD`,
  `OLDPWD`, `CDPATH`, `SHLVL`, the locale, `SSH_AUTH_SOCK` and
  `GIT_*`. It reads no environment and no file,
  starts no thread and names none of Flux's crates, and a test
  keeps it so. `choose` (`choose.rs`) says which program the shell
  is, the old Flux's rule (its `shell_for`): the one `SHELL`
  names, if it is a file; a name with no folder is looked for
  along the search path, a folder with no name passed over; else
  `/bin/zsh` if it is there, else `/bin/sh`. It is handed
  `SHELL`'s value, the search path's folders and who says whether
  a file is there, so it reads nothing itself. The value is an
  `OsStr`, as it is a file's name and need not be text: nothing
  is put in the place of a byte that is none. A `Chosen` is the
  program and, where it is not the one named, why (`NotNamed`:
  `SHELL` not set, not there, or not on the search path, with the
  value as it was, shown as `{:?}` shows it), for the
  caller to warn of once. Not ported yet: what the settings'
  `[shell]` says.
  A shell's marks (`flux-marks`) are asked for by `Known`'s `marks`,
  a `Marks`: the nonce, the scripts, and the person's `ZDOTDIR`,
  which is zsh's alone (fish's step, which has a variable of its own
  to put back, changes that field). Which script a shell has is a
  row in `constants.rs`, by its program's file name: zsh's today. A
  shell with none is started as if no marks were asked for.
  `Scripts::under` a folder says which files are to be there (`files`,
  each a path and its contents), here or on another machine. This
  crate writes none: `Scripts::write` is handed who does, and gives a
  `WrittenScripts` once each file is written, which is the only way to
  one, and `Marks` needs one. A zsh started by files that are not
  there would read none of the person's own. The nonce goes in one
  variable for every shell (`FLUX_NONCE`), whose value `Debug` of a
  `Launch` hides. `sends_marks` says whether a program is a shell
  with a script, for whoever makes the nonce to ask first. The
  engine writes the files and makes the nonce (`marked_shells.rs`).
  zsh's two files are in `zsh/`. `zshenv` is what zsh reads first, as
  `ZDOTDIR` names its folder: it takes the nonce out of the
  environment, reads `marks.zsh`, puts `ZDOTDIR` back, and reads the
  person's `.zshenv` last. zsh reads the rest itself, and nothing is
  typed into it. `marks.zsh` holds the hooks; how they keep the
  person's own prompt, hooks, options, `$?`, `$_` and `$pipestatus`
  as they would be, and each limit (who can see the nonce among
  them: a program `/etc/zshenv` runs, and `/proc` on Linux), is said
  there.
  What whoever reads the marks must know:
  - Each prompt is, in order: the command's end (`D`), before any
    `precmd` hook of the person's; the folder where it is new (`F`)
    and the prompt's start (`A`), after all of them; the prompt, which
    is still the person's; and where typing starts (`B`). A command's
    start (`C`) comes after their `preexec` hooks.
  - Ctrl+C, Enter on an empty line and a line that does not parse send
    `A` and `B` alone. `exit` and `exec` send a `C` and no `D`.
  - `A` comes after the prompt, straight before `B`, where a `precmd`
    hook of theirs failed. With no line editor there is no `B`.
  - A prompt drawn again (a job's notice, Ctrl+L, a new width, their
    `zle reset-prompt`) sends nothing new.
  - A program that dies on the alternate screen has its `D` there.
  - The line said is the one typed: for `r`, that is `r`.
  Its public tests are `tests/flux_shell_tests.rs`, and
  `tests/pty/`, which start a real `/bin/zsh` on a PTY with a made-up
  home, the test's own environment and no history, and are skipped
  where there is no zsh. `screens.rs` is the proof the design of
  blocks stands on (T2c): the screen at each mark's own byte.
  `startup.rs` and much of `hooks.rs` run one session with the script
  and without, and hold what the person would see to be the same.
  (Claude's, not yet read by Matt: how a script is loaded and named,
  that a `Marks` needs written files, where each mark is sent from,
  and that marks go to `/dev/tty`.)
- `flux-pty`: a PTY with a program on it. The only crate that names
  `pty-process` or `rustix`, and neither's types are in its public
  API; it names none of Flux's crates, so a size is plain numbers
  (`PtySize`: columns, rows, and a cell's width and height in
  pixels, 0 where unknown; the screen's pixels are told both ways
  or neither, as a program would believe a size with one side
  filled in; `tells_pixels` says whether a program on a PTY of
  that size is told them, for whoever hands the size over to say
  when it is not). `start` is handed a `Start` (program,
  the name it is started under, arguments, environment to take out
  and to set, folder, size) and gives a `Started`, three values
  that can each go to a thread of its own: the `Pty`, a
  `PtyReader` (`Read`) and a `PtyWriter` (`Write`). The program is
  the leader of a session of its own with the PTY as its
  controlling terminal, which `pty-process` does between the fork
  and the exec: there is no `unsafe` here. The PTY has its size
  before the program starts. An open that lost a race is opened
  again, up to 8 tries (`open.rs`): a Mac's kernel answers an open
  of a new PTY with its own "open again" (error -6) when another
  open took the same one first, 3 times in 8,000 with 16 threads
  opening at once, which the tests do. A `StartError` says what failed: a
  folder that is not there (`NoFolder`, checked first, the old
  Flux's rule: the caller falls back, not this crate), no PTY left
  (`NoPty`; a Mac allows about 511), a PTY that did not take its
  size (`NoSize`), a program that is not there (`NoProgram`), or
  one that did not start (`NotStarted`, with its cause). `Pty::resize` tells the program a new size. The read
  side says the end (`Ok(0)`) once the program and all it started
  have closed the PTY, on Linux too, where the system says it as
  an error. Dropping the `Pty` hangs the program up (`child.rs`,
  the old Flux's way): one signal, sent on the dropping thread and
  never waited on, and a thread of its own that waits for the
  program to end, kills it if it has not within a second (20 tries
  50 ms apart, counted, so no clock is read; the old Flux gave
  200 ms), and reaps it. Nothing is joined. Whoever holds the read
  side reads on to its end after the drop: on a Mac a program
  cannot finish ending while its PTY holds what nobody reads. Its
  tests that need no PTY are `tests/flux_pty_tests.rs`, among them
  that only this crate names the two libraries; those that start
  `/bin/sh` on a real PTY are `tests/pty.rs`; those at the foot of
  `open.rs` and `size.rs` are of what is not public.
- `flux-shellsession`: one running shell, a file a thing. A
  `ShellSession` (`session.rs`) is a `flux-terminal` `Terminal`
  behind a lock, the shell's `flux-pty` PTY, a thread that reads
  the PTY and feeds the terminal, and a thread that writes to it.
  `start` is handed a `flux-shell` `Launch`, a size (`flux-math`'s
  `TerminalSize`: the cells, and one cell's pixels), a
  `flux-terminal` `TerminalSetup`, what its terminal is made
  with, and a wake, a
  plain function: it names neither the window nor the engine. The
  setup holds the colors its program is answered with when it asks
  what a color is, how many lines of scrollback its terminal
  keeps and the nonce its marks are read by: the terminal is made with it, and nothing
  changes any after. It
  takes the `Launch` apart with every field named, so one it gains
  stops the build there. It checks the folder and forks the
  program on its caller's thread, the one that draws: that is let
  stand, as neither waits on the program. Its `StartError` has a
  `NoFolder` of its own, taken out of the PTY's error, so whoever
  falls back to another folder need not name `flux-pty`; the rest
  stays behind `Pty`.
  Whoever holds a session is drawing, so nothing it calls waits on
  the shell: `latest` takes the lock for one take and gives the
  terminal's `Latest`, the frame and whether the shell has ended
  under one hold; `resize` is handed a `TerminalSize`, tells the
  screen its cells, then tells the PTY the cells the screen really
  took and the cell's pixels as they were handed in, in one
  telling, so a program is sent one signal for a size that differs
  in both; `show` says whether its pane is
  on screen; `scroll` moves its pane's view some rows through what
  its program wrote (`flux-math`'s `RowsUp`) and `rest` puts the
  view back at rest, each `Terminal`'s own under the lock, as a
  new size is told, so each waits for one step of the reader at
  most, and neither wakes anyone: whoever asked takes the frame
  after; `send` queues bytes typed to the shell, and says what
  became of them (`Sent`: `Taken`, or `Refused`), at once and
  without waiting. One holder is
  meant, and the type says so: `resize`, `latest`, `show`,
  `scroll` and `rest` take
  `&mut self`, as two sizes told at once could reach the PTY out
  of order (`send` takes `&self`: its queue keeps the order).
  The screen is told cells and never pixels: a size that differs
  from the last in a cell's pixels alone (a window moved to a
  screen of another scale) changes no row, and the take after it
  gives no frame for it, as the terminal takes the cells it was
  last told as nothing new. What the PTY is told is
  made in one place (`told.rs`, `Told`), the one conversion of the
  cell's pixels between the renderer and the PTY: each side goes
  from `u32` to the PTY's `u16` by `u16::try_from`, and a cell
  with a side that does not fit is told as not known both ways (0
  by 0), never cut to fit. Where the program is told no pixels
  (such a cell, a cell of none, or a screen whose pixels the PTY
  cannot keep, which is `flux-pty`'s rule) it is a warning in the
  log, once for each cell and not at each new size. The line that
  says a shell started names its cells and the cell's pixels. The
  reader
  (`reader.rs`) reads up to 64 KiB (`STEP_BYTES`, Alacritty's
  figure), takes the lock, feeds that one step, lets go, and round
  again; it writes nothing itself and reads no clock. The lock
  (`fair_lock.rs`, `FairLock`, `std` only) is handed over fairly,
  which a `Mutex` alone does not promise: everyone takes a turn
  first and gives it up only once they hold the value, so a thread
  that waits for the value holds the turn, and the reader, coming
  round, stops at the turn. Whoever draws waits for one step at
  most. No guard leaves the crate (`shared.rs` takes the lock,
  does one thing and lets go), and a lock whose holder panicked is
  handed to nobody again: such a session is taken as ended, and
  every `latest` of it says so with no frame.
  `wakes.rs` says when the wake is called: after a step, once,
  and not again until a frame is taken (the take clears it before
  it takes, so a read that lands meanwhile wakes again, sometimes
  for a frame that already has it); a session not shown is woken
  for no step, only for its shell's end. Shown again it is woken
  once if its screen changed meanwhile, or if a wake was out when
  it was hidden and no frame was taken since: whoever was woken
  may have taken none, and would never come. One wake too many is
  a take that finds nothing; one too few is a stale screen. The
  contract: a wake is answered by a take, whether or not the pane
  is shown, and whoever takes keeps the frame, as a take while
  hidden has seen what changed. The wake is called on the reader's
  thread, and by `show` on its caller's own. What is on its way
  to the program goes to the `Outbox` (`outbox.rs`): a queue, and
  a thread that writes it to the PTY, so nobody who sends waits on
  a write. It is of two kinds: what is typed (`typed`, which
  `send` calls) and what the program is answered, where
  the cursor is or what a color is (`answer`, which the reader
  calls with all that one step of the terminal's `feed` gave
  back, a color's answer among the screen's own, so a flood of
  questions about colors waits under the bound for answers as
  any other does). Both go
  through the one queue, so all of it is written in the order
  sent, and each send in one piece, as a program sent part of an
  answer would read the rest as typed. What waits to be written
  has a bound, and each kind its own (`waiting.rs`, `Waiting`, a
  count of bytes; `MOST_TYPED_BYTES` and `MOST_ANSWER_BYTES`,
  1 MiB each), so neither crowds out the other: with one bound
  for both, a paste still unread would have the answer a program
  then asks for refused, and the program would wait for it for
  ever, and a flood of questions would have every key refused. A
  send is taken, whole, while less than its kind's bound waits,
  and refused, whole, once the bound or more does. So what waits
  is never more than the two bounds and one send of each kind,
  no send is cut, and one larger than its bound (a paste) is
  taken whenever the program keeps up. Whether there is room and
  the taking of it are one step of one number, so two senders at
  once cannot both take the last of it, and whoever sends takes
  no lock and never waits: not on the queue, which has no bound
  of its own, and not on a count, which the thread changes after
  a write and never holds across one. A send is written in as
  many writes as the PTY takes it in, and what each write took
  stops waiting then, so a large send counts for less as it goes
  and what is typed meanwhile is refused only while a bound's
  worth truly waits. A write that is interrupted is tried again.
  A send refused is dropped. Nothing tries it again. `typed` says
  which it was (`Sent`), and `send` hands that on, `#[must_use]`:
  whoever pasted says a paste refused on screen (`flux-engine`),
  and a key's answer is let go by name. `Taken` is taken to be
  written, not written: a send taken and then dropped with the
  queue at the thread's end is still `Taken`. A send of no bytes
  is `Taken`, as there was nothing to refuse. An answer's refusal
  is told to nobody. A refusal is also a warning in the log, in its kind's own
  words (the program is not reading what is typed; the program
  asks and does not read its answers), once: a refusal is not
  said again until a send has been taken while less than half
  the bound waits, which is itself said once, at debug, as sends
  taken again. Between half and the bound, sends are taken and refused
  with nothing said, as a program that reads slowly sits at the
  bound and would else be a warning for each send written. No
  line says a byte of what was sent, or how many. The thread ends
  when every sender is gone, or at the first write the PTY
  refuses or takes none of; what waits then is dropped, and a
  send after that is refused, which is said once, at debug. The
  end is marked on every way out of the thread, a panic among
  them (`MarksTheEnd`, as the reader's `SaysTheEnd`): else what
  waited would stay counted, and every send after would be
  refused as too much waiting. A send counted and queued in the
  moment between a refused write and that mark is dropped with
  the queue, unsaid. A send of no bytes is not queued. What is
  accepted, and not solved. A write refused part way through a
  send has already given the program its first part. Order is
  kept, so a key typed behind what waits for a program that reads
  nothing waits its turn, Ctrl+C among them, and once the bound
  of what is typed is reached it is dropped with the rest. Only
  the bytes are counted, so many tiny sends cost more than their
  bytes: a mebibyte of eight-byte answers is on the order of ten
  megabytes of allocations, by reckoning and not measured, which
  is bounded and not counted. Every answer from one step of the
  reader is one send, so those are taken or refused together.
  And a write waits for as long as the PTY is open and unread: a
  job that keeps it open after its shell has gone keeps the
  thread in its write, which is for the step that closes panes.
  At the end of what
  the program writes the reader says the shell has ended, to the
  terminal and under the lock (`Terminal::end`), so the take that
  says the end has all that was read before it, and wakes, shown
  or not. Dropping the session hangs the shell up and
  joins nothing: the reader reads on to the shell's own end,
  feeding nothing and waking nobody, and the writer ends with it:
  one held in a write, with megabytes waiting behind it, is
  refused that write once the shell and its jobs have gone (seen
  on a Mac: an input/output error), and what waited is dropped.
  A shell that ends by itself is reaped when its session is
  dropped, not before. The engine holds one for each pane
  (`flux-engine`'s `shell_sessions.rs`).
  Its tests that need no PTY are `tests/flux_shellsession_tests.rs`
  (what it may name, no clock, no guard in its public face); those
  that start `/bin/sh` on a real PTY are `tests/pty.rs`, two of
  them of the pixels: the shell's program reads from the system
  the screen's pixels it was started with and each new size's,
  those of a size that differs in the cell alone and none where
  the cell is too large; and a size that differs in a cell's
  pixels alone signals the program. One is of the colors: the
  shell's program asks its background and reads the one the
  session was started with, ended by a bell as it asked, and
  asks a gray of the 256 and reads it ended by ST
  (`flux-testpty`'s script for the first). One is of the view:
  after a flood, a view scrolled ten rows up is taken as the
  lines ten before the screen's, a scroll of none gives no
  frame, and at rest it is the screen again. Those at
  the foot of its files are of what is not public: the lock (two
  threads, counted in the holder's steps and not in time), the
  wakes, the reader's loop on made-up bytes, what waits, what a
  PTY is told of a size, and the
  outbox (a made-up PTY held in its write and let go by the test,
  so what is taken and refused is counted and not timed). The
  `prompt` example starts `/bin/sh` in a folder of its own, with a
  made-up cell, and prints its screen as text.
- `flux-clipboard`: the system's clipboard, to read (Matt's yes to
  the crate and its library, 2026-12-22). The only crate that
  names `arboard` (version 3, with its default features, as the
  old Flux had it: the one feature is what reads a picture), and
  none of its types is in the public API; it names none of Flux's
  crates. A `Clipboard` is made without asking the system for
  anything: the system's clipboard is opened at the first `read`,
  so one that cannot be opened is that read's error and no
  failure at start, and is tried again at the next. `read` gives
  what the clipboard holds as one value, `Held`, in the old
  Flux's order (its `handle_paste` and `Board`): `Files`, their
  paths, where any were copied; else `Text`, where there is any;
  else `Picture`, a picture and no text; else `Nothing`. Each
  kind is asked for only where the one before it gave nothing, a
  picture last, as the system reads one whole to say it is
  there; a picture that is there and could not be decoded is a
  `Picture` all the same, and a warning. A kind the clipboard
  has none of is no error; any other failure of a read ends it
  (`ClipboardError`: `NotOpened`, or `NotRead` with which `Kind`,
  each keeping its cause). A file's path is handed on as the
  library gave it: the old Flux took a return off the end of
  each, which `arboard` 3.7.0 takes off itself as it splits the
  list of copied files (`paths_from_uri_list`), so a second one
  taken off would be a name's own. On X11 a read that timed out,
  after the library's 4 seconds, comes back as "nothing there"
  and cannot be told from it: a clipboard whose owner hangs reads
  as an empty one. The rule is a private function over a private
  trait of the three reads (`board.rs`), so it is tested with a
  made-up board: no test and no example reads the real
  clipboard. `Held` prints its kind and never what it holds
  (`Files(hidden)`), as what was copied is no line of the log's.
  It only reads: nothing here sets the clipboard yet. A read
  waits on the program that owns what was copied, and where it
  is made from is its caller's to answer for (`flux-engine`,
  below, "Paste"). Its public tests are
  `tests/flux_clipboard_tests.rs`: what is printed, the errors'
  words and causes, that a clipboard is made without the system,
  and that only this crate names the library and no public item
  is written with its types.
  Those of the rule are at the foot of `board.rs`. (That the
  clipboard is opened at the first read and not at start is
  Claude's, not yet read by Matt.)
- `flux-file`: reads and writes Flux's own files, so no other
  crate checks, opens, versions or changes one. All but
  `keep_private` (last) is of its TOML files. Reading gives a
  file up to its table. `read` refuses
  what is not a plain file (a pipe would hang the start) or is past
  the format's size, parses the TOML (a mistake is given its line),
  and reads `version`: left out, it is 1, as in the old Flux. A
  `Format` is a file kind's list of migrations and its size limit;
  each `Migration` turns one version's table into the next's, and
  the current version is one more than there are, so the two cannot
  disagree. A file from a newer Flux, or one whose version cannot be
  told, is not read at all (`FileError`): no part of it is guessed
  at, and the file is left as it is. `parse` does the same for text
  compiled in. `set` writes, ported from the old Flux's: each
  `Change` (a table, a key, a `NewValue`) is set in the file and
  every other line, comment and blank line is left as the person
  wrote it, with the file's line endings, permissions and its being
  a link. The new text is written beside the file and moved into
  place, so a failure leaves the old file whole. A file `read`
  would refuse, one in an older format, a read-only one, or none at
  all is not written (`WriteError`). `create` makes a file where
  there is none, with its folder, holding text that is first read
  as `parse` reads it; it never writes over a file that is there
  (`CreateError`). A `Writer` is one file as something to send changes to:
  a thread of its own writes them with `set`, so whoever asks (the
  thread that draws) never waits on the disk. Changes that pile up
  while one is written go in together, and of several for one key
  only the last is written. What became of each write is told to
  the `report` it was started with, on the writing thread. A
  dropped `Writer` has written all it was sent, so nothing is lost
  when Flux closes. Reading at start stays on the main thread: the
  window's title and size are settings, and there is no window yet
  to keep waiting. The only crate that names `toml_edit`, and none
  of its types is in the public API. What it gives back has no `version` line: the reader
  of the table need not know what version the file was.
  `keep_private` (`private.rs`) is for a file that is all Flux's
  own, a shell's script: handed the file, its text and the topmost
  folder that is Flux's, it sees that the file holds that text and
  no other, and that nobody but the person can read or write it
  (0600) or those folders (0700). What is so already is left alone;
  else it is put right, the text written beside the file and moved
  into place as `set` moves it. A failure names the file or the
  folder and which of these it was (`KeepError`). (It is Claude's, not yet read by Matt, and
  so is its place in this crate.)
  Its public tests are `tests/flux_file_tests/`, a file for each
  subject; those of what a change does to a file's text make a
  file of that text and `set` it. The three left at the foot of
  `writer.rs` are of what is not public: which of several changes
  to a key is kept (`latest`), the writing thread's loop (`work`),
  and a writer whose thread has ended.
- `flux-theme`: themes, ported from the old Flux's: colors and nothing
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
- `flux-paths`: where Flux keeps its files, and the only crate that
  reads the environment for them: `config` gives the settings folder
  (`~/.config/flux`, or under `$XDG_CONFIG_HOME`) and `state` the one
  Flux writes for itself (`~/.local/state/flux`, or under
  `$XDG_STATE_HOME`), each a `NoFolder` error when nothing names one.
  `main` asks it and hands each crate its folder; no other crate
  works a folder out. It depends on none of Flux's crates.
  `config` and `state` read the real environment, so its one public
  test is of `NoFolder` (`tests/flux_paths_tests.rs`); the rule that
  picks a folder is private, handed a made-up environment by the
  tests at the foot of `folder.rs`.
- `flux-config`: the settings file, ported from the old Flux's: the
  same `config.toml` in the same folder (which `main` hands it), so
  the old and the new Flux read one file. Where there is none,
  `create_default` writes the old Flux's default file, comments and
  all (`default-config.toml`, compiled in), so a person has a file
  to change and Flux one to save in. A setting the old Flux had
  not has its line there too (`[terminal] option_as_alt`); the old
  Flux passes over a key it does not know. The old Flux also wrote its
  default over a file it could not read, after a backup; this one
  leaves such a file as it is. Otherwise Flux writes it only to
  keep a setting the person changed in the window: one line, through
  `flux-file`'s `Writer`. `SettingsFile` is the file as something to
  save in, with a method for each such setting
  (`save_sidebar_width`), which knows the line's table and key.
  Read as a theme is, leniently and reported strictly: each setting
  that can be used is, and each mistake is a `Problem` while the rest
  applies. Every setting of the old format is known. A setting Flux
  reads is one row of the table in `constants.rs` (`settings!`, as
  `flux-keys`' actions are): its section, its key and its kind, which
  holds what the setting may be and what it is when the file does
  not set it. The kinds (`setting.rs`) are on or off, a whole number
  and a number (each from a least to a most), text, and a name (a
  theme's: the table can list no choices for it, and it has no
  default), and a choice from a list (`Choice<T>`): each word the
  file may say with the value it reads as, the default a pair of
  its own, so a default cannot name a word that is not listed.
  Reading a choice gives the value, of the row's own type
  (`FontWeight`), which the compiler checks; no reader is handed
  the word. Words are read whatever their capitals, as the old Flux
  read `weight = "Bold"`, and one that is not listed is a `Problem`
  that names those that are and the one kept. `Choice` is the
  crate's own: the public table shows a choice by its words. From
  each row come
  two things: a typed row
  (`WINDOW_WIDTH`, a `Setting<Whole>`), which the code that reads
  the setting names, and its line of `USED`, the list of them all,
  so no setting is read and left out of the list. In that list a
  choice is its words alone (`Kind::Choice`, a `&dyn Words`), as
  each choice's values are of a type of its own. `[font]` is the
  terminal's text (`Config::font`): its family, its size (4 to 200
  points), its weight and its style (the two choices) and its line
  height (0.5 to 4 times the size), with the old Flux's ranges and
  defaults. `[theme]` is `Config::theme`: its `name`, and
  `bold_is_bright`, on or off and on where the file does not set
  it, the old Flux's: bold text is drawn in the bright one of its
  color. It is no color and not a theme's to say, so it is here
  and in no theme file, and goes with whichever theme is in use.
  `[sidebar] rail`, off where the file does not set it, starts the
  sidebar as a rail (`Config::sidebar.rail`). It is read at start and
  never written: the old Flux's key changed the form until Flux
  closed, and only its settings page wrote the line. `animate`, on where
  the file does not set it, is whether a rail slides open and closed
  or jumps.
  `[cursor] style` is the shape of a pane's cursor where its
  program asks for none (`Config::cursor.style`, the crate's own
  `CursorStyle`), a choice of the old Flux's two words: `"block"`,
  the default, and `"underline"`. A bar is not offered: the old
  and the new Flux read one file, and the old one refuses a word
  it does not know. A program may still ask for one. (That no
  third word is offered, and why, is Claude's, not yet read by
  Matt.) `[cursor]
  blink` stays in `LATER`: no cursor blinks yet.
  `[scrollback] lines` is how many lines a pane keeps of what has
  left its screen's top (`Config::scrollback.lines`): a whole
  number from none to 10,000,000, the old Flux's most, and 10,000
  where the file does not set it, the old Flux's default. None
  keeps nothing. It is a count of lines as a program wrote them,
  whatever they wrap to (`flux-blocks`).
  `[window]`'s `padding_horizontal` and
  `padding_vertical` are the room kept clear round the panes
  (`Config::window.padding`, a `flux-math` `Padding`): each from
  none to 400 points, the old Flux's range (`PADDING`), and 10
  where the file does not set it, as its default file says.
  Which of a Mac's Option keys are sent to a program as Alt is a
  setting (Matt, 2026-12-22). It is `[terminal] option_as_alt`
  (`Config::terminal.option_as_alt`, the crate's own
  `OptionAsAlt`), a choice of four words: `"none"`, the default,
  `"left"`, `"right"` and `"both"`. (Its section, its key and its
  words are Claude's, not yet read by Matt. `[terminal]` is the
  old format's section for what a program in a pane is sent and
  may do; `[keys]` holds only actions and their chords, and
  `[input]` is the old Flux's input box.) Off a Mac it changes
  nothing, and the default file says so.
  `value.rs` reads
  one setting: a kind says what a written value is or what is wrong
  with it (`Mistake`), and `read` adds which setting it was and
  keeps the row's default. `Config::from_table` is the one place a
  `Config` is made and the one list of what is in it;
  `Config::default` is what it makes of an empty table. So a range
  or a default is written once, in its row, and a new setting is a
  row, a field of `Config` and a line there. `USED` is public for
  the settings screen that will be drawn from it; that step adds
  what the screen needs besides. `LATER` is the settings Flux will
  read, names only, so the old Flux's file reads with no complaint
  and the log lists what waits. A setting leaves `LATER` for a row
  of the table in the step that uses it.
  The file itself is read by `flux-file` (`FORMAT` in
  `constants.rs`); a change to the format is a migration added
  there, never a second reader. Values only: of Flux's crates it
  names only `flux-math` and `flux-file`. With `flux-theme` and
  `flux-file`, the only crates that name `toml`.
  Its public tests are `tests/flux_config_tests/`, a file for each
  subject; those of what a file's text reads as make a file of that
  text and `read` it. Those of the table (`table.rs`) try every row:
  its default lies in its own range, a value past either end is
  refused, the default file agrees with it, and each word of a
  choice is taken and reads as the default only if it is the
  default's. The two left at the
  foot of `write.rs` are of what is not public: how a width is
  written, and which line of the file it is.
- `flux-testgpu`: for pixel tests only, a `[dev-dependencies]` entry
  and nothing else: `or_skip` runs a test where a GPU opens, skips it
  where none does, and fails it where none does and
  `FLUX_REQUIRE_GPU=1`.
- `flux-testpty`: for the tests that start a program on a PTY, as
  `flux-testgpu` is for pixels: `or_skip` is handed what a start
  gave and who says whether an error is "this cannot run here" (no
  PTY opens, as in Claude Code's sandbox, or the machine has no
  zsh). Such an error skips the test and says why, or fails
  it where `FLUX_REQUIRE_PTY=1`; any other is handed back for the
  test to judge. It names neither the PTY's crate nor the
  session's, so both use it, and the engine. It keeps one thing
  more for them (`constants.rs`): `WINDOW_SIZE_SCRIPT`, lines for
  `/bin/sh` that ask the system what a program's terminal is,
  pixels and all, and write the answer to a file
  (`WINDOW_SIZE_FILE`: rows, columns, and the whole screen's pixels
  across and down). `stty` prints no pixels, so perl asks, which a
  Mac and Linux both have; where there is none the file says so
  (`NO_PERL`) and the test fails saying why. And
  `BACKGROUND_SCRIPT`, lines for `/bin/sh` that ask the terminal
  its background (`OSC 11 ; ?`), read the 24 bytes of the answer
  with the terminal neither echoing them nor waiting for a line,
  and print it on a row that begins with `BACKGROUND_SAID`. Such a test starts `/bin/sh` and
  never the person's shell, with a made-up home in a
  `flux-testdir` folder, a fixed prompt and no history file, and
  waits for a state it names up to a deadline: none sleeps and
  hopes. They live in a test program named `pty`, as the pixel
  tests live in `capture`. The name is a stand-in until one is
  chosen.
- `flux-testdir`: for tests only, as `flux-testgpu` is, ported from
  the old Flux's test harness: a `Scratch` folder for one test's
  files, made empty (with the files asked for) and removed when it is
  dropped, so a test that fails leaves nothing behind. Any test that
  needs files on disk uses it; none makes its own folder. A test
  names its folder, or `Scratch::for_this_test` names it for the test
  that asks (the test runner names each test's thread for the test),
  for a helper that many tests call. That is one folder a test: a
  test that needs two at once names them.
- `flux-testscene`: for tests only, as `flux-testgpu` is: what the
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
- `flux-testlog`: for tests only, as `flux-testgpu` is, ported from
  the old Flux's: `logged(|| work())` gives back what the work
  returned and what it logged on its thread, and `at` keeps one
  level's lines. `logged_by` gives each `Line` with who logged it
  (its target, the module it came from), for a test of what one
  crate logs while a crate it calls logs too. `logged_here` gives
  what the thread that asks has logged so far, for work on a thread
  the test did not start: the engine's test of marks asks it in a
  shell's wake, which is called on that shell's reading thread.
  Asked on a test's own thread inside `logged`, it takes that one's
  lines; asked before any `logged` has set the logger, it fails.
  Tests running side by
  side never see each other's lines. It holds the one exception to
  "no globals" (below).
- `flux-window`: the operating system's side, the window and its event
  loop. winit lives here and nowhere else, and no winit type is in its
  public API. It opens the window (winit makes one only inside its
  running loop), hands it to the engine, and keeps only the engine,
  which it calls through the `App` trait. Each time the loop is
  about to sleep it asks the app when to wake it (`before_sleep`,
  the old Flux's way) and sleeps until then, or until the system
  sends an event; with nothing on a clock it sleeps until an event.
  Another thread wakes the loop through a `Waker` (`waker.rs`),
  which `run` hands the app's `start` beside the window: it is
  `Clone`, `Send` and `Sync`, and has one method, `wake`. Wakes
  are merged: however many are sent before the loop takes one, the
  loop is woken once and calls `App::woken` once, which says only
  that there is something to look at. The loop notes that none is
  waiting before it calls the app, not after, so a wake sent while
  the app is at work wakes it again; a wake that comes with no
  app to hand it to is taken all the same. A wake sent after the
  loop has closed is said once, at debug. What is sent to the loop is
  one private type (`Sent` in `shell.rs`): a pick, or a wake.
  It ends the loop only when
  the app says it is `quitting`: the close button is an input,
  `QuitRequested`, that the app may answer by asking first. The GPU reaches the window
  only through `Window`'s raw handles (`raw-window-handle`). Keys,
  mouse, focus and scale reach the engine as `flux-input`'s `Input`
  through `App::input`; `os_input.rs` is the one file that reads
  winit's events to make them, with the mouse in points.
  The window allows input methods from when it is made (`window.rs`;
  winit keeps them off until asked, and the old Flux never asked),
  so a Mac's dead keys join their letters and Chinese, Japanese and
  Korean can be typed. `os_input.rs` makes `Composing` of winit's
  preedit and `Composed` of its commit; an input method turned off
  ends composing, and one turned on is no input. What winit 0.30.13
  then sends on a Mac is known from its source
  (`platform_impl/macos/view.rs`), as nobody can press a key in a
  test: a plain letter is still a key; a dead key is text being
  composed and then text composed, with neither key's press; a key
  the method does not want (a chord, or Enter with nothing being
  composed) is still a key; and a modifier's own press is a key at
  any time. winit sends an empty preedit before each commit. On
  X11 it sends no key at all while text is composed.
  The window is told which of a Mac's Option keys are Alt when it
  is made (`WindowConfig`'s `option_as_alt`, a `flux-keys`
  `OptionAsAlt`; `option_keys.rs` makes winit's value of it, and
  does nothing off a Mac). That too is known from winit's source
  (`replace_event` in the same file) and not from a key pressed:
  for an Option that is Alt, winit hands on the key with the
  characters it types without Option, Shift still counted, so no
  special character comes and no accent waits for its letter; Alt
  is still said held; the other Option types as before; and with
  Control or Cmd held winit changes nothing for either.
  winit's own `Debug` of an event prints what a key typed and what
  an input method sent, so no log line uses it: `os_input::kind`
  names an event's kind in fixed text, and that is all `shell.rs`
  says of one that comes with no window open.
  `Window` gives its size in points (`size`) and in pixels
  (`pixel_size`, for the renderer), and its `scale`. On a Mac what
  Flux draws reaches the window's top, under a title bar that shows
  only its red, yellow and green buttons (`shell.rs`, the old Flux's
  window options); `buttons_width` says how far from the left they
  reach, in points, and is nothing elsewhere. `set_pointer` shows a
  `PointerShape` as the system's cursor. `set_caret_area` tells the
  system where the text being typed is, a rect in points, so an
  input method's list of candidates opens beside it and not over
  it (on X11 only the rect's corner is used). On a Mac it builds the
  menu bar (`menu/mac.rs`) from `flux-keys`' plan, with the app's
  name, its version and the `Keymap` that `main` hands it
  (`MenuConfig`): a line shows the key the keymap gives its action,
  if that key has Cmd in it, so a menu never takes a key that
  would be typed. A key muda cannot show (the plus key) is a
  warning in the log, and the line has none. A line picked is sent
  to the loop, which wakes and hands the app its action
  (`App::pick`). Elsewhere there is no menu bar (`menu/none.rs`):
  on Linux muda would pull in GTK. The only crate that names muda.
  muda keeps one handler for a pick in the whole process, as `log`
  keeps one logger; `menu/mac.rs` is the only place that sets it.
  With no menu bar (one that could not be built is an error in the
  log) Flux still runs.
  Its public face is the window and its loop, which a test cannot
  open, so its public tests are three, of `RunError`
  (`tests/flux_window_tests.rs`). The rest stay at the foot of
  their files, of what is not public: what `os_input.rs` makes of
  winit's events and of a caret's area, the menu's keys and its error (`menu/mac.rs`),
  winit's value for each choice of the Option keys
  (`option_keys.rs`, on a Mac only, where winit has the type),
  how long the loop sleeps (`shell.rs`), and how wakes are merged
  (`waker.rs`, with a counter where winit's proxy would be, which
  only a running loop gives).
- `flux-renderer`: drawing with the GPU. The only crate that names
  wgpu, and no wgpu type is in its public API. It does not depend on
  `flux-window`: `Renderer::new` takes any window that gives raw
  handles, plus its size in pixels, its scale and the terminal's
  face. `Renderer::draw`
  takes a background `Color` and a `DrawList` of colored `Rect`s,
  lines of `Text`, `Icon`s and grids of cells, in points and drawn
  in the order added,
  all in one instanced draw call (`quads.rs`, the pipeline and an
  instance's bytes; `quad.rs`, the values the rest of the crate
  names: `Quad`, `Shape`, `PixelRect`; `shaders/quad.wgsl`).
  `to_quads.rs` turns a draw list's items into the quads that draw
  them (`ToQuads`, which borrows the atlas, the glyphs and the icons
  for one list): a new kind of item gets its arm there, and what
  the arm needs more than a few lines for is a file of its own, as
  a grid of cells is (`cell_grid.rs`).
  `renderer.rs` keeps the surface and the frame, and `gpu.rs` opens
  the GPU.
  A clip is each quad's own: the rect its item shows inside, in
  pixels (every pixel there is, `PixelRect::EVERYWHERE`, for an item
  with none), sent with the instance, and the shader draws no pixel
  outside it. So a frame is one draw call whatever its clips, with
  no scissor and no second pass, and an instance is 112 bytes (96
  before it carried a clip). `clip.rs` (`Clipped`) is where an
  item's quads go: each is given the item's clip, its edges on
  whole pixels as a rect's are, and a quad wholly outside it is
  left out and makes no instance. The old Flux had no clip: a row
  that would have crossed its pane's foot was not drawn.
  The scale makes them pixels there, each edge on the nearest whole
  pixel (`PixelRect`, the renderer's own). A rect may have round
  corners (`rounded`) and an `Outline` just inside its edge
  (`outlined`), drawn by the old Flux's shader math, each edge smooth
  across one pixel. Text is
  the old Flux's, ported: cosmic-text finds the system's fonts
  (`.SF NS` on a Mac), shapes and rasterizes (`glyphs.rs`), and each
  glyph is kept the first time in one 2048-pixel texture packed by
  etagere (`atlas.rs`, `pixels.rs`). A rect samples a white pixel of
  that texture, so rects and glyphs share the one pipeline and keep
  their order. An `Icon` is a name from `flux-drawlist`; `icons.rs`
  maps it to one of Lucide's SVG files (`lucide/`, with its license),
  drawn by resvg at the size it is asked for, in the color it is
  given, and kept in the same texture. The only crate that names
  cosmic-text or resvg, and none of their types is in the public API.
  A view's `Font` names a face; `glyphs.rs` maps `Face::Ui` to the one
  family it loads, and `Face::Mono` to the terminal's family, at the
  font's weight and slant. The renderer is told that
  family when it is made (`flux-font`'s `TerminalFace`), with how
  far apart the terminal's lines are; no method changes it yet.
  Where the family is not installed another stands in (`mono.rs`,
  the old Flux's order): the first installed of Menlo, DejaVu Sans
  Mono, Liberation Mono, Noto Sans Mono, Monaco and Courier New,
  else the installed monospace family first by name. That is said
  once, as a warning naming both. With no monospace font at all it
  is an error in the log, and whatever the system gives is drawn.
  Views lay text out before it is drawn and cannot
  shape it, so `Renderer` implements `flux-font`'s `Measure`, with the
  shaping it draws with. Its `cell` (`cell.rs`) is the terminal's
  cell in whole pixels: across, how far one letter of the
  terminal's family moves the pen at the size asked for and the
  scale, to the nearest pixel; down, the size times the line
  spacing times the scale, to the nearest pixel; never less than
  one pixel either way; handed back in points. The old Flux's cell
  was the font's own advance, a fraction of a pixel, and its
  columns were of unequal widths for it. The last cell measured is
  kept, as views ask at every layout. Each new one, for another
  size or another scale, is named in the log: its pixels, its
  points and the family really used. A line of `Text` in the
  terminal's face is drawn in a line box exactly as tall as the
  cell (`cell::height`, the one rule for both), so a glyph sits in
  its cell as the settings' line height puts it; a line in
  `Face::Ui` keeps its `LINE_SPACING` box. Along the line such text
  is still shaped as the font advances: what is placed by the cell
  is a grid of cells.
  `Renderer` implements `flux-font`'s `CellPixels` too:
  `cell_pixels` gives that cell before it is handed back in
  points, the `PixelSize` it was worked out as, at the scale of
  the moment (`Cells::pixels`, which `cell` and `cell_grid.rs`
  both go through). So the cell a shell's PTY is told is the cell
  a grid is drawn with, and nobody turns points back into pixels
  to say it.
  A `CellGrid` is drawn by `cell_grid.rs`. The grid's corner goes
  on a whole pixel once, and each cell is whole cells from it,
  across and down, so every cell's edge is on a pixel: column 80
  starts 80 cells from the grid's first pixel and row 24 is 24
  cells down at scales 1, 1.5 and 2, from a corner half a pixel in
  as from a whole one. (Each column or row put on its own nearest
  pixel would go a pixel to and fro where the corner is half way
  between two: rows 24 and 26 pixels apart at a scale of 1.5. The
  old Flux's cells were part pixels wide, and it nudged each edge
  onto a pixel as it drew: its `snap.rs`, not ported.) A whole
  `Fill` is
  one quad however many columns it spans, on those same pixel
  cells, so two fills side by side or one above the other share an
  edge and leave no gap and no pixel drawn twice. Which fills come
  before the grid's characters and which after is the fill's own to
  say (`over_text`), and no rule here turns on a cursor or a kind.
  A fill of another kind is part of those same pixels
  (`cell_fill.rs`, `areas`, which is pure and tested with no GPU):
  every part's edges are the span's own or a whole number of
  pixels from one, so no part is off the cell's pixels at any
  scale, and none is outside the span however thick. How thick a
  line is, is not the renderer's to say: the fill says it, in
  points, and the renderer only makes it pixels, to the nearest
  whole one and one at least, so no line is part of a pixel and
  none is gone at a small scale, and cuts it to the span, so a
  line asked for thicker than its cell is the cell. A border is
  four quads that share
  no pixel, the top and the foot from side to side and the left
  and the right between them, so a color that is part clear is as
  clear at the corners as along the sides. A part with no pixel in
  it makes no quad. A cell's glyphs are
  shaped alone, in a line box as tall as the cell, and placed from
  the cell's top left, never by the font's advance. All text in the
  terminal's face stands on one baseline, whatever font each
  character comes from: that of one letter of the terminal's family
  (`Glyphs::mono_baseline`), the old Flux's rule. The shaper gives
  each font a baseline by its own height, and Menlo has no Chinese,
  Japanese or Korean: on a Mac those came from four other fonts,
  which stood up to three pixels apart at a scale of 2. A wide
  character
  starts at its first cell's left edge, as the old Flux had it, so
  what room its font leaves of the two cells is on its right. A
  cell that says `within` is cut at the sides of its columns and
  not at its top or foot, by its quads' clip: half a character does
  not lie over the next one, where the old Flux painted the next
  cell over it. No glyph is made smaller to fit: every Chinese,
  Japanese and Korean one measured fits two of Menlo's cells, and
  an emoji, which may not, is its own step's. In a font whose cell
  is under half its size a wide character is cut. A character the
  terminal gives one cell, whose glyph in another font is wider,
  says no `within` and lies over the next cell: that is the emoji
  step's too. (The cut by a clip, that nothing is shrunk yet, and
  that a plain line of `Text` in the terminal's face stands on that
  one baseline as a cell does, are Claude's, not yet read by Matt.)
  `Glyphs::cell` keeps them (`cell_glyphs.rs`), as the old Flux's
  `joined` kept a cluster's: a character or a cluster is shaped the
  first time it is met at a size, weight, slant and scale, and
  after that a frame is one lookup for each cell and no shaping.
  `Glyphs` owns both things kept of the atlas, each glyph's place
  in it and each cell's glyphs, and `Glyphs::clear` empties both;
  nothing calls it yet, as nothing changes the font.
  A block element (U+2580 to U+259F: halves, eighths, quadrants,
  shades, the full block) and a box drawing line (U+2500 to U+257F,
  but for the three diagonals) are drawn by rule and not by the
  font, the old Flux's way: the font's own is the size of its ink,
  so in a cell three times a letter's height a block is a thin band
  and a box is in pieces. `ruled.rs`
  is the pure part, with no GPU: `parts` is handed a character and
  the cell's size in pixels, and gives the rects of whole pixels it
  covers, each a `Part` with its share of the text's color, or none
  for a character the font draws. A letter costs it one compare. No
  two parts of a character share a pixel, so a color that is part
  clear is the same at a join as along a line. The one exception is
  a block of three quadrants in a cell one pixel wide or tall, whose
  two parts are then on the same pixels.
  `ruled/blocks.rs` reads the table of the 32 (`BLOCKS` in
  `constants/blocks.rs`), each one rect or two in eighths of the cell.
  Every split is made by one rule that drops the fraction (`cut`),
  so `▀` meets `▄` and `▌` meets `▐` at every size, and a piece the
  cut leaves no pixel keeps one. The old Flux's nudging of a
  shape's edges is not ported: a cell here is whole pixels.
  `ruled/lines.rs` reads the table of the 128 lines (`LINES` in
  `constants/lines.rs`, the old Flux's): four arms from the middle
  of the cell to its edges, each none, light, heavy or double; or a
  line in dashes, cut by the same `cut` and counted from the cell's
  near edge, where the old Flux counted from the far one (Claude's,
  not yet read by Matt); or a round corner. A light
  line is an eighth of the cell's width, to the nearest pixel and
  one at least, down the cell as across it; a heavy one is twice
  that, and a double one two light strokes with a light gap. Every
  line is on the middle of the cell by one rule (`band`) and runs to
  its edge, so it meets its neighbor's. The joins are the old
  Flux's to the pixel wherever a double line fits its cell, but not
  how they are made: the old one drew each arm whole, so nearly
  every line covered its middle twice. Here the lines cut a cell
  into five zones each way, the arms say which of the 25 are inked,
  and each run of those is one part: `─` is one, `┼` three, and `╬`
  eight, the most. (The zones are Claude's, not yet read by Matt.)
  A rounded corner (`╭╮╯╰`, `ruled/arcs.rs`) is a true arc, where
  the old Flux drew it square: a part with a `Bend`, drawn as one
  quad, the border of a clear round box larger than its cell, by the
  shader's round corners as they were, and seen only through the
  part's rect. For that a quad may have a clip of its own, which
  `clip.rs` cuts by its item's. The arc's outer edges are the square
  corner's, and its radius is a pixel short of the cell's nearer
  edge, so where it leaves the cell it is a straight line on its
  neighbor's own pixels; in a tall cell the rest of the leg is
  straight. (That it is an arc so made, and its radius, are
  Claude's, not yet read by Matt.)
  `cell_grid.rs` puts the parts where the cell's glyphs would go,
  between the same fills: nothing is shaped and nothing goes in the atlas,
  and weight and slant change nothing. A block in a cluster (a
  selector after it) is the font's, and so is one in a line of
  `Text`, which has no cell.
  A shade (`░▒▓`) is the whole cell in the text's color, a quarter,
  a half or three quarters opaque, and the GPU lays it over what is
  behind the cell, which a cell is not told. That is the color the
  old Flux mixed itself, to a step of 255, as the frame's format is
  not sRGB and so blends the numbers a color is written in. (That
  the GPU mixes a shade is Claude's, not yet read by Matt.)
  Accepted (Claude's, not yet read by Matt): a block cursor on a
  lone `█` shows as no block where the theme's `cursor_text` is its
  background; an underline, a bar or a border, drawn over the `█`,
  is not seen where the `█` is in the theme's `cursor` color, which
  in the default theme is plain text's. A
  selection, when it comes, is a fill too, so a selected `█` would
  show none: the step that builds selection must tint the text's
  color of these characters, as the old Flux did (`ruled_ink`). In a
  cell under 8 pixels wide `▏` is as wide as `▎`, and in one under 8
  tall (14 points at a line height of 0.5 and a scale of 1) `▇` is
  the whole cell, over the row `▔` keeps. A heavy and a light line
  are half a pixel off each other's middle at some sizes; the dashes
  of one cell are not all as long as each other, and run together in
  one of fewer than two pixels a dash; and in a cell of a few pixels
  a stroke of a double line may find no room and is left out. The
  diagonals (`╱╲╳`), Powerline and braille are the font's.
  The snapshot example (`examples/snapshot/`, a file for each
  scene) draws a scene to a PNG at a scale: `shapes` at 1 when
  neither is named, and `card`, a terminal's test card of 80
  columns by 24 rows, with a ruler along the top, the four looks, a
  row of full blocks over a row of every block element in turn, two
  rows of every box drawing character,
  fills (the paper, a fill a row; one
  behind a run of characters; a column and squares of one cell
  each), and a clip that cuts its last column and its last row in
  half.
  On a Mac, while the window changes size, a frame goes up in the
  same step as the window's new size (`metal.rs`: the Metal layer's
  `presentsWithTransaction`), so a resize never shows a frame
  stretched to fit. It is on from `resize` until `end_resize`, which
  the engine calls at the next input: winit does not say when a
  resize ends, macOS sends nothing but sizes during one, and a key
  is an input, so no typed frame waits on the window's step. wgpu
  gives that layer only through `as_hal`, which is `unsafe`: the one
  `unsafe` block in Flux.
  `Renderer::headless` needs
  no window: its `capture` draws the same thing into a texture and
  reads it back as a `Frame` of pixels, which can be written as a PNG
  (`png.rs`, no image crate).
  Its public face is `Renderer`, which needs a GPU, the `Frame` only
  it makes, and `RenderError`: the pixel tests are `tests/capture/`,
  one program named `capture` with a file for each subject (among
  them that the terminal's cell is whole pixels at scales 1, 1.5
  and 2, that a letter at column 80 is drawn 80 whole cells along,
  as a line of `Text` and as a cell of a grid, that every column of
  a full row is drawn the same a whole cell on, that a hundred rows
  from a corner half a pixel in are each a whole cell below the
  last, that one-cell fills side by side and down a hundred rows
  from that corner leave no gap and no pixel drawn twice, that a
  grid between two pixels is drawn as the grid on the nearest one,
  that a glyph sits the same in a tight cell and a tall one,
  that a rect, a line of text, an icon and a grid's cells and fills
  are each drawn only inside their clip, in `cell_fill.rs`, at
  scales 1, 1.5 and 2, that a whole fill is its cell and no pixel
  more, that a foot and a left edge are whole pixels thick on the
  cell's own edge, that a line is as thick as it was asked for,
  one pixel at least and its cell at most, that a border leaves
  the middle clear and draws no corner twice, that a later fill is over an earlier,
  that a character is over a fill of any kind under the text, that
  on a full block a fill of any kind over the text is its own
  pixels and one under it none, that a foot over the text is over
  a letter's tail, that fills over the text keep their order, and
  that each kind is cut by its clip on either side of the text, in
  `blocks.rs`, at those scales and at
  line heights 1.2 and 3, that two by two full blocks are one rect
  with no seam, that Claude Code's mascot is ink where a quadrant is
  on and the background where it is off, to the pixel, and each
  shade's color, and in one tall cell that a block is cut by its
  clip and that bold italic changes no pixel of one, in `lines.rs`,
  at those scales and line heights, that a box in each stroke is one
  unbroken ring, that a table with tees and a cross has no gap, that
  a part-clear color is one color on every pixel of every line, and
  that an arc is its square corner at the edges it runs to and shows
  nothing past its cell, in `wide.rs`, at the same, that a wide
  character's ink is in its two cells and nowhere else, that ink
  wider than its two cells is cut at their edge, that the
  letter after it is where it is after two letters, that a cut one
  is its first half (those four skipped where no font on the
  machine has `世`), and that a block of two cells is every pixel of
  both, and, in
  `cell_pixels.rs`,
  that the cell in pixels is the cell in points times the scale,
  whole, at scales 1, 1.5 and 2, follows a new scale, and is the
  pixels each way that one cell of a grid is drawn), and its other public
  tests are four, of `RenderError`
  (`tests/flux_renderer_tests.rs`). The rest stay at the foot of
  their files, of what is not public: among them the parts each
  kind of fill is made of (`cell_fill.rs`), those a character
  drawn by rule is made of (`ruled.rs` and `ruled/`, at every width
  to 40 pixels and every height to 100; and at the foot of
  `constants/lines.rs`, each line of the table against its
  character's Unicode name), and those that open a
  GPU, and are skipped where none opens, as a pixel test is: at
  the foot of `to_quads.rs`, that a list's quads, with clips and
  with none, are one run in the list's order, a fill one quad
  before its grid's characters or, over the text, after them, and
  that a block element is rects
  and no glyph; and at the foot of `quads.rs`,
  that such quads are one run of instances for the one draw call.
- `flux-views`: what Flux shows, built SwiftUI's way. A `View` lays
  itself out in the bounds it is given, adds itself to a `DrawList`
  (`draw`), and says what of it is under a point (`hit`), both from
  the same layout. A `Hit` is a place and never a deed: a `Button`
  with its `Action`, a part of one surface (`SidebarHit::Row`), or a
  pane of the tab in front (`Hit::Pane`, by its id). The
  same hit means one thing to a left press, another to a right one
  and another to a resting pointer, and the engine decides which; a
  new thing to press is a new variant, and the compiler asks the
  engine for its arm. A hit also says whether a pointer resting
  there changes what is drawn (`shows_the_pointer`: a button and a
  row do, the search field and the edge do not). What is on screen is one of three kinds
  (Matt, 2026-12-20). What Flux is about (the `Mux`, the settings, the
  theme, the keymap) is a crate of its own that draws nothing. A
  thing on screen with state of its own is one object that holds its
  state, takes its input and draws itself (`Sidebar`, `TextField`): no second
  type holds its state for it, and `draw(&self)` cannot change it. A
  thing on screen with none is a plain value built for one draw and
  dropped (`IconButton`, `Tooltip`, `NoticePill`, `TitleBar`,
  `PaneView`, `Root`). Nothing that
  can be worked out is stored: the mark under the pointer is worked
  out at each draw. `Root` is the whole window, built for one draw
  or hit from what the engine's state holds
  (`Root { sidebar: &Sidebar, .. }`). It lays a
  `TitleBar` across the top, Flux's own strip where the system's title
  bar was, with the sidebar button right of the window's own buttons;
  the sidebar and the main area start below it. The `MainArea`
  (`main_area.rs`) holds two things. One is its padding, which it
  is made with: the settings' `[window] padding_horizontal` and
  `padding_vertical`, applied as the old Flux applied them, to the
  room all the panes share and never inside a pane, so two panes
  are a gap apart and no more. `MainArea::panes_room` is the one
  function that works that room out, the main area less the
  padding at each of its sides (`Rect::inset`): what is drawn,
  what a press lands on and `Root::panes_room`, which the engine
  sizes the shells by, all come from it, so they cannot disagree.
  The other is the gap a press took hold of,
  as the sidebar holds its edge: `take_hold`, then `drag` hands the
  mux each move, with the least a pane may be, until `let_go`, or
  until the mux says the gap is gone. `MainArea::split` splits the
  pane in focus with that same floor. The floor is the old Flux's
  rule (`pane.rs`, `floor`): 20 columns and 2 rows of the terminal's
  cell (`LEAST_PANE_COLUMNS`, `LEAST_PANE_ROWS`) and half a cell
  more each way, so a pane at its floor still holds them once its
  room is cut to whole cells. Both are handed the cell, so the floor
  grows with the font. The padding adds nothing to it: it lies
  outside every pane, so a pane at its floor still holds its 20
  columns and 2 rows. The old Flux's floor was two rows over its
  input box; that box's height joins this one when the box is
  built. It reads the tab in front
  from the `Context` and draws its panes as the old Flux did, a
  line down the middle of each gap (`divider`) and, while the tab
  has more than one pane, a line round the pane in focus
  (`pane_accent`) that runs over a gap's line where the pane meets
  another and along the main area's edge where it does not. A
  gap's line and the outline go on through the padding to the main
  area's own edge (`reach`, the old Flux's `room` and `outer`): the
  padding is inside the outline. Under
  those lines each pane draws what its shell shows: a `PaneView`
  (`pane.rs`), built for one draw from the pane's `PaneFrame`,
  adds one `CellGrid` from the pane's top left, clipped to the
  pane, at the size of the terminal's font; a blank cell adds
  nothing, and no cell past the columns and rows the frame says
  are drawn (`PaneFrame::drawn`): its screen's, and a row more
  for a frame scrolled to between two rows. Such a frame
  (`scrolled_off`) has its
  grid start that part of a cell's height above the pane's top,
  in points: the clip cuts the first row's top and the last
  row's foot. The view holds no rule of its own for the row
  more, and the cursor is held to the same size (`DrawnIn`'s
  `drawn`).
  The view knows no pixel of it: the renderer puts the grid's
  corner on a whole pixel, as it does any grid's. Each
  cell is drawn as its program asked. How is worked out in one
  place, `look.rs`, with no draw: `Looks` is the theme and the
  terminal's style (`TerminalStyle`, below), and its `of`
  turns a `flux-cells` `Cell` into a `Look`: the color of its
  text, or none where no character is drawn; the color behind it,
  or none where it stands on the pane's own; its weight and its
  slant. Every rule there is the old Flux's. The default
  foreground is the theme's `foreground`. What each of the 256
  is, is the theme's to say (`Theme::indexed`): the views hold no
  number of it. Bold text in one of the
  first eight colors takes its bright one where `bold_is_bright`
  is on, and not while it is dim too. Swapped colors put the
  text's color behind the cell, the theme's `foreground` where it
  is the default, and the background's in the text. Dim text
  keeps 0.66 of its color and takes the rest from what it stands
  on (`DIM_STRENGTH`), after the swap. Whether a cell's character
  is drawn is the cell's to say (`shows_its_character`): hidden
  text and a space show what is behind them and no character. A
  cell that is bold or italic is
  drawn as it says, bold upright or regular italic, and only a
  cell that is neither takes the weight and the slant of the
  settings' font. What is behind the cells goes in the grid as
  `Fill`s, and a row's fills are a function of that row's looks
  and of nothing else (`fills` in `pane.rs`): one for each run of
  cells side by side with
  the same color behind them, text in them or none, and none for
  a cell on the default background, so a status line is one fill
  and an empty screen none. A run ends where the color changes,
  at a cell on the default background and with its row. Three
  types are named `Cell`, and where two of them meet each has one
  alias: `flux-cells`' is `Written` and the draw list's is `Drawn`,
  in the views and in the engine, and the library's is
  `LibraryCell` in `flux-screenbuffer`. The pane draws its
  program's cursor too, as one more fill of the same grid, in the
  theme's `cursor`, on the cursor's one cell and added after every
  row's own, so it is on its cell's pixels, over what is behind
  that cell and cut by the pane's clip with the rest. On either
  cell of a wide character it is on both, in every shape, and a bar
  at the first one's left edge: the old Flux's rule. The frame's
  row says which cells those are (`flux-cells`' `columns_of`), and the
  frame's cursor stays a place. A wide character whose second cell
  was erased, or is past the last column drawn, has one: the cursor
  on it is one cell, and so is its ink (`wide.rs`, `shows_within`). It is a
  place and no cell of a row's: past a line's last character, on
  a row nothing is written on and on a screen with no row at all
  it is drawn all the same. `cursor.rs` says what is drawn, with
  no draw (`DrawnCursor::of`): nothing where the frame has no
  cursor, where its program hid it, or where it is on no cell of
  the frame's own size; else, in the pane a key typed now would
  go to, the shape the program asked for, and the settings' where
  it asked for none (a block is a `Whole` fill, an underline a
  `Foot`, a bar a `LeftEdge`); and in any other pane, and in every
  pane while the window has not the keyboard, a `Border`, whatever
  shape was asked for: where a cursor is, and that typing does not
  go there. The old Flux drew the settings' shape whatever a
  program asked, and no cursor at all in a pane without the
  focus. That a program's shape wins over the settings', and
  that a cursor not typed at is a border and not nothing, are
  both Claude's, not yet read by Matt. How thick each line is,
  is said there too, in points, from three constants of the
  views: an underline is 0.12 of the cell's height, the old
  Flux's, and 2 points at least, which were its two pixels at a
  scale of 1. In points the line is as thick on every screen; the
  old Flux's two pixels at least were half as thick where a point
  is two pixels, which shows only under a font of 16 points or
  so. A bar, which the old Flux had none of, is as thick as an
  underline, and a border's side is one point. (Points for the
  least, the bar's thickness and the border's are Claude's, not
  yet read by Matt.) The character under a block is drawn in the theme's
  `cursor_text`, the old Flux's rule, which is the theme's
  background unless a theme says otherwise: that is a `Look`
  changed after it is worked out (`Looks::under_a_block`), and
  `Looks::of` takes nothing more. What is behind that cell is left
  as it is, and the block is drawn over it. An underline, a bar and
  a border are drawn over the character (`DrawnCursor::fill` asks
  for it), which keeps its own color: under a full block, which
  leaves none of its cell clear, they would not be seen (Claude's,
  not yet read by Matt). The view is
  handed who has the keyboard and works nothing out: `Context`
  says which pane has it (`has_keyboard`: the pane a key typed
  now would go to, while the window has the keyboard, and none
  while the sidebar's search has the keys or the window has not
  the keyboard), one fact, as no view needs the two apart, and
  `MainArea` hands each `PaneView` whether it is that pane
  (`typed_at`: the sidebar's `has_keys` is another thing, and
  does not count the window). No cursor blinks: a
  shape that was asked for as blinking is drawn steady. Not drawn
  yet, its own step's: text an input method is putting
  together, at the cursor. In a view
  scrolled the cursor is the frame's to say: it is drawn where
  the frame has one, on the row the frame says, and a frame of
  rows above the cursor's has none. `Root::caret_area` says
  nothing for a pane. A pane
  has no inset of its own: its place is already
  inside the padding, so its clip is its whole place, and its last
  column and row are whole, but for a view scrolled to between
  two rows. The views are
  handed frames as values and know no shell. They ask for one
  through a trait, `Frames` (`frames.rs`): `frame` gives a pane's
  `PaneFrame` by its id, or none, as `Measure` is all they ask of
  the renderer. Whoever keeps the shells implements it, and so does
  a plain `HashMap` of frames, which is what a test hands. A pane
  there is no frame for is drawn empty, and the view says nothing:
  whether that should ever be is its keeper's to know and to say,
  as a view built for one draw could only say it at every draw.
  `MainArea::grid_sizes` says how many whole cells each pane of a
  tab holds in a room, `CellSize::fit` of the pane's whole place
  and never less than one column and one row (`LEAST_GRID_COLUMNS`,
  `LEAST_GRID_ROWS`), in a place smaller than a cell too: a PTY of
  no rows or no columns is one no program can draw on. It is
  the one rule for a pane's size, which the engine sizes the shells
  by.
  A point in a gap hits the gap (`Hit::Gap`, with the mux's
  `Divider` for it), one inside a pane hits that pane, and one in
  the padding hits nothing, as in the old Flux.
  `Root::panes_room` says where the panes lie, inside the padding,
  for whoever moves the focus by an arrow or sizes a shell. `Root`
  draws the title bar, the main area, the sidebar over it, as a rail
  that is open lies over the panes, and over both the
  `NoticePill` (`notice_pill.rs`) while the `Context` has a notice:
  the old Flux's pill, one line in the middle near the main area's
  top, in the theme's `notice_bg` for a warning, its words cut with
  a mark where the main area is too narrow for them. A press on it
  goes to what is under it. It has no shadow yet: the renderer
  draws none. Whatever cuts a line of text to the room it has
  (the pill, the text field) asks `fit.rs`: the longest start or
  end that fits, or the start with a mark after it. No view
  searches for the cut itself. The `Sidebar` (`sidebar.rs`, and
  `sidebar/draw.rs` for its drawing) holds which form it is in, how
  wide it is in full and its search `TextField`, with private fields,
  and says what a press on one of its places does (`press`), what a
  key does (`key`) and whether typing is its own (`has_keys`,
  which whoever sends keys their way asks, and no field of the
  sidebar's). The tabs are the mux's: it reads them from the
  `Context` at each draw and keeps none, and a press on a row is
  handed the `Mux` to change. It is made in a `SidebarForm`: `Full`,
  `Rail`, or `Hidden`, which knows whether it comes back as a rail.
  Inside, a private `Form` is the same three, and its rail carries how
  far it is open (`Reveal`, `sidebar/reveal.rs`), so a hidden sidebar
  can never be said to be open (the shape is Claude's, not yet read by
  Matt). Its widths and what the clock does to it are the form's to
  say (`sidebar/form.rs`), and the `Sidebar` hands them on. `toggle` hides it and shows it as it was;
  `toggle_rail` makes it a rail or full, and from hidden shows a rail,
  as the old Flux did; a rail always comes back closed.
  A rail is the old Flux's: 48 points (`RAIL_WIDTH`), an icon with a
  row's inset and padding on each side, which opens to the full width
  over the panes while it is pointed at. It takes 170 ms
  (`RAIL_TRAVEL`), eased (`1 - (1 - t)^3`), and turned round it sets
  off from where it is. A `Reveal` at rest holds no moment, and one
  that moves is asked how far it is at a moment it is handed: a view
  reads no clock, and a test that reads the source keeps it so.
  Three widths, each said once. `room` is what the sidebar takes from
  the panes, the rail's own however far it is open, and `Root`'s main
  area goes by it alone, so no pane moves and no shell is told a size
  as a rail opens. `drawn_width` is how wide it is drawn at a moment.
  `reach` is how far across the pointer is its own, for what opens it
  (`Root::sidebar_reaches`), a press, the wheel and the pointer's
  shape, as in the old Flux: on its way open a rail has its full width
  at once, as its edge goes far between two frames, and on its way
  closed what is drawn. `aim` opens a rail that is pointed at, or
  whose search field has the keys, and closes any other. A rail that
  moves keeps its own pace: `next_frame` is when its next frame is due,
  16 ms after the last (`RAIL_FRAME`) or when it arrives, and `tick` is
  true once that has come, once for each however often it is asked; at
  rest there is none. `width` is its width in
  full, which is the one saved: a rail's never is. Hiding it or making
  it a rail takes the keys from the field and lets go of the edge.
  In full its right edge can be dragged, as in the old Flux: a press
  within 3 points of it takes hold (`SidebarHit::Edge`), and until it
  is let go (`let_go`) the sidebar is as wide as where the pointer is
  (`drag`), in whole points, between the old Flux's narrowest and
  widest for a drag (120 and 480; the settings file may say from 60 to
  2000). While it `holds_pointer`, no move is anything else's. A rail
  has no edge to drag, open or not.
  All of it is laid out in the width drawn at that moment and clipped
  to it; a title is clipped to its row's room, short of the edge. It
  draws a head, then a row for each tab. The head is a band of the
  theme's `background` (the rows lie on `tab_bg`) with a line under it:
  the plus that opens a tab at its left, over the rows' icons, and after
  it the search field. The plus is there in a rail too, closed or open,
  so it never moves (Matt, 2026-12-23: "I want it on the left all the
  time"; it takes the place of his picture of 2026-12-20, which had it
  at the right). The field is laid out as the open sidebar has it, and
  a rail uncovers it as it opens. The old Flux's plus was over the
  icons in both forms too, and its head had no band (the band in a rail
  is Claude's, not yet read by Matt). The rows are in the mux's order,
  each the old Flux's icon for a shell (`SquareTerminal`) and its title
  10 points after it, which fades in as a rail opens, at one height in
  both forms, 32 points and not the old rail's 46, so each icon is at
  the same place in both (the 32 in a rail is Claude's, not yet read
  by Matt), with the one in front marked and the row under the pointer
  marked fainter, down to the last row that fits whole. Any other
  point on the panel is `SidebarHit::Ground`: it takes the keys from
  the field and does nothing else, and no press, wheel or pointer's
  shape there is the pane's beneath an open rail. The old Flux's shadow
  beside an open rail is not ported: the renderer draws none.
  A `TextField` is one
  line to type in (`text_field.rs`, and `text_field/draw.rs` for its
  drawing): it holds what was typed, where the caret is and whether
  the keys go to it (`focus`, `blur`), with the line editing of the
  old Flux's `flux-input` (less its history, undo and completion,
  which are the shell's box's) and the keys of its naming field.
  `key` takes a key and says what it did (`Answer`): `Edited`,
  `Nothing`, or `Enter` or `Escape`, which only its owner can act
  on; without the keys it takes none. It holds one line: control
  characters and line breaks are left out. `paste` puts pasted
  text in at the caret as text an input method made goes in: the
  lines of a paste are joined, what was being composed is ended,
  and a field without the keys takes none (`Sidebar::paste` hands
  it to the search field). What an input method is
  putting together (`compose`) is the field's to show and no part
  of its text: it is kept split where the method marks it
  (`text_field/composing.rs`, a `Composition`), and drawn at the
  caret with a thin line under it and a thicker one under the
  marked part, each a rect, as the draw list has no underline.
  `composed` puts what the method made in at the caret, as typed
  text goes in. Composing with no text ends it; `blur` drops it;
  Escape drops it and the field keeps the keys, so a second Escape
  is the owner's. While text is composed no other key is the
  field's: one that comes all the same is a key the method left
  alone (a modifier's own press on a Mac, a chord's key), and none
  of those edits a line with unfinished text at its caret. The
  caret is drawn where the method's own is, and not at all while
  the method marks a part or says it shows none. A marked part
  that is no run of whole characters is an error in the log, and
  none is marked. `caret_area` says what the system is to keep its
  list of candidates clear of: the text being composed, else the
  caret, and nothing without the keys; `Sidebar::caret_area` and
  `Root::caret_area` hand it up, each in its own bounds. It draws an icon, then
  the words, or its placeholder while there are none, and a caret
  only while it has the keys. While typing, the words before the
  caret keep their end in view and those after it are cut where the
  field ends, as in the old Flux. It has no box: what it is drawn on
  is its background. Whoever owns one gives it its keys and its
  place.
  Every button that is
  an icon is an `IconButton`: an icon, the `Action` a click runs, and
  whether it is `on`. It draws the old Flux's wash behind the icon
  while the pointer is on it or it is on, as the sidebar's button is
  while the sidebar shows; a new icon button is one more of these,
  never a view of its own. Under the pointer it also has a `Tooltip`,
  made from its action alone: the action's label and the keys the
  keymap gives it, so a rebound key is the one shown. `Root` draws the
  tooltip last, over whatever is under the button. A `Context`
  carries what all of them read: the moment of the draw or the hit
  (`now`), as whoever reads the clock hands it; the `flux-theme`
  `Theme`, its colors
  read under the theme file's names; where the pointer is; the
  `Keymap`; `text`, which measures a line of text (`flux-font`'s
  `Measure`; the renderer implements it, and tests use a made-up one);
  and what Flux is about, for whatever shows it: the `flux-mux` `Mux`
  (`tabs`), the home folder that cuts its titles short, each
  pane's `flux-paneframe` `PaneFrame` by its `PaneId` (`frames`, a
  `&dyn Frames`),
  how the settings say the terminal's text is drawn (`terminal`,
  a `TerminalStyle`), which pane has the keyboard
  (`has_keyboard`, for a pane's cursor), and the
  `flux-notices` `Notice` showing at the moment of the draw, if
  any. A `TerminalStyle` (`terminal_style.rs`) is one value, with
  private fields: the `Font` of the terminal's text (`font`),
  whether bold text takes the bright one of its color
  (`bold_is_bright`), and the cursor's shape where a program asks
  for none (`cursor`, a `flux-cells` `CursorShape`). It is made
  by `TerminalStyle::new`, which takes the font and has the rest
  as the settings have it where their file says nothing (bold as
  bright, a block), and changed by a method for each thing set
  (`with_bold_is_bright`, `with_cursor`), as a `Cell` is. So one
  thing more the settings come to say of
  that text (a cursor's blink) is a field and a method there, and
  touches only who sets it. A test of the engine holds `new` to
  the default settings. It is the views' own type, as `Context`
  is: the views read it, the engine makes it, and nobody else
  names it. `flux-font` has the `Font` it holds, but the renderer
  names that crate too and is told nothing of how a program's
  colors are answered; `flux-theme` is colors and nothing else.
  So `flux-testscene`, which cannot name the views, has no style
  of its own: a test makes one of `TERMINAL_FONT`.
  Everything is in points, so no view knows the scale. The views name
  neither winit nor wgpu. They do not depend on the renderer; a pixel
  test may, to read a frame back. They know nothing of the window.
  Its public tests are `tests/flux_views_tests/`, a file for each
  subject; one reads the source (`seam.rs`): no view names a pixel
  type (`PixelSize`, `PixelRect`, `TerminalSize`) or `CellPixels`,
  so the one pixel value that leaves the renderer goes round the
  views. The pixel tests are `tests/capture.rs` (among them that a
  cell's background is its color across the whole cell and no
  pixel past it, that a red letter is red, that a pane's
  block cursor is every pixel of its cell and no pixel more, at
  scales 1 and 2, and that a frame half a row scrolled draws its
  first row's lower half at the pane's top, each row after a
  whole cell on, and no pixel above the pane, at scales 1 and
  2).
  The tests left at
  the foot of a file are of what is not public: the views built for
  one draw (`IconButton`, `Tooltip`, `NoticePill`, `TitleBar`,
  `PaneView`, the floor beside it and a row's fills from its
  looks),
  how a cell is drawn (`look.rs`, a table for each rule),
  `fit.rs`, the layout functions of `root.rs` and `sidebar/draw.rs`,
  where a text field's caret is, and how text being composed is
  split (`text_field/composing.rs`). Both kinds build their scene
  from `flux-testscene`, and each makes its own `Context` from a
  `Given` (`AsContext`, a trait of a dozen lines): at the foot of
  `view.rs` for the private tests and in `helpers.rs` for the public
  ones. That much is kept twice, as `flux-testscene` cannot name
  `Context`.
- `flux-engine`: the app: a library, and the `flux` binary, whose
  `main` only calls the library's `run` (`run.rs`): what this file
  says `main` does, `run` does. It asks
  `flux-paths` for the state and settings folders, starts the log,
  and reads the
  settings (`settings.rs`) before the window opens, as its title and
  size are settings (at the first start there is no file, and the
  default one is made there). It says once which shell every pane
  starts (`shell_choice.rs`): `SHELL` and the search path are read
  there and nowhere else, `flux-shell`'s `choose` picks, and a
  shell that stands in for the one named is a warning. Whether it
  is a login shell is the old Flux's rule where its settings say
  nothing: one on a Mac, as a Mac's terminals start one, and not
  on Linux (`LOGIN_SHELL` in `constants.rs`; the settings'
  `[shell] login` is not read yet). The home folder and the
  person's `ZDOTDIR` are read
  there too: `run` and what it calls are all that read the
  environment. It writes the shells' script files, before the
  window opens (`MarkedShells`, below). `[terminal] option_as_alt`
  goes two ways at start
  (`keyboard.rs`, as `terminal_font.rs` is for `[font]`): the
  window's config is told which Option keys are Alt
  (`window_config` in `run.rs`), and the keyboard a key typed to a
  shell is read by is made once, a `flux-keys` `Keyboard`, from
  the platform (`ON_A_MAC` in `constants.rs`, the one place the
  engine names the platform for it) and the setting; the log names
  it. Then it gives
  `flux_window::run` a window config
  and `Engine::start`, which is handed the window, its `Waker` and
  what `run` read (`Settled`: the settings, the keymap, the
  keyboard, the settings folder, the home folder, the shell to
  start and what its marks need); the
  engine
  owns the window and the renderer from then on, implements `App`, and
  asks for its own redraws. It meets both through traits
  (`parts.rs`: `EngineWindow`, `EngineRenderer`, what it asks of
  each and no more), which `Window` and `Renderer` implement, and
  is built on the three of `Parts` (a window, a renderer, a
  clock), so its
  own rules are tested with stand-ins
  (`tests/flux_engine_tests/fakes.rs`)
  that note what they were asked: a frame is asked for only when
  an input changed what is drawn, a resize draws at once, every
  input ends a resize first, the window is told the pointer's shape
  only on a change and the caret's area only on a change, and
  `Saved` is handed the width at rest. A new
  thing the engine asks of the window or the renderer is a new
  method on the trait, and the stand-in notes it. Of the renderer
  it asks `flux-font`'s two traits besides: `Measure`, and
  `CellPixels`, the terminal's cell in pixels. A third trait
  there is the `Clock`: the engine is the one thing in Flux that
  reads the time, and it hands the router (below) the moment
  with each input, each draw and each `before_sleep`, so no model
  or view asks the time and each is tested with made-up moments
  (the engine's own rules with a clock the test sets). At
  `before_sleep` it asks the router what the clock alone
  changed (`Router::tick`: a notice whose time is up, a rail that has
  moved on), asks for a frame if anything did, tells the window where
  the caret is, as a rail may have slid to it,
  and tells the window the next moment
  something will (`Router::next_wake`). A thread other than the
  one that
  draws never touches the state. It tells the engine: it puts a
  `News` (`news.rs`, an enum of what can be told) in the engine's
  `Inbox` through a `Messenger` (`inbox.rs`), which puts it in and
  then calls a `Wake` (`wake.rs`): the engine's own wake, a plain
  function that can be cloned, made at start from the window's
  `Waker` and in a test from a counter, so the thread names no
  window. The engine keeps none: whatever starts a thread later is
  handed a clone where `Engine::start` makes it. A `News` is never
  printed whole, as news will come to hold what the person typed:
  the log gets its kind (`News::kind`).
  The engine owns the inbox. At `App::woken`, and before every
  sleep, so that it never sleeps on news it has not looked at, it
  takes all that was told, hands each to `Router::hear` with the
  clock's moment, and asks for one frame if what is drawn changed.
  A wake does not end a resize, as an input does: it is not the
  person's doing. Two things are told today: a write to the
  settings file that was not made (`NotSaved`: the changes, and
  the `WriteError` as its cause), and a pane's shell with
  something new (`News::Shell`: the pane's id, and nothing of what
  is new, which is taken from the shell on the thread that draws).
  It decides nothing. What does is split in two, the app's data and
  what routes each input to it, so that the compiler and not a test
  keeps what fills the panes in step (Matt, 2026-12-23). How that is
  done, a door between the two, and the name `Door`, a stand-in
  until Matt chooses, are a Claude's, not yet read by Matt. The
  name `Router` is Matt's choice (2026-12-23).
  `State` (`router/state.rs`) holds all of the app's state
  with no window or GPU, the `flux-mux` `Mux` and the `Theme` among
  it and what the views need of the window (`WindowShape`: its size
  and its buttons' width). It is its fields and how it is made, and
  no more: it takes no input, routes nothing, and is not public.
  `Router` (`router.rs`) is what the engine and the tests
  drive, with no window or GPU either: it takes the `Input`s,
  builds the views, and gives back the `DrawList`. It routes and
  holds no rules, and no state: the door is its one field, and
  stays so, as a field with state of its own beside the door would
  change with no keep after it, and the compiler would say nothing
  (a test holds it, below). An area with state of its own is a type
  of its own, with private fields, that `State` owns, as a field,
  and the router hands its hits and keys to (the `flux-views`
  `Sidebar`).
  The old Flux's app was one type across a hundred files,
  each free to reach every field; here the compiler keeps the parts
  apart. A rule lives in the part or the model crate, never in an
  arm of the router.
  The door (`router/door.rs`, `Door`) holds the `State` in a
  field private to its file, and gives four things and no more. Its
  making, from a `StateStart` and a `Handed`: the panes are kept
  once before anyone sees the state. A read: `state`, a `&State`. A
  change: `change` is handed the `Handed` and a closure, hands the
  closure the `&mut State`, and when the closure is done makes what
  must hold after any change hold (`make_it_hold`), both always: the
  rail is aimed (`rail::aim`), then the panes are kept (`panes::keep`).
  The rail is aimed there as any of many changes may open or close it,
  and none has to say so (Claude's, not yet read by Matt). The closure
  says whether what is drawn changed, and `change` gives back one
  `bool`: that, or that the rail set off, or that the keep changed
  what a pane shows. And the clock's way in, `tick`: it is handed a
  moment and no `Handed`, so it could keep no panes, and it hands the
  state to `router/clock.rs` alone. That file is what the clock
  changes and when to wake for it, a line a thing in each of two
  functions side by side (`tick`, `next_wake`): a notice whose time is
  up, and a rail that moves on. Neither changes a tab or the panes'
  room.
  Nothing else gives a `&mut State`, and the closure
  cannot keep the one it is handed, nor give it back. So outside
  `door.rs` a new public `&mut` method of `Router` that
  changes the tabs or the layout and does not end with the panes
  kept does not build: there is no way to write it. Two things the
  door does not hold. Inside `door.rs` a new `&mut self` method of
  `Door` beside `tick` would build and skip the keep: a
  thing for the clock to do that can change a tab or the
  panes' room does not go there, but is handed a `Handed` and goes
  through `change`. And the cell is not behind the door: it changes
  in the engine, which tells the renderer a new scale
  (`set_scale`, in `engine.rs`) and then hands the router the
  same input, so the keep that follows reads the new cell. The
  engine's order holds that, and the walk (below).
  `router.rs` routes and no more: the `Router`, its public
  methods, each one call through the door, and the
  first switch (`switch`, which `Router::input` hands on to:
  what kind of input this is). Each kind of input is then
  handed to a file under `router/`, which says where it goes
  next:
  `keys.rs` (a key is what the keymap says it is, a match with no
  catch-all: an action, the rest of a chord, which goes nowhere,
  as typed it would reach a shell, or typing; `typing` first works
  out who has the keys, `typist`: the sidebar while it says it has
  them, else the pane in focus of the tab in front, and
  nobody once the last tab has closed. It is worked out each time
  and never kept. What is typed is handed to that one alone, never
  tried at each in turn: what a place gives back is whether what is
  shown changed, not whether it took the key. What an input method
  sends, `composing` and `composed`, is typing, goes where
  a key that types does and never to the keymap), `actions.rs` (the switch on
  `Action`), `paste.rs` (what the clipboard holds, read and sent
  where typing goes; below), `pointer.rs` (a move, a press by what is under the
  pointer, what holds it and what it is drawn as), `wheel.rs` (a
  turn of the wheel, by what is under the pointer; below), `news.rs` (the
  switch on `News`, what another thread told), `panes.rs` (what
  fills the panes kept in step with the mux, and what becomes of a
  pane whose shell could not be started, or has ended) and
  `scene.rs`
  (the views built for one draw or one hit, and the room the panes
  lie in), `rail.rs` (whether a rail is pointed at; below),
  `clock.rs` (what the clock alone changes; above) and
  `window.rs` (the window gaining the keyboard, or
  losing it). Two more are no kind of input, and are what the others
  end in: `way_out.rs`, the way out (`quit`), and `refusal.rs`, a
  thing refused (`refuse`, and its half that only shows, `show`).
  They are functions there and no methods of `State`, as they are
  the event side's and not data: a refusal is a line in the log,
  and the way out is where Flux will ask first. `panes.rs` is no
  switch either: it holds a rule, the one rule kept under
  `router/`. The rule is the state's and no part's: it
  joins the mux, what fills the panes, the notices and the way
  out, and no one of them knows the others. Those files hold plain
  functions
  that are handed the state (`pointer::moved(state, ..)`), not
  `impl` blocks of either type, so clippy's
  `multiple_inherent_impl` has no exception. `State`'s fields are
  `pub(super)`: `router.rs` and the files under `router/`
  can read them, to change them a file must have been handed the
  `&mut State` that only the door gives, and nothing outside the
  router can so much as name `State`. What another
  file calls is `pub(super)`, the rest private, and the public
  methods that belong to one of them (`run`, `pick`, `hear`,
  `draw_list`, `pointer_shape`, `caret_area`) are one call in
  `router.rs` that hands on.
  Errors are handled at the highest level that can; then comes a
  switch, and each branch hands on to a function or a type in a
  file of its own, and the same again at each further switch, so
  no file grows monstrous (Matt, 2026-12-22). A new area adds one
  field to `State`, a type of its own with private fields, and an
  arm of a switch is one call (Claude's, not yet read by Matt).
  The engine loads the theme at start: the one
  `[theme] name` names, else the default; one that cannot be loaded
  is said in the log, and the default stands in. `[font]` goes two
  ways at start (`terminal_font.rs`): the renderer is told the
  family and the line height when it is made, and the rest is one
  `Font` (the size, `Weight::Bold` for bold, `Slant::Italic` for
  italic). That font, `[theme] bold_is_bright` and `[cursor]
  style` are made into
  one value there, once (`terminal_font::style`, a `flux-views`
  `TerminalStyle`): all the settings say of how the terminal's
  text is drawn. The state is handed it when it is made
  (`StateStart.terminal`) and it has one home, `Contents`, which
  reads the font's size from it for a shell's cells and hands it
  whole to the views with each draw (`Context.terminal`). `State`
  has no field for any part of it, so the next setting of the
  kind is a field of the one value and goes the same road with no
  line changed on it. `[scrollback] lines` reaches a terminal in
  two stretches. The state is handed the count when it is made
  (`StateStart.scrollback_lines`, a `usize`;
  `terminal_font::scrollback_lines` is the one place the engine
  turns the settings' number into it), and `Contents` keeps it
  beside the style. Where a shell is started, `Contents` makes
  what its terminal is made with, one value, a `flux-terminal`
  `TerminalSetup`: the palette of the theme the keep was lent
  (`Theme::palette`) and that count. From there `ShellStart`, the
  maker, the session and `Terminal::new` carry the one thing, so
  what a terminal comes to be made with later is a field of the
  value and changes no line on that stretch. The colors are not
  on the first stretch at all: the theme has one home, the
  state's. (The two stretches, and the one value on the second,
  are Claude's, not yet read by Matt.) A test at the foot of
  `terminal_font.rs` holds
  the default settings' count to the one `TerminalSetup::new`
  has, so a test that makes a terminal of a palette alone has
  the default settings'. Nothing changes the count while Flux
  runs. The engine asks
  the renderer for its cell once at start, so that the log names
  the font and its cell (the renderer's own line has the pixels and
  the family really used). `[window]`'s
  padding goes one way: the
  state is handed it when it is made (`StateStart.padding`) and
  makes its `MainArea` with it, which keeps it; `State` has no
  field for it. Every room the engine asks the views for
  (`scene::panes_room`: for a split, a dragged gap, the focus's
  arrows and the shells' sizes) is already inside it, so no file
  of the engine works the padding in. The stand-in state of the
  engine's tests has none, so their rooms are the main area's; the
  tests of the padding (`padding.rs`) set their own.
  What fills a pane is kept by the pane's id in `Contents`
  (`contents.rs`), one field of `State`, with private fields: one
  map from a `PaneId` to a `PaneContent`, the terminal's style
  (a `TerminalStyle`, for its font's cell), how many lines of
  scrollback each shell keeps,
  and who makes a shell. It keeps no color: the theme has one
  home, `State`'s `theme`, and a keep is lent it each time. What a
  keep is handed with the tabs and their room is one value with a
  name for each thing (`KeepWith` in `contents.rs`: `text`, who
  measures; `pixels`, who says the cell in pixels; `theme`; and
  `has_keyboard`, the pane that has the keyboard, if one has), made
  in `router/panes.rs` at each keep, so one thing more for a keep
  is a field there. A shell is started with a `TerminalSetup` of
  the theme's palette (`Theme::palette`) and the count of lines,
  which is made of the theme lent where a
  tab has a pane to fill, and not at each keep. So a theme
  changed later is one assignment behind the door, and the next
  shell has it. Nothing changes a theme while Flux runs: the step
  that does adds only the telling of each shell that runs,
  through a new method of `EngineShell`, as a size is told.
  A `PaneContent` (`pane_content.rs`) is
  what fills one pane, with private fields: what it holds
  (`Fills`), the size that was last told (a `flux-math`
  `TerminalSize`, so the same cells with other pixels is another
  size), whether it was last
  told its pane is on screen, and the last frame it gave: what
  every pane has. `Fills` (`fills.rs`) is a shell or the reason
  there is none, and has a method for each thing that turns on
  which (`tell`, `show`, `take`, `type_in`, `scroll`, `ended`), so
  `PaneContent` matches on neither and a new thing to ask is one
  method there. What only a pane with a shell has is one value,
  a `PaneShell` (`pane_shell.rs`): the shell, whether it has
  ended, what its program last asked for (`Latest`'s `modes`,
  kept at each take), and two things of the wheel (below): the
  part of a row carried toward an arrow, and whether the wheel
  has turned its view. A `PaneContent`
  is made from a `ShellStart` with its first frame (`start`),
  tells its shell a size only when that is not the size it has and
  then takes the frame again (`tell`), tells it whether its pane
  is on screen only when that has changed, taking what it has at
  once when the pane is shown again (`show`), takes what is new
  when asked (`take`) and gives its frame (`frame`).
  A shell owes a frame at the first take and at the take after a
  new size in cells. One that gives
  none is an error in the log, said by `PaneShell` (`start`,
  `resize`), which knows it is a shell and which pane's:
  `PaneContent` says nothing. A size that differs from the last
  in a cell's pixels alone changes no row, so no frame is owed
  for it: `PaneContent::tell` hands down the size the shell had
  with the new one (`Fills::tell`, `PaneShell::resize`), and the
  error is said only where the cells differ. A real shell gives
  none then (`flux-terminal`), and a frame given all the same is
  kept. What `tell` gives back says two things apart
  (`Telling`): whether the content was told, and whether a frame
  came of it. A reason too is as it was with the cells it had.
  At the start the pane is drawn
  empty, and after a new size it keeps the frame it had.
  So a pane that has content has a frame, there is no second map
  to keep in step with the first, and what a pane comes to have
  besides (a title) is a field
  of `PaneShell`; where its view is scrolled to is its shell's
  own, in its terminal, and no field here; its input box will be a type of its own that
  `PaneShell` owns. A `Latest` is taken apart in one function,
  `PaneShell::take`, which names every field: one it gains stops
  the build there, so nothing a shell gives once is dropped
  unseen. A shell
  that says it has ended is noted there, and the end is said once,
  at info, by the pane's id (`shell_ended`). Nothing is closed
  there, as a take may come at any moment: `PaneShell` says
  `ended` to whoever asks, and the pane is closed where the panes
  are kept (below).
  What is typed to a pane is one message, `Typing` (`typing.rs`):
  a key with the modifiers held and the keyboard it was typed on,
  text an input method made,
  text it is still putting together, or a paste (`Pasted`, text
  or files as they were copied, whose `Debug` prints none of it,
  not its length).
  The router (`keys.rs`) hands it to `Contents::type_in` for
  the pane, and one
  method a layer (`type_in`) carries it down to what fills the
  pane. The answer comes back up from there, a `Typed`: whether
  what is drawn changed, and what became of what was typed
  (`Outcome`, below, "Paste"), which only a paste's
  sender reads. `Contents` says no itself only for a pane nothing
  fills. The router knows no key's bytes, not Enter's.
  `PaneShell::type_in` matches on the message with every kind
  named. A key asks `flux-keys`' `key_bytes` with the keyboard
  that came with it and what the program asked
  (`read`, which names every field of `Modes`, makes of them
  what a key is turned into bytes by, where the wheel goes,
  whether a paste goes in its marks and whether the program is
  told of the keyboard, and holds the
  Kitty protocol's three off until T6c), and sends what it gives;
  a key that gives none sends nothing. The keyboard is a value
  handed in where the state is made (`StateStart.keyboard`), kept
  by the state beside the keymap, and put in each key's message
  by the router (`keys.rs`): no pane keeps a copy, and nothing
  under the router names the platform, so a test hands a router
  either platform's (`tests/flux_engine_tests/keyboard.rs`). Text
  an input method made
  goes as its UTF-8, and is never Alt, whatever is held. A paste
  first asks the shell what it has, then asks `flux-keys`'
  `paste_bytes` with whether the program asks for marks, and is
  one send (below, "Paste"). Text still being composed is not a
  pane's to show yet and sends nothing: its arm there
  is where the step that draws it at a pane's cursor will. No
  state is kept of it, so a method that never says it has ended
  cannot leave a pane deaf; that a key the method took is not
  also a key input is the window's contract (`flux-window`). A
  reason takes no key, and says nothing. A shell that has ended is
  not held back from: its pane is closed in the change that
  learns of the end, so nothing is typed to it after, and what a
  session is sent once its writing has ended it drops by itself.
  Nothing on this path is in the log,
  at any level, not a count. A key sent changes nothing drawn by
  itself: the shell's echo comes back as news. One thing typed
  does: whatever is sent a program as typed finds its pane's
  view at rest, as in the old Flux, where typing went back to
  the newest line (`PaneShell::typed`: a key that sends bytes,
  text an input method made, and a paste; what sends nothing
  leaves the view where it is). So where the wheel has turned the view
  since it was last put at rest, the shell is told to rest
  before the bytes are sent, and then asked what it has, and
  `type_in` gives back the frame, one method a layer as the
  answer always went: the pane is drawn at rest in the frame of
  the key that did it. Where no wheel has turned it, a key asks
  its shell nothing, as before: `PaneShell` keeps that one fact
  (`wheel_turned`), which is not whether the view is away from
  its rest, as only the shell knows that; a view the wheel
  brought back down is told to rest once more, which moves
  nothing. (That any typing rests the view is the old Flux's
  rule, ported; that it is kept as a flag and not asked of the
  shell at every key is Claude's, not yet read by Matt.) A pane
  typed to
  that nothing fills is an error in the log, once a pane, without
  what was typed.
  A turn of the wheel (`Input::Wheel`) goes to what is under the
  pointer, by what the views say is there (`router/wheel.rs`,
  `turned`, a match on the `Hit` with every kind named): a pane
  takes it, whichever pane has the focus, and the focus stays
  where it is, as the design says; a button, the sidebar, a gap
  and nothing at all ignore it, and while a part holds the
  pointer nothing is under it. The router only routes. What a
  turn comes to is one message, a `Scrolling` (`scrolling.rs`:
  how far in rows, a `flux-math` `RowsUp`, and the keyboard, as
  a key's message has it), and `Scrolling::of` is the one place
  that says how far: a wheel that
  says how far it moved, in points (`Wheel::Distance`, a
  trackpad), goes that far, its points over the cell's height,
  so a part of a row at a time, and nowhere over a cell of no
  height; one that counts notches
  (`Wheel::Lines`) goes `ROWS_A_NOTCH` rows a notch, which is 1,
  the old Flux's figure. The sign is the window's own, kept: more
  than none is what is on screen going down, the wheel turned
  up, which shows older lines. Only up and down scroll: a turn
  of none, a swipe sideways, is no `Scrolling` at all, so it is
  handed to nobody, no shell is asked anything for it, and no
  view is noted as turned. The message is handed to
  `Contents::scroll` for the pane and carried down by one method
  a layer (`scroll`), as what is typed is; the frame comes back
  up the same way, and what is drawn changed only where a frame
  came and the pane is on screen. A pane scrolled that nothing
  fills is an error in the log, once a pane.
  What becomes of it is `PaneShell`'s to say, by what the
  program asks at that moment (`read`, a match on the screen in
  front, the mouse reports and the alternate scroll, with a
  `WheelGoes` for each of the four). It first asks the shell
  what it has, a take, and goes by the modes that take gave and
  not by those of the last news: a wheel goes on turning a
  moment after the hand has left it, and a turn that lands once
  `less` has gone and before news of that is handled would else
  send arrows to the shell's prompt. What that take found
  written is drawn with the wheel's own frame, or in its place
  where the wheel moved nothing. With the main screen in front the shell
  is told to scroll (`EngineShell::scroll`) and asked what it
  has: the view goes through the lines kept, whatever the
  program asked of the mouse, and no byte is sent. With the
  alternate screen in front there is nothing to scroll through.
  A program that asked to be told of the mouse is sent nothing
  yet: the arm is empty, and the step that reports the mouse
  (T6b) sends a wheel report from it; the old Flux sent one.
  Else, where the alternate scroll is on, which it is until a
  program says otherwise, the wheel is the arrows that move such
  a program (`less`, `man`), the old Flux's rule: an arrow for
  each whole row, up for a wheel turned up, each made by
  `flux-keys`' `key_bytes` from an arrow key and what the
  program asked, so in the form it asked its cursor keys in
  (`ESC O A` or `ESC [ A`). `WheelArrows` (`wheel_arrows.rs`)
  holds the part of a row left over and adds it to the next
  turn, so a trackpad's slow turn still comes to an arrow; it is
  forgotten at a wheel that is not sent as arrows. One turn is
  sent as 1,000 arrows at most (`MOST_WHEEL_ARROWS`). Else the
  wheel is nothing. (A row a notch, that mouse reports change
  nothing on the main screen, the empty arm, and the most arrows
  a turn are Claude's, not yet read by Matt.)
  A shell is
  met at a trait (`shell.rs`), `EngineShell`: it is told its size
  (`resize`, a `TerminalSize`: its cells and one cell's pixels, in
  one telling), told whether its pane is on screen (`show`:
  shown from its making, and one not shown need not wake the
  engine for each change), asked what it has (`latest`, one
  call that gives one value, `flux-paneframe`'s `Latest`, whose
  frame is none where nothing is new), sent bytes for its
  program (`send`: queued, and it never waits; it says what
  became of them, the engine's own `Sent`, `Taken` or `Refused`,
  made of the session's in `shell_sessions.rs`), told to move its
  pane's view some rows through what its program wrote
  (`scroll`, a `RowsUp`) and told to put the view back at rest
  (`rest`): the take after either gives the frame, where the
  view moved. What is read of a
  shell is a field of `Latest`; only what is written to one is a
  method. Who
  makes one
  is a second trait, `MakeShell`, boxed and handed to the state
  when it is made (`StateStart`), and it is handed a `ShellStart`:
  the pane's id, its folder, its size, a `TerminalSize`, and what
  its terminal is made with (`setup`, the `TerminalSetup`, lent):
  the colors its program is answered with when it
  asks what a color is and how many lines of scrollback it
  keeps, which go from the keep to the maker, the
  session and its terminal, as its size does. An
  answer itself never passes through the engine: it goes from a
  shell's terminal to its own program. It
  gives the shell or a
  `NoShell`, the engine's own error, which says only that no shell
  could be started and keeps whatever failed as its cause: the
  engine says the causes on screen and knows none of the ways a
  start can fail. No place that opens or
  closes a pane (the start, a new tab, a split, a closed tab, a
  closed pane) makes or drops a shell. `Contents::keep` does both,
  from what the mux then holds, and sizes them. First it fills
  each pane that has nothing and drops what filled a pane that is
  gone. Then, if every pane has something, it tells each pane
  whether it is on screen, which is whether its tab is in front,
  and each pane of the tab in front what its place now holds
  (`MainArea::grid_sizes`), with the cell's pixels. The views'
  rule gives cells, as before, and `keep` joins the pixels on
  (`ScreenCell` in `contents.rs`, its fields named for their
  units: `points`, asked of the `Measure`, and `pixels`, asked of
  the `CellPixels`, each once a keep at the size of the
  terminal's font). The pixels go on as
  they came: the engine works nothing out from them and never
  makes them from points. A shell is told only on a
  change, of its cells or of a cell's pixels, and both in one
  telling: a window moved to a screen of another scale tells each
  shell on screen once, though its cells be the same. What `keep`
  says changed is what a pane shows, a frame that came: a telling
  of other pixels alone is none, and asks for no frame to be
  drawn (the new scale's own input does that). A tab
  behind is told its size when it next comes in
  front. Where a pane could not be filled, or a pane's shell is
  known by then to have ended, no shell is told
  anything in that `keep`: the pane is about to be closed, and a
  program beside it would be told half its room and then the whole
  again, by a signal each, for a split that never came to be. The
  `keep` after tells them. Last, `keep` hands back each pane
  whose shell has ended (`Kept`'s `ended`, in the mux's order). It
  asks that of what fills each pane, after the telling, and notes
  it nowhere else, so an end is handed back wherever it was
  found: at news of the shell before the `keep`, at the take a
  paste asks first, or in the `keep`, at a
  new shell's first take, at the take after a new size, at the
  take of a pane shown again, or at the take before a pane's
  program is told of the keyboard. Whoever is handed either list owes
  for each pane what takes it off the list, and then a keep
  again: a pane that could not be filled is closed, or has the
  reason said in it; a pane whose shell has ended is closed.
  Until then no shell is told anything.
  Only the tab in front is laid out to be sized: of a tab behind
  `keep` asks
  its panes' ids (`Tab::pane_ids`), and lays it out only if one of
  them has nothing yet, to start that pane's shell at the size it
  would have in front (no action opens a pane behind today; a
  saved layout will); such a shell is told at once that it is not
  shown.
  A pane's shell wakes the engine through a wake of its own, made
  where the maker is (`wake_of` in `engine.rs`, so the messenger
  knows no kind of news): it tells `News::Shell` with the
  pane's id, and so wakes the loop. `Router::hear` hands that
  to `router/news.rs`, and `Contents::take` takes what the
  pane's
  shell has, on screen or not, and keeps the frame: a wake is
  always answered by a take, as `flux-shellsession` asks. It says
  what is drawn changed only if there was a frame and the pane is
  on screen. News of a pane that is gone is nothing, said at
  debug: a closed pane's shell may wake once more as it ends.
  A shell that could not be started is not `keep`'s to act on, as
  the mux is not its to change: `keep` hands back each pane it
  could not fill, with why (`Kept`, `Unfilled`).
  `router/panes.rs`
  closes the pane by its id (`Mux::close_pane_by_id`), says why in
  a warning notice, the error's own words cause by cause, through
  `refusal::refuse`, so it is in the log once, and keeps the panes
  once more, as a closed pane changes the room of the rest. A
  pane that could not be filled is acted on after the first keep
  and at no other, as this is
  the thread that draws and each try starts a process.
  A start that failed leaves the person where they were, as a
  split or a tab refused does: the tab that was in front and the
  pane that had the focus are put back (`Mux::put_back`). Closed
  the mux's way alone, a split's pane would hand the focus to the
  pane after it, and a new tab's would leave the last tab in
  front. Where they were is kept by `Contents` (`was`): the tab in
  front and its pane in focus at the last `keep` that told the
  shells (every pane was filled then, and no shell was known to
  have ended, though one may have said so in that telling), which
  is before whatever opened the pane. It is
  there, and no field of `State`, as only `Contents` knows when
  that was. A tab or a pane gone meanwhile is not put
  back, and the mux's own rule stands.
  One pane is not closed: the only pane there is
  (`Mux::holds_one_pane`), which would take Flux with it, unsaid. It stays, and
  shows the reason where its shell would be (`reason.rs`, a
  `Reason`: the error and each cause a line, laid out again at
  each new size), which is a warning in the log, once. Such a pane
  has no shell: what fills a pane is a shell or a reason (`Fills`),
  and it is closed as any pane is. No shell is tried for it
  again, and it has none to end.
  A pane whose shell has ended is closed by the same rule in
  `router/panes.rs`, as the old Flux closed it: by its id, the
  mux's way alone (its room goes to the other side of its split,
  the focus moves only if it was that pane's, and a tab's only
  pane takes its tab with it, a tab behind as one in front), with
  nothing said on screen, as whoever typed `exit` needs no
  telling. The last pane of the last tab takes Flux with it,
  through `way_out::quit`: a first shell that ended before anyone
  looked quits from the start, as in the old Flux. A new pane
  whose shell had ended by its first take is closed the same way,
  and the person is not put back where they were, as they are for
  a pane with no shell: an end before the first take and one a
  moment after it are one race, and where the focus goes does not
  turn on who won it.
  The rule reads as rounds (`keep` in `router/panes.rs`). The
  panes are kept, and most often that is all. Where that keep
  hands panes back, the first round closes those whose shells
  ended, then acts on those with no shell, and keeps again. The
  ended go first, so that a pane with no shell is asked whether it
  is the only pane once the others are gone, and stays to say why
  if it is (no action opens two panes at once today; a saved
  layout will, and no test of `Router` can open two). The keep
  that ends a round may hand back another pane: one told its new
  size, or shown again as its tab comes in front, is asked what
  it has, and may say then that its shell has ended too, with the
  news of it still on its way. What a round came to is a `Round`,
  which `Kept::after_closing` says of the keep and the panes that
  were closed before it, a pure decision (`kept.rs`, which holds
  what a keep hands back, `Kept`, `Unfilled` and `Round`, and
  nothing else):
  `Settled`, nothing is handed back; `More`, with the panes to
  close in the next round, only where every pane that was closed
  is gone; or `Stuck`, and no round follows. It is stuck where a
  pane that was closed is handed back again, or a pane is handed
  back with nothing in it, which a later keep would start a
  process for once more. Each is an error in the log, and so are
  the panes whose shells ended that stay open with it, until the
  next change's first keep hands them back. Neither can come of
  the mux as it is, so both are tested with made-up values, at
  the foot of `kept.rs`. As `More` is given only where the
  closed are gone and no keep opens a pane, there are never more
  rounds than there were panes: a change is one keep, two where a
  shell ended or did not start, and one more for each time the
  keep after a closing found another end. Nothing learned
  outside a change closes a pane: the take at news of a shell
  only notes the end, inside the change, and the keep that ends
  every change acts on it.
  `Contents::keep` is called from one function, `keep_once` in
  `router/panes.rs`, which only that file's `keep` calls, and
  `keep` is called by the door alone: when the
  state is made, and at the end of every change. Every public
  method of `Router` that can change the tabs, the layout or
  the cell (`resize`, `input`, `pick`, `hear`, `run`) makes its
  change through the door, having no other way to the state, so
  each ends with the panes kept, as `new` does: all of them but
  `tick`, which only takes a notice down and moves a rail on, by the
  clock's way in.
  So a new way to open a pane or to move an edge needs no line for
  its shell, and the compiler holds a new public `&mut` method
  that changes the tabs or the layout to ending there. What it
  would not stop, three tests that read the source hold
  (`tests/flux_engine_tests/seam.rs`): that only the door's file
  makes a `State` (`State::new` is named nowhere else, and a
  `State` has no `Default` and no `Clone`), that the door's one
  field is private to its file, and that the router's one
  field is the door. Two more there hold where the cell's pixels
  go: `CellPixels` is named by `parts.rs`, `handed.rs` and
  `contents.rs` and no other file, and `cell_pixels` by
  `contents.rs` alone; and no file of the router names pixels at
  all but `router/panes.rs`, in the one line that hands
  `Handed`'s `pixels` to the keep, as a field of what it is
  handed. So a file that lays out, hits
  or draws does not come to read pixels unnoticed.
  That the keep then does its job after every kind of call, one
  handed a new cell among them, is held
  by the walk (`tests/flux_engine_tests/shells_walk.rs`), which
  calls every public
  `&mut` method of `Router`, with an input of every kind, in a
  random order, and checks after each call that every pane has its
  one shell, each pane on screen the size its place holds with
  the cell's pixels of the screen of the moment (its scale inputs
  move it among four made-up screens, two of them the same cell
  in points and other pixels, so some tellings are of new pixels
  alone, which it counts; and as the dice make that move from 4
  times to 19 in a walk, by the seed, it is also moved between
  those two every hundred steps, whatever the dice), and
  each shell the word of whether it is on screen; a
  new method, a new kind of `Input` and a new kind of `News` is
  added to it. It checks too that what an input types is sent to
  the pane that had the focus and to no other, that nothing but
  an input sends a shell anything, and that keys did reach
  shells, and text an input method made, each counted by the kind
  of input that sent it. It moves the pointer and turns the wheel
  too, and checks that a turn of the wheel sends no shell
  anything (every shell of a walk is on its main screen),
  scrolls the pane under the pointer and no other, whichever
  has the focus, and that nothing but a wheel scrolls a pane;
  that a view the wheel turned is put at rest by the first thing
  typed to its pane, and no view by anything else; and that
  nothing outside an input scrolls or rests one. It counts the
  turns that scrolled a pane and the views put at rest. It
  pastes, by each of the three ways an action is run, with a
  stand-in clipboard that holds a line: what is pasted is sent
  whole, in one send, its line end a return, to the pane that had
  the keys and to no other, or goes into the search field while that has them and
  to no shell; it counts both. Now and
  then in the walk no shell can be started,
  for a while, and a pane opened then must be closed again. And
  now and then a shell ends by itself, with news of it at once or
  with that news still on its way: after each call no pane is
  open whose shell has said it ended, and the walk counts the
  ends found each way, at news and by another take.
  `Contents` is the views' `Frames`. As `keep` fills every pane
  before anything is drawn, a pane asked for that nothing fills is
  a way of changing the tabs that did not end in `keep`: it is an
  error in the log, once a pane, and the pane is drawn empty.
  `Router::resize` is the window's new size, which the engine
  hands
  on before it draws inside a resize, so the frame that goes up
  with the new size shows each shell at its new size.
  The maker Flux runs with is `ShellSessions`
  (`shell_sessions.rs`): each pane's shell is a
  `flux-shellsession` `ShellSession`, which is the engine's
  `EngineShell` as it is (the `impl` is in that file; a new size
  the shell could not be told is an error in the log, whole, and
  the pane goes on drawing). It is made in `Engine::start`, where
  the `Messenger` is, and handed what it needs then: the shell to
  start (`ShellToStart`: the program and whether it is a login
  shell), the home folder, what the shells' marks need, and who
  makes a pane's wake. It reads no environment. `make` turns a
  `ShellStart` into a `flux-shell` `Launch` and starts a session,
  which it hands the start's size and a copy of its setup, with the
  shell's nonce in it where the shell signs marks.
  What a shell's marks need is `MarkedShells` (`marked_shells.rs`;
  all of it is Claude's, not yet read by Matt). There is one only
  where `flux-shell` has a script for the shell every pane starts:
  `run` makes it (`MarkedShells::of`), and hands it the `ZDOTDIR` it
  read. Making it writes the script files under `shell` in the state
  folder. If one cannot be written that is one warning with its
  cause, and each shell's start tries again. Folders of older
  scripts are left there, as an older Flux may still be running.
  For each shell (`for_one_shell`) the files are looked
  at again and put right if they are gone or changed, as a zsh whose
  files are gone reads none of the person's own. That is on the
  thread that draws, beside the fork: a tenth of a millisecond with
  the nonce where nothing is wrong, and some 16 where both files
  must be written (measured once, on a Mac). Files that go
  between that look and zsh's own reading are not guarded against.
  Then a new nonce is made, 16 bytes of `/dev/urandom`. Either
  failing is a warning, and that one shell is plain.
  The two ends cannot have two nonces: `SignedStart` holds the one,
  in a field private to its file, and it leaves by one function
  (`ready`), which gives the launch that hands it to the shell and
  the `TerminalSetup` that hands it to the terminal, together. A
  plain shell's terminal is made with none. The disk and the random
  source are met at a private trait, `Supplies`, for the tests.
  What the launch says the terminal is (`TERM`, `COLORTERM`) is no
  choice handed in: the maker names the session's two constants.
  A shell whose folder is gone (the session's `NoFolder`) starts
  in the home folder, the old Flux's rule, with a warning in the
  log; the old Flux also said so in a notice, which is not ported.
  The pane is still called by the folder that is gone. Any other
  failure, or the home folder gone too, is a `NoShell`. The fall
  back is tested with a function in the session's place that
  opens no PTY.
  `TestCards` (`test_card.rs`) is a maker Flux itself never uses:
  it is what the tests and the `picture` example fill a pane with,
  where no shell may be started, and it is public in the engine,
  and not in a crate for tests, as it is the engine's two traits
  it stands in for. Its shell shows a fixed screen, a ruler along the first
  row with a figure at every tenth column, the rows numbered down
  the left, and in the middle the screen's size (`80 x 24`) over
  the pane's folder. Its cursor is on the last figure of that
  size, so a block has a character under it, and a card too small
  for the line has none. Under those, where it has the rows: a figure
  for each of the sixteen colors, written in that color; sixteen
  blank cells, each on one of the sixteen; `bold`, `italic`,
  `dim` and `inverse`, each word written with its mark; and, of
  the 256 past the sixteen, blank cells on the cube's six levels
  of red, then of green, then of blue, each from black, a plain
  blank, and blank cells on the 24 grays. A line is
  written no further left than past its row's number, so every
  row of a narrow card still has something written on it. The
  tests wrap it in a maker that
  notes each shell made, told a size, shown or hidden, sent bytes,
  scrolled, put at rest
  and dropped, that can be told to start none, and whose shells a
  test ends, then or before their first take (`fakes.rs`). A
  shell with no thread and no lock is `flux-terminal`'s `Terminal`
  behind `EngineShell`, a dozen lines kept where they are used and
  not in the library: in the tests (`terminals.rs`, which feed one
  bytes and read the cells drawn, their colors and the fills
  behind them, and that a hundred lines in a pane of 35 rows are
  drawn ten lines further back once the window is ten rows
  taller, from the lines the terminal keeps; and `fakes.rs`' `Desk`, whose
  terminals a test goes on feeding once the state holds them, as
  a shell's thread would, which notes what each is sent and
  what each answered its program, and whose shells a test has
  refuse what they are sent:
  `shell_news.rs`, `shell_ends.rs`, `typing.rs`, `cursor.rs`,
  `colors.rs`, `wheel.rs`, `paste.rs` and `focus_reports.rs`
  use it)
  and in the `picture` example.
  The engine names `flux-terminal` for the one value, the
  `TerminalSetup`, and for nothing else outside its tests and
  the example.
  A pointer
  move redraws only when the hit under it that shows the pointer has
  changed, which is when a mark or a tooltip comes or goes. A drag
  is held by the part it began on: while the sidebar holds the
  pointer, the router hands it every move and asks nothing what is
  under the pointer, so no row is marked and no tooltip shown;
  the button's release, or the window losing the keyboard, lets go.
  A gap between panes is held the same way by the main area.
  Whether the window has the keyboard is a field of `State`
  (`window_has_keyboard`), the one thing the state keeps of the
  window besides its shape: `FocusGained` and `FocusLost` set it
  (`router/window.rs`, `gained_keyboard` and `lost_keyboard`),
  and either is a change to what is drawn only where it is news,
  so the engine asks for a frame when the window gains the
  keyboard or loses it and not when it is told the same twice. A
  window in front need not have the keyboard, so the fact is
  named for the keyboard. It starts as having it: a window opens
  with the keyboard, and one that opened without and was never
  told so draws a cursor as if typed at, which is less wrong
  than a window with the keyboard that draws none to type at
  (Claude's, not yet read by Matt). Which pane has the keyboard
  is said once, by one function beside `typist`
  (`keys::has_keyboard`): the pane a key typed now would go to,
  where that is a pane, while the window has the keyboard. With
  each draw and each hit the views are handed that one fact
  (`Context.has_keyboard`), so a pane's cursor is drawn solid only where typing
  goes: not in a pane without the focus, not while the sidebar's
  search has the keys, and nowhere while the window has not the
  keyboard. The old Flux drew a cursor only in the pane with the
  focus, and the same whether or not its window had the
  keyboard. The search field's own caret does not change when the
  window loses the keyboard: that is not built.
  That same fact is what a program is told of the keyboard, where
  it asked (mode 1004, `Modes`' `focus_reports`). The old Flux
  sent no such report: this is the design's rule
  (`shell-design-research/keys.md`: when "window focused and pane
  focused" changes). A pane has
  the keyboard as `keys::has_keyboard` says, which is when its
  cursor is drawn solid. `Contents` keeps which pane was last
  told it has the keyboard (`told_it_has_keyboard`), and each
  keep is handed who has it now (`KeepWith`'s `has_keyboard`):
  in a keep that tells the shells, where
  that is another pane than the last, the one that had it is told
  it lost it and the one that has it that it gained it, by a
  method of its own a layer (`report_keyboard`, a `flux-keys`
  `KeyboardReport`, down
  `PaneContent`, `Fills` and `PaneShell`). `PaneShell` first
  asks its shell what it has, a take, and sends
  `keyboard_report_bytes` only where the program asks at that
  moment: by the modes of the last take, a program that asked
  just before the window lost the keyboard, with news of that
  still on its way, would be told nothing. What that take found
  written is kept and drawn. It may also find the shell ended,
  which is why the telling is in the keep, before the keep asks
  which shells have ended: the pane is closed in that change, as
  at any take, and such a shell is told nothing.
  So the window losing the keyboard tells the one pane typed at
  and no pane beside it, which was told when the focus left it;
  the focus moving between panes or tabs, and the sidebar's
  search taking the keys and giving them back, tell as the
  window does; and no place that moves the focus says so. A pane
  that has closed is told nothing. A report is no typing: it
  goes by no `Typing`, rests no view, and one refused is the
  log's alone. A program is told nothing at the moment it asks.
  (That a pane's own focus tells its program, as the window's
  does, that it is told where the panes are kept, that its shell
  is asked first, and that asking is answered nothing are
  Claude's, not yet read by Matt.)
  Each part keeps its own hold, and `held` in `pointer.rs` is the
  one place that asks them all (`Held`: the sidebar's edge, or a
  gap), so a new thing to hold is a new arm the compiler asks for.
  A gap whose
  pane closed is let go by the next move, and that move redraws if
  the pointer came free onto something that shows it.
  `router/rail.rs` says when a rail is pointed at: while the pointer
  is on it and no part holds the pointer, as in the old Flux. So a gap
  dragged across a rail does not open it, and one let go there does; a
  pointer that leaves the window closes it; a press on a tab selects it
  and the rail stays until the pointer leaves; and the window losing
  the keyboard changes nothing (the last is Claude's, not yet read by
  Matt). Cmd+B hides an open rail at once, and Cmd+Shift+B makes it the
  full panel.
  `Router::pointer_shape` says what the pointer is drawn as,
  and the engine tells the window when that changes.
  `Router::caret_area`
  says where the caret of whatever has the keys is drawn, which is
  the views' to say, and the engine tells the window that too when
  it changes (`EngineWindow::set_caret_area`); with no caret the
  window keeps the last it was told, so one that comes back where
  it was is not told again. The text being composed is the text
  field's own state: `State` holds none of it. A chord goes to the
  keymap first whatever is being composed, and runs. `Saved` (`saved.rs`)
  knows what the settings file holds of the settings Flux itself
  changes: after each input the engine hands it the sidebar's width
  at rest (none while the edge is held), and it asks for the width
  to be saved when it differs from the file's, once. Whatever
  changes a setting need not say so. It reaches the file through a
  trait (`Settings`, which `flux-config`'s `SettingsFile`
  implements), so its rule is tested with a stand-in. What became
  of a write is said in the log from the writing thread
  (`settings.rs`), and one that was not made, a file that is not
  there among them, is also told to the engine, which says it on
  screen: a warning notice, `[sidebar] width = 300 is not saved`
  and each cause after it. It is in the log once, the writing
  thread's line at the level that thread judged. It is not tried
  again, and the
  change holds until Flux closes. No hover is kept: the mark is
  worked out from the pointer and the layout as they are, so it
  cannot point at a row that has gone. The router takes
  the `Measure` with each input and each draw, as the layout a click
  lands on is the one drawn; the engine hands it the renderer. What
  the engine hands with a call is one value, `Handed` (`handed.rs`):
  the measurer, who says the terminal's cell in pixels (`pixels`,
  a `&dyn CellPixels`, read only where the panes are kept) and the
  moment today, so one thing more to hand is a
  field there and no signature changes. The engine hands the
  renderer as both the first two, so the cell in points and the
  cell in pixels are of one scale: one function in `engine.rs`
  (`handed`) makes every `Handed` the engine hands, from the one
  renderer. `Router::new` and
  `resize`
  are handed one too: either may open a pane whose shell does not
  start, and the notice that says so needs the moment. So are
  `pointer_shape` and `caret_area`, as where a rail is turns on the
  moment. The clock's two take the moment alone. Every way
  to do something ends in `actions::run`, as
  `Router::run(Action)` does: a key (through the
  `flux-keys` `Keymap` the state owns, so remapping is handing it
  another), a button, a line of the menu bar
  (`Router::pick`), and
  later the command palette. The system may send one press of a
  chord that is also a menu line's key as the key, as the menu's
  pick, or as both: `MenuLink` (`menu_link.rs`, the old Flux's)
  keeps the last action each ran and when, and each asks it first,
  so the action runs once (two within 30 milliseconds are one
  press). A
  press on anything else goes to its part (`press` in
  `pointer.rs`). A key
  goes to the keymap first: a chord's action runs whatever has the
  keys, and only a key that is no chord's is typing, which goes to the
  sidebar's search field while it has them, and else to the shell
  of the pane in focus, as in a plain terminal, until a pane has
  an input box. A press on the field
  gives it the keys; Escape, a press anywhere else, hiding the
  sidebar or making it a rail takes them away, and what was typed stays. Nothing is
  searched yet: that waits for groups.
  Paste (`router/paste.rs`) reads the clipboard, hands what it
  holds to whoever has the keys, and says on screen what came of
  it; it holds no rule about a taker. The clipboard is
  met at a trait (`clipboard.rs`, `EngineClipboard`: `read`, which
  gives `flux-clipboard`'s `Held` or its error, values a test
  makes), boxed and handed in where the state is made
  (`StateStart.clipboard`), as the maker of shells is: the engine
  hands the real `Clipboard`, a test a stand-in that holds what
  the test put on it (`fakes.rs`, `Board`), and the `picture`
  example one of its own that holds nothing. The clipboard is
  read on the thread that draws, when the action runs. That
  breaks "Work that waits on something outside Flux is not done
  on the thread that draws": a read waits on the program that
  owns what was copied. The reason: what is pasted must be what
  the clipboard held at the press, the read is most often the
  system's own short call, and the old Flux read it so. What it
  can cost: a Mac sets no limit on how long that program may
  take to answer, and on X11 the library waits up to 4 seconds a
  read, of up to three reads, with no frame drawn and no key
  taken meanwhile. It is an exception, Claude's, for Matt to
  rule on; not yet read by him. What was read travels as it was
  copied: `Typing::Paste` holds a `Pasted`, text or files
  (`Pasted::Text`, `Pasted::Files`, whose `Debug` prints neither),
  and goes to whoever has the keys (`typist`) down the road a
  key travels. The taker says what it is typed as and whether it
  takes it. A pane's shell (`PaneShell::paste`) writes files as
  their paths (`flux-keys`' `paths_as_typed`) and text as it is,
  each through `paste_bytes`, in marks where its program asks,
  with the view put at rest first as for any typing. It asks its
  shell what the program wants at that moment, a take, as a turn
  of the wheel does, and not the modes of the last take: a paste
  that lands just after vim asked for marks would else go in as
  keys typed, and one just after vim left would be marked for a
  shell that asked for none. A key goes by the last take, as
  before. The sidebar's search field takes text at its caret,
  one line, and takes no files (`keys.rs`, `in_the_sidebar`).
  What came of it comes back up as one value, `Typed`'s
  `outcome` (`Outcome`, in `typing.rs`): `Nothing`, `Taken`,
  `Refused` (the shell took none of it, from
  `EngineShell::send`'s answer), `FilesNotTaken`, or
  `NamesLeftOut`; the worst of what happened, so files a shell
  refused are `Refused` though a name was left out too.
  `router/paste.rs` matches on it with every kind named. A paste
  is one send, whole or not at all: one refused is a warning
  notice, "the program is not reading: the paste was not sent",
  through `refusal::refuse`. Files handed to what takes none are
  said in a warning notice, "files cannot be pasted here", words
  that name no taker, as whoever says them asked nobody who took
  it. A file whose name cannot be typed is left out and said,
  "that file's name cannot be typed", the old Flux's words, and
  the rest are pasted. A picture and no
  text sends nothing and says so in the old Flux's words, a
  notice that is information. Nothing on the clipboard is nothing
  done. A clipboard that cannot be read is a warning notice in
  the error's own words, cause by cause, through
  `refusal::refuse`. A key refused is still the session's
  line in the log alone. Nothing pasted is in the log at any
  level, nor how much there was: what a file's name was is left
  out of the line that says it was not pasted. The chord and the
  menu's line are one press run once, by `MenuLink`. (Claude's,
  not yet read by Matt: that files travel as files and the taker
  writes them; the one `Outcome` and its order; that the search
  field takes no files, in words of Claude's, where the old Flux
  refused them to its find bar; that a name left out is said and
  the rest still pasted, as the old Flux did; that a paste asks
  its shell first; and the trait's
  use of `flux-clipboard`'s own two types.) Every way out
  (the Quit action, the window's close button, the last pane
  closing, by hand or as its shell ends) goes through
  `way_out::quit`, where Flux will ask first
  while a program runs. New, close, next and previous tab are the mux's,
  run from here, as split right, split down, close pane and the
  four that move the focus are (an arrow goes by the room the views
  say the panes are drawn in); a press on a pane gives it the
  focus; a
  new tab refused (`TabsFull`) or a split refused (`NoSplit`) is
  said on screen, a notice in the error's own words, and is a
  warning in the log (`refusal::refuse`), as a pane whose shell
  could not be started is; what failed on another
  thread is said on screen the same way and not in the log again
  (`Router::hear`, to `router/news.rs`, which calls the
  half of `refuse` that only shows, `refusal::show`).
  Flux always has a tab with
  a pane; closing the last pane of the last tab quits, and so
  does its shell ending. It names
  neither winit nor wgpu. The library makes public `run` and what
  a test drives with stand-ins: `Router`, what it is made from
  (`StateStart`), `WindowShape` and `Handed`, `Engine`
  and its `Parts`, a shell's two traits with `ShellStart`,
  `Sent`, `NoShell` and `TestCards`, the clipboard's trait
  (`EngineClipboard`), the real maker (`ShellSessions`, with
  `ShellToStart` and `MarkedShells`), `Saved`, the `Inbox` with its `Messenger`,
  `Wake`, `News` and `NotSaved`, the four traits (`EngineWindow`,
  `EngineRenderer`, `Clock`, `Settings`) and `SAME_PRESS`. `State`
  is not public, and nothing outside the router names it.
  `Router` gives two of the state's
  parts to read and not to change: its tabs (`Router::tabs`,
  the `Mux`) and its sidebar (`Router::sidebar`). The views
  are handed
  both already, as `Context.tabs` and `Root.sidebar`; only tests
  read them from the router today. Its public tests are
  `tests/flux_engine_tests/`, a file for each subject, with the
  stand-ins and, in `drive.rs`, what the tests share to drive a
  `Router`; the made-up `Measure`, the default theme and the
  key builders are `flux-testscene`'s. `router.rs` and the
  files under `router/` have no tests at their feet: every
  test of `Router` is public. Those left at the foot of
  `settings.rs`, `menu_link.rs`, `inbox.rs`, `contents.rs`,
  `kept.rs`, `wheel_arrows.rs`, `scrolling.rs`,
  `reason.rs`, `shell_sessions.rs`, `marked_shells.rs`,
  `shell_choice.rs`, `keyboard.rs`, `run.rs` and
  `engine.rs` are
  of what is not public (of `keyboard.rs`: the keyboard made of
  each platform and each choice of the settings; of `run.rs`: the
  window's config made of the settings, and that a zsh is handed
  the environment's `ZDOTDIR`; of `Contents`: a pane asked for or typed
  to that nothing fills, a pane of a tab behind, and where the
  person was, that a shell is started with the colors of the
  theme its keep was handed and the contents' count of lines;
  of `kept.rs`: what a round of closing came to,
  each line it logs among them; of `wheel_arrows.rs`: the part
  of a row carried, that it is forgotten when told, and the most
  arrows a turn is sent as; of `scrolling.rs`: a cell of no
  height, which no measurer of a public test has, and a turn of
  no rows;
  of `engine.rs`: a pane's wake; of the real maker:
  the `Launch` it makes of a pane, the fall back to the home
  folder, and that a shell and its terminal are started with one
  nonce; of a shell's marks: each failure and what is said of it,
  and the files put back; of the shell's choice: what it says in the log); three of
  `settings.rs`'s run the real thread that writes
  the settings file, and wait for it on a channel. What a shell
  is told of a cell's pixels is `pixels.rs`: a shell is started
  with and told the stand-in's pixels as they were said, at cells
  no arithmetic on points gives (one too large for a PTY among
  them, which is the session's to judge); a new scale that leaves
  the cells tells each shell on screen once, and a pane behind
  when its tab comes in front; the same size again tells nothing;
  through the `Engine` and its stand-in renderer the pixels of
  each scale arrive; and a terminal told new pixels and the same
  cells gives no frame, which is no error and changes nothing
  drawn, as with a pane that shows why it has no shell. A pane's
  cursor is `cursor.rs`, through a real terminal behind
  `EngineShell`: text typed and echoed moves the cursor drawn, a
  move alone is news that draws, a hidden cursor draws none, the
  shape a program asks for is drawn and the settings' again once
  it takes it back, the pane in focus is solid and another a
  border, the search field's keys and the window losing the
  keyboard make every cursor a border, and through the `Engine`
  the window is asked for a frame at each. What a program is
  told a color is is `colors.rs`, through a real terminal behind
  `EngineShell`, with a theme of four colors no theme has: a
  pane's shell answers with the colors of the theme the state was
  handed, as does each pane opened later; a question is answered
  by the terminal of the pane that asked and by no other, and
  nothing is typed to any shell for it; and a program that writes
  in the default color, one of the sixteen, one of the cube and a
  gray, and asks what each is, is told the color its cell is
  drawn in. What
  becomes of a pane whose shell ends is `shell_ends.rs`: which
  pane closes, where the focus goes (a split whose shell ended at
  once among them, where it goes on and not back), a tab's only
  pane and a tab behind, the last pane of all, an end found at
  each of the four takes and said once though its shell says it
  twice, and one found by the keep after a closing. A paste is
  `paste.rs`, with the stand-in clipboard: the text sent, a
  return for each line end, to the pane in focus and no other,
  in marks where that pane's program asks, by what it asks at
  the moment with news of it still on its way, and with no
  escape and no Ctrl+C left in it, files as their
  paths, a name that cannot be typed, a picture, nothing, a
  clipboard that cannot be read, the search field, files not
  taken there, a paste the shell did not take said on screen and
  a key not, files refused said as refused though a name was
  left out, the view put at rest, the chord and the menu's line each
  pasting once and one press as both pasting once, and that no
  line of the log at any level holds a marker that was pasted
  each of those ways, or its length. The reports of the keyboard
  are `focus_reports.rs`, through real terminals: told when
  asked and not when not, once for the same thing told twice,
  between two panes, with the window without the keyboard, the
  search field, a tab going behind, a pane closed, that a
  report rests no view, that a report goes by what the program
  asks at the moment, and that a shell found ended by the take
  before a report has its pane closed in that change. Ten
  tests start
  a real shell (`tests/pty.rs`, skipped where no PTY opens, as the
  session's are): a `Router` made with the real maker, whose
  program is a script that sets a made-up home and a fixed prompt
  and becomes `/bin/sh`, is handed each pane's news as it comes,
  up to a deadline, until the pane draws the prompt; and in the
  second a command is then typed as key inputs, and the pane
  draws the line the shell echoed, what the command printed on a
  row of its own, and the prompt again; and in the third the
  shell's program asks the system its screen's size
  (`flux-testpty`'s script, typed as key inputs), and reads the
  cells of the pane with the pixels the router was handed, and
  after a new scale with the same cells, the new pixels; and in
  the fourth, of two panes each with a real shell, `exit` typed
  as key inputs closes the pane in focus, and the other draws
  what is typed next; and in the fifth the state is handed a
  theme with a background no theme has, and the shell's program
  asks its background (`flux-testpty`'s script, typed as key
  inputs) and prints the one it read, once; and in the sixth the
  shell prints 200 numbered lines, typed for as key inputs, and
  the window is made ten rows taller: the pane draws the ten
  lines before those it showed, which had left the screen; and
  in the seventh the shell prints 200 numbered lines and the
  wheel is turned ten notches up over its pane, which draws the
  lines ten before those it showed, and then down past its
  rest, where it draws the newest again; and in the eighth the
  stand-in clipboard holds a command, which is pasted by its
  action and drawn on the shell's command line, and Enter then
  runs it and the pane draws what it printed. The last two start a
  real zsh, skipped where there is none, with a made-up home whose
  `.zshrc` sets the prompt: a command and `exit` are typed as key
  inputs, and the pane draws what it did with no marks, while its
  terminal logs each mark up to `exit`'s, in order; the second with the script
  files removed after they were written, which are there again.
  The wheel is `wheel.rs`: with noting shells, that the wheel
  scrolls the pane under the pointer and no other and the focus
  stays, the rows a notch and a distance come to, that the wheel
  over anything but a pane or with the sidebar's edge held
  scrolls nothing, that what is typed puts a turned view at rest
  and what sends nothing does not, and that a key with no wheel
  turned asks its shell nothing; and through a real terminal
  behind `EngineShell`, that the wheel turned up draws the lines
  that had left the screen and down the newest again, that a
  trackpad's part of a row puts the grid that part above its
  pane, the oldest line, a key typed that draws the view at
  rest, a scrolled view that stays while its program writes, and
  on the alternate screen the arrows in both forms, the part
  carried, nothing where mouse reports or no arrows were asked,
  the main screen's view as it was after, that a swipe sideways
  asks a shell nothing, and that a wheel goes by what the
  program asks now, each way, with news of it still to come.
  `flux-pty`
  and `flux-testpty` are `[dev-dependencies]` entries for it: the
  first only to tell "no PTY opens here" from any other failure.
  The `picture` example (`examples/picture.rs`) draws the app
  itself to a PNG with no window, for seeing what Flux looks like
  where it cannot be run: it makes a `Router` as the engine
  does,
  but for its shells, takes
  it through a named scene's few steps (`scenes`) by its public
  face, and draws its list with the headless renderer. Its
  `composing` scene hands in the inputs an input method would send,
  as none can be pressed there. It reads no
  file of the person's and nothing of their environment: the
  default settings, the built-in default theme, the platform's
  default keys, a made-up home folder, a clipboard of its own
  that holds nothing, and in every pane the test
  card's fixed screen. It starts no shell. One scene, `no-shell`,
  is handed a maker that starts none: its one pane shows why, and
  a split is closed again with a notice. One scene, `vim`, fills its pane with a
  terminal fed `flux-screenbuffer`'s recorded vim, up to where vim
  is at rest, in a window made as large as puts 80 columns and 24
  rows in the pane. vim with no settings of its own colors one
  thing, the tildes past the file's end, in bright blue, and the
  picture shows them so. One scene, `scrollback`, fills a pane of
  80 columns by 12 rows with a terminal fed a prompt, 30 numbered
  lines (one red, one longer than the pane is wide) and the
  prompt again, and then makes the window tall enough for 30
  rows (`Step::Hold`): the lines that had left the screen are
  drawn above it, from what the terminal keeps. One scene,
  `scrolled`, fills the same pane with the same lines and hands
  in a wheel turned five rows and a half up over it: the pane
  draws lines that had left the screen, the first of them half
  off its top. Two scenes, `mascot` and `mascot-tall`, fill a pane
  with a terminal fed Claude Code's mascot on a background of its
  own and a run of shades: the first at the default line height,
  the second at 3, the one setting of a scene that is not the
  default. Two more, `boxes` and `boxes-tall`, are a framed table, a
  rounded box and the other strokes at the same two line heights.
  One, `wide`, is Chinese, Japanese and Korean words in a framed
  table, with the cursor on the second cell of a wide character and
  a cut one after it.
- `flux-log`: Flux's logging. The only crate that names flexi_logger,
  and no flexi_logger type is in its public API.
  It knows nothing of Flux: `main` hands `flux_log::start` a
  `LogConfig` (name, file name, version, commit, issues link, and
  the crates whose lines are written only as warnings and errors)
  and the folder to write in. Those crates' lines below a warning
  are refused by a filter on the logger (`quiet.rs`), after the
  level the environment asks for has had its say, so no level
  asked for lets them in; a crate is told by a line's target, its
  name or its name and a module's.
  Its public tests are five, of `chain` and `LogError`
  (`tests/flux_log_tests.rs`). `start` sets the process's one logger
  and its panic hook, so no test calls it: the rest stay at the foot
  of their files, of what is not public, the level the environment
  names (`logger.rs`), which line is written (`quiet.rs`) and a
  crash report's name and text (`crash.rs`).

Logging: every crate calls the `log` macros (`log::info!`, …) and
none chooses where they go. Only `main` does, first thing, through
`flux_log::start`: a rolling file,
`~/.local/state/flux/flux_rCURRENT.log` (or under `$XDG_STATE_HOME`),
with warnings and errors also on the terminal, and a crash report
per crash in `crashes/` beside it. Read both when something went
wrong. An error is logged whole, cause by cause, with
`flux_log::chain`. No line of the log holds what a person typed, at
any level: an input is logged as its `Debug` text, which leaves it
out (`flux-input`). Nor does one hold what a program printed. The
terminal's library and its parser log that themselves, at debug and
at trace (a title, a link's address, each OSC they have no use for),
so the lines of `alacritty_terminal` and `vte` are written only as
warnings and errors, whatever `RUST_LOG` asks for: `run` names the
two in the `LogConfig` (`LOG_WARNINGS_ONLY`), and `flux-log` refuses
the rest. That the real logger refuses them is read, not run: only
its rule is tested. A test that makes Flux crash runs on a copy of the
source in the scratchpad, built there: never an edit to this checkout
or a build into its `target/`, so what Matt runs is never broken.

A new crate is a new layer. A piece we know will stand on its own
gets its crate early, even with one user (the renderer, the log), so
it stays apart from the start. Where the old Flux already cut a piece
into a crate, that cut comes first, never a stand-in to move later:
read the old crate and port its shape (as `flux-keys` was). Many
small crates, each named for one thing. Matt decides.

## Whose rules these are

A line that ends "(Matt, a date)" is a decision Matt made that day.
A line with no name was written by a Claude. On 2026-12-22 Matt was
shown a list of every rule under "Code rules", "How the work goes"
and "Checks" as they stood, and signed off on them all, for now.
He decided the named ones and agreed to the rest: say so when
quoting one. A rule added after that day says whose it is, "Matt"
with the date or "Claude's, not yet read by Matt", and is not his
until he has read it.

## Code rules

- Fixed values (names, sizes, labels, colors, settings) live in the
  crate's `constants.rs`, never inline. Text in log and error messages
  stays where it is used.
- Errors are values: a crate's own error enum, written with
  `thiserror` (Matt's yes, 2026-12-22), with `Display` for its own
  message and `source()` keeping the cause. The message leaves the
  cause out, so a log that walks the chain shows each link once. No
  `unwrap`/`expect`/`panic!` in shipped code.
- No comment says what the code does: names, types and test names
  do that, and the checks keep them true. A comment says why, only
  when the code cannot (a limit of winit, a reason for a value). No
  doc comments on items, no file headers. A lint exception's reason
  goes in `#[expect(lint, reason = "…")]`.
- A value's unit is its type, not a comment. Every place and length
  outside the window and the renderer is in points; a pixel value has
  its own type (`PixelSize`, the renderer's `PixelRect`) and never
  leaves those two, but for one: the terminal's cell in pixels,
  which a shell's PTY is told, as long as screens of more than one
  pixel to a point are handled correctly (Matt, 2026-12-23). The
  tests that hold that are the renderer's at scales 1, 1.5 and 2
  (`tests/capture/cell_pixels.rs`) and the engine's on a change of
  scale (`tests/flux_engine_tests/pixels.rs`, and the walk). The
  value leaves the renderer as a `PixelSize` and goes on inside a
  `TerminalSize`, as its `cell_pixels`; no view is handed it, and
  nothing between the renderer and the PTY does arithmetic on it
  or lays anything out by it (how it is carried is Claude's, not
  yet read by Matt). Another pixel value leaving the window and
  the renderer is a new exception, to ask Matt for (Claude's
  reading of his answer, not yet read by Matt).
- No `unsafe`: the workspace denies it. One exception, Matt's yes
  on 2026-12-20: `flux-renderer`'s `metal.rs`, behind
  `#[expect(unsafe_code, reason = "…")]`. Another needs his yes; the
  rule itself stays.
- No bare `as` casts: a conversion is named (`f64::from`,
  `u32::try_from`). Where none exists (`f64` to `f32`), `as` sits in
  one small function in `flux_math::num`, with an `#[expect]` and its
  reason. Places are `f32` points from where they enter Flux
  (`os_input.rs`).
- Unit-test anything that can be tested without a window or a GPU
  (pull the pure part out into a function if needed). A test of what
  a crate makes public goes in the crate's `tests/` folder, where
  only the public face can be reached; a test of a private function
  stays in a `#[cfg(test)] mod tests` at the foot of its file. The
  public tests are the thorough ones, and the private ones are few
  and small (Matt, 2026-12-22). A crate's public tests are one
  program, named for the crate: `tests/flux_mux_tests.rs`, or
  `tests/flux_mux_tests/main.rs` with a file for each subject when
  one file would be hard to read. Nothing is made public only so
  that a test can reach it. A should-not-happen
  that is logged before a fallback is checked by a test that reads the
  log (`flux_testlog::logged`).

## How the work goes

- Two things that do work for each other (the engine and the
  settings file, the engine and the window) meet at a trait, so each
  is tested with a stand-in for the other (Matt, 2026-12-20). A
  value handed over (a `DrawList`, an `Input`) needs none: a test
  makes the value.
- Work that waits on something outside Flux (the disk; later the
  shell) is not done on the thread that draws. (One thing breaks
  this today: a paste reads the clipboard on that thread. The
  reason and the cost are under "Layers", `flux-engine`, "Paste":
  an exception, Claude's, for Matt to rule on; not yet read by
  him.)
- Only the engine reads the clock (`parts.rs`, `Clock`). Whatever
  else turns on the time is handed a moment, as a view is handed
  its bounds. (Claude's. It carried Matt's name until 2026-12-22,
  when he said he never made it: a Claude put the clock in the
  engine. He lets it stand.)

- One small step at a time. A step ends with something Matt runs and
  sees, the checks below passing, and a commit he says yes to.
- No screen captures and no screen-recording permission: what is drawn
  is checked by Matt looking, or off screen: a test in
  `crates/flux-renderer/tests/capture/` that reads pixels back, or
  a PNG from the snapshot example, which an agent can open and look
  at. Nor fake keys or clicks: they land in whatever app is in front.
  A test drives `Router` instead: it runs an `Action`, or hands
  in the
  `Input`s a key or a click makes, and reads the `DrawList` back.
- One agent, on the main checkout. No worktrees, no parallel agents,
  no review rounds by other agents unless Matt asks for one.
- Port, don't drag: take an old piece only when a step needs it, read
  it whole, and bring over only what fits the new layers. Before
  building anything the old Flux had, read how it did it
  (`old/crates/`) and port that, rather than invent another.
- A new third-party crate waits for Matt's yes.
- No globals, singletons or mutable statics: everything hangs off an
  object that is passed in. One exception, Matt's yes on 2026-12-19:
  `flux-testlog`, which only tests depend on. The `log` crate sends
  every line to one logger per process, set once, so the logger that
  catches lines for tests is a static, and each test's lines are its
  thread's own.

## Checks

```
scripts/check.sh            # everything, before a push
scripts/check.sh --commit   # format, clippy, tests: what every commit runs
cargo run                   # opens the window
cargo run -p flux-renderer --example snapshot -- /tmp/flux.png
                            # draws a fixed scene to a PNG, no window
cargo run -p flux-renderer --example snapshot -- target/pictures/card-15x.png card 1.5
                            # a terminal's test card, at a scale:
                            # shapes (when none is named), card
cargo run -p flux-engine --example picture -- target/pictures/tabs.png tabs
                            # draws the app itself to a PNG, no window:
                            # start (when none is named), tabs, panes, notice,
                            # composing, vim, no-shell, scrollback,
                            # rail, scrolled, mascot, mascot-tall, boxes, boxes-tall,
                            # wide
cargo run -p flux-views --example rail -- target/pictures
                            # draws a rail closed, half open and open over a
                            # pane of text, with long titles: three PNGs
cargo run -p flux-shellsession --example prompt
                            # starts /bin/sh on a PTY, types a command and
                            # prints its screen as text (outside the sandbox)
cargo run -p flux-screenbuffer --example lift_time --release
                            # prints how long a lift of every row a screen
                            # keeps takes (it reads a clock, so it is no test)
```

The pre-commit hook (`.githooks/pre-commit`, turned on with
`git config core.hooksPath .githooks`) runs `check.sh --commit`, a few
seconds. There the pixel tests pass without running when no GPU opens
(as in Claude Code's sandbox); the full run sets `FLUX_REQUIRE_GPU=1`,
so there they must run. The tests that start a shell on a PTY
(`tests/pty.rs`, and `flux-shell`'s `tests/pty/`) are the same: skipped where no PTY opens, and run
by the full check with `FLUX_REQUIRE_PTY=1`. It also adds clippy for Linux, `cargo machete`
(dependencies listed and never used) and `cargo deny` (`deny.toml`:
allowed licenses, no crate with a known security advisory, crates.io
only). Every warning is an error in the
checks; a build in progress only warns. There is no CI.

Every run also counts each source file's lines of code, down to its
`mod tests`: past 400 the check says so and passes, and past 500 it
fails (Matt, 2026-12-22). It is the one warning in the checks that
is not an error: a file is told it is getting long while there is
still time to plan the split. Files in `tests/` are not counted.

The lints are as strict as they go without two asking for opposite
things: every rustc lint group, clippy's pedantic, nursery and cargo
groups, and each restriction lint that contradicts nothing. The doc
lints are off: Flux is an app, and no one reads its API docs.
`Cargo.toml` names each lint left off and why. An exception in code is
`#[expect(lint, reason = "…")]`, never `#[allow]`.

Inside Claude Code's sandbox the window server is blocked (a run logs
"Connection invalid"), no PTY opens, and `cargo deny` cannot write its
advisory cache. Each needs a run outside the sandbox, so
`scripts/check.sh` does too.
