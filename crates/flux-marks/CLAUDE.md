# flux-marks

Reads the marks a shell's script sends, pure. `read`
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
