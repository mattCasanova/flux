# flux-complete

What the word at the caret can be completed to, and what is put in its place.
Pure: no disk and no environment, and of Flux's crates it names `flux-words`
alone. Ported from the old Flux's `autocomplete`. (What is not the old
Flux's is Claude's, not yet read by Matt.)
- `asked` is handed the line, the caret and the two folders a path may be
  named from (`Around`), and says what is to be looked up (`Look`): a folder,
  by its whole path; the branches of the pane's, for the first word after `git
  checkout` or `git switch`; or nothing, for `~` and `..`, which only want
  their `slash`. Or it says why nothing is offered (`Unoffered`): `NotSure`
  is wherever a name put in might run (`flux-words`, "must never run").
- Whoever looks it up hands back what it `Found`, with the `Look` it is for.
  `Found::new` puts them in the order shown, once and on the looker's thread:
  folders, then the rest by their letters, whatever their capitals, accents and
  kind. `fits` is those that fit, and none where the `Look` is
  another: so a list of another folder, as after `cd`, is never used. `row` is
  how one is shown, with how much of it is typed, and `takes` the `Edit` that puts one in. `at_once` is the
  edit a Tab makes with no choice to make: the only one that fits, or the most
  that all begin with; and none where the list was cut.
- It keeps nothing. After a key it is asked again.
- After an `Edit` the caret goes to the end of the text put in. All after the
  edit is read as it was, by `flux-words`' reader: tested at every caret of
  10,000 generated lines (`after.rs`), told by its tokens. That zsh reads the
  same, and that no name runs, is tested by zsh itself with its history on and
  its comments off (`shells.rs`: `-f -i -s`, by its input and not by its line
  editor), at 19 kinds of place and in 600 generated lines.
Rules: `cd` is offered folders and links to them, and nothing else is. A name
that starts with a dot is there once a dot is typed. Capitals do not matter,
nor which form an accent is in, and what is written is the disk's own name. A
link is given a slash after `cd` alone: `rm link/` is the folder it leads to.
A path that starts its word with `-` or `+` is written after `./`: `vim +cmd`
runs it.
Where it leaves the old Flux: a variable is not followed, as Flux's is not the
shell's; a redirection's file is any file, after `cd` too; a command typed as
a path is completed; hidden names have no setting; what several begin with is
filled in; and nothing is offered where it is not sure.
Limits: a name that is no text, or has a control character in it, is no
candidate, as no line can hold it. Accents are matched for the letters in
`ACCENTED`: not for a letter with two, nor for Korean. `~name`, a value after
`=` (`NAME=`, `--name=`, `dd if=/etc/`), and a runner's own options (`sudo
-u`) are offered nothing. `CDPATH` is not read, so `cd` is offered the pane's
folder's alone. After `git -C folder checkout` there are paths. What is handed
on to be read as a command again (`eval`, `sh -c`) runs what a name says, as
it does from any shell's Tab.
Nothing typed and no name is printed by `Debug`.
