# flux-history

The commands run before, pure: it is handed bytes and times and names no
other crate. Ported from the old Flux's `flux-input/history` and its
reader of zsh's file. (What is not the old Flux's is Claude's, not yet read
by Matt.)
- `Entry` is one command and when it ran. `Entry::of` gives none for what no
  history keeps: a command of nothing, one that starts with a blank, one that
  is no text, or holds a NUL, or is past 64 KiB. The old Flux put a mark for
  a byte that is no text; run again that would be another command.
- `of_zsh` reads zsh's file, with its times or without, and the bytes zsh
  hides in it. `of_flux` and `own_line` are Flux's own form, the old one's, so
  each Flux reads the other's file. Half a last line is no command, nor what
  is left of the first where the bytes `Begins::Anywhere`. `ENDS_A_CUT_LINE`
  closes one a write cut short, so that it reads as none.
- `Merge` lays the two files together as Flux starts, and then says what is
  new in the shell's (`new_in`) but for what ran here (`ran_here`). Its rules
  are over it, in `merge.rs`. It is slow (100,000 commands in both files: 20
  ms to read, 96 to merge, a release build on a Mac), so not for the thread
  that draws.
- `History` is what a walk goes through, 10,000 at most. A place is a
  command's for good, whatever is put before it or after it: places begin at
  10,000, so that files read late have room before. Who walks says which
  commands it can take, and the rest are passed over. Files read late that
  hold what ran meanwhile have it there once, where nothing ran between.
  `rest_of` is what the newest that begins with a text goes on with.
- `all` is a copy of each with its place, for a list of them; `holding` says
  which of those hold every word looked for, each command once, and `ago` how
  long ago one ran.
Limits: a command another terminal saved late is among the newest until the
next start. A shell that tidies the blank off a line's front has it kept. A
file with no times that was written anew beyond telling has nothing new; one
caught half written has none either, but at Flux's start: the rest is then
new. The old Flux offers a line a write cut short as a command: this one does
not, but the old one shows it with a NUL at its end.
Nothing is printed by `Debug`, not how many there are.
