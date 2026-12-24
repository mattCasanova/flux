# flux-lookup

What is asked of the disk on a thread of its own: the two files the commands
run before are in, and what a folder holds. (All of it is Claude's, not yet
read by Matt.)
`HistoryWorker::start` is handed the files and who to tell, on its thread:
- As it starts it reads both and tells what they hold, laid together
  (`Found::Before`). `read_again` reads the shell's once more if its length
  or its time changed, and tells what is new (`Found::New`). With nothing to
  tell it tells nothing.
- `keep` adds a command to Flux's own, `history` in the folder it is handed,
  in one write at its end (`flux-file`, `append_private`): so two Fluxes can.
  That file is never cut. The shell's is only read.
- Of either the last 8 MiB are read. One that is no plain file, that may not
  be read, or that is damaged is a warning, once, that names no path; no file
  is nothing.
- Neither call waits. Dropped, it reads no more, and is waited for until what
  was to be kept is on the disk, a second at most: a disk that has gone does
  not hold up Flux as it closes, and what it had not taken is lost.
Limits: where `XDG_DATA_HOME` is set on a Mac, the old Flux kept its file in
`~/.local/share/flux` all the same, and it is not read. Another Flux's commands come by the shell's file alone. A shell that
writes a command while its file is being read may have it there twice, until
the next start. A file made a pipe between the look at it and its opening
holds the thread up.
`FolderWorker` lists a folder for a word being completed, on another thread,
so that a dead disk under one holds up no history.
- `ask` is handed a folder's whole path and the moment, and returns the number
  its answer will have. A question that still waits is dropped for a newer
  one, and never answered.
- The answer is what `flux-complete` `Found`, for that folder's `Look`, in no
  order, and whether it was cut, at 10,000; and how many names no line can
  hold. Or it is why there is none, which names no folder.
- Dropped, it is not waited for. A folder that never answers holds its thread
  for good. A question that finds every thread at one asked 300 ms before or
  more is given another thread, up to four, and past that none is listed until
  one answers: each is a warning, once, that names no folder. This
  is looked at only as a question is asked: one asked within the 300 ms waits,
  until it is asked again.
10,000 entries take 3 ms to list, 1 ms to fit, and a line of 64 KiB under 1 ms
to read, a release build on a Mac (the example `tab_time`).
`Questions` is the queue such a thread waits on, bounded by whoever puts a
question in; the engine's branches wait on one too. Of Flux's crates it names
`flux-complete`, `flux-history` and `flux-file`, and a test keeps it so.
