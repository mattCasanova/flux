# flux-shell

What to start as a pane's shell, pure. `launch`
turns what is known (`Known`: the shell's program, whether it is
a login shell, the folder, and what the terminal says it is) into
what to start (`Launch`: the program, the name it is started
under, its arguments, what is set in its environment and taken
out of it, and the folder), all plain values. A login shell is
started under its own name with a dash before it (`-zsh`), which
is how every shell is told, so no argument is passed. `TERM` and
`COLORTERM` are set to what it is handed (the old Flux's
`xterm-256color` and `truecolor` are the caller's to hand in:
`flux-screenbuffer`'s `TERM` and `COLORTERM`). `PWD` is the folder, where
there is one, so a shell says a link by its name (Claude's, not yet read by Matt).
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
`VTE_VERSION`. Left as they are, the person's own: `OLDPWD`,
`CDPATH`, `SHLVL`, the locale, `SSH_AUTH_SOCK` and `GIT_*`. It reads no environment and no file,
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
`[shell]` says. `history_file` says where zsh keeps its history, the old
Flux's rule: the exported `HISTFILE`, or `.zsh_history` at home. One set in
a person's own files, and not exported, is not known.
A shell's marks (`flux-marks`) are asked for by `Known`'s `marks`, a
`Marks`: the nonce, the scripts, and the person's `ZDOTDIR`, which is
zsh's alone (fish's step, which has a variable of its own to put back,
changes that field). Which script a shell has is a row in
`constants.rs`, by its program's file name: zsh's today. A shell with
none is started as if no marks were asked for.
`Scripts::under` a folder says which files are to be there (`files`,
each a path and its contents), here or on another machine. This crate
writes none: `Scripts::write` is handed who does, and gives a
`WrittenScripts` once each file is written, which is the only way to
one, and `Marks` needs one. A zsh started by files that are not there
would read none of the person's own. The nonce goes in one variable for
every shell (`FLUX_NONCE`), whose value `Debug` of a `Launch` hides.
`sends_marks` says whether a program is a shell with a script, for
whoever makes the nonce to ask first. The engine writes the files and
makes the nonce (`marked_shells.rs`).
zsh's two files are in `zsh/`. `zshenv` is what zsh reads first, as
`ZDOTDIR` names its folder: it takes the nonce out of the environment,
reads `marks.zsh`, puts `ZDOTDIR` back, and reads the person's `.zshenv`
last. zsh reads the rest itself, and nothing is typed into it.
`marks.zsh` holds the hooks; how they keep the person's own hooks,
options, `$?`, `$_` and `$pipestatus` as they would be, and each limit,
is said there. It changes two things of theirs: `PROMPT` and `RPROMPT`
are empty while a prompt is there, as Flux draws a header above it, and
theirs again for a command and their hooks; and `PROMPT_SP` is off, so
that zsh writes no `%` into the block of output that ends no line.
What whoever reads the marks must know:
- Each prompt is, in order: the command's end (`D`), before any
  `precmd` hook of the person's; the folder where it is new (`F`), the names
  the shell can run where one is new or gone (`N`, the old Flux's) and the
  prompt's start (`A`), after all of them; and where typing starts
  (`B`), at that same place. A command's start (`C`) comes after their
  `preexec` hooks.
- Ctrl+C, Enter on an empty line and a line that does not parse send
  `A` and `B` alone. `exit` and `exec` send a `C` and no `D`.
- With no line editor there is no `B`.
- A prompt drawn again (a job's notice, Ctrl+L, a new width, their
  `zle reset-prompt`) sends nothing new.
- A program that dies on the alternate screen has its `D` there. The `A`
  after it says it is gone: no shell inside one has the nonce to sign.
- The line said is the one typed: for `r`, that is `r`.
- The rest of an unfinished line, read at zsh's own next prompt, is said once
  for each row of it (`S`).
Two keys no keyboard has are bound in every keymap before each prompt, for
Flux alone to send at an open prompt (`line_keys.rs`), each in one write
with a number and a count. The shell replies (`R`) to each, in order.
- `submit_bytes`: this line, and nothing that lay there, is run, past every
  widget of theirs but a `zle-line-finish`. `taken` is the word that the shell
  has it: a `C` never comes for an empty line or one that does not parse, and
  the next `A` may be of a line typed ahead. Until then whoever sent it keeps
  the text.
- `hand_back_bytes`: the line is said and emptied. One past 64 KiB stays.
- Each names the first ask whose text has not come: what was handed back since
  goes in front, and is kept until then.
- One that came `cut`, or `not-at-a-prompt`, did nothing. A terminal keeps
  some 1,000 bytes for a shell that is not reading, and shows them. A cut one
  is told after a second with no more of it.
- No reply comes to one whose key was lost: cut within it, or after half a
  key of theirs (Ctrl+X). Each reply says which submit was taken last.
- A marked paste can hold neither key. One not marked can.
- 64 KiB takes 0.1 s, all of escapes 0.9 s. Of more rows than the screen, zsh draws the last.
Its public tests are `tests/flux_shell_tests.rs`, and `tests/pty/`,
which start a real `/bin/zsh` with a made-up home. `screens.rs` is the proof
the design of blocks stands on (T2c). `startup.rs` and much of `hooks.rs` run
one session with the script and without, and hold them to look the same.
(Claude's, not yet read by Matt: how a script is loaded and named, that
a `Marks` needs written files, where each mark is sent from, that they
go to `/dev/tty`, how the prompt is emptied, `PROMPT_SP`, and the two keys.)
