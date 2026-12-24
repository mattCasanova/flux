# flux-config

The settings file, ported from the old Flux's: the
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
