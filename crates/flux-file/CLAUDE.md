# flux-file

Reads and writes Flux's own files, so no other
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
