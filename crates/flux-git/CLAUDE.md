# flux-git

The branch the repository a folder is in is on, read from git's own
files as the old Flux's sidebar read it (`branch`). It runs no program,
keeps nothing and logs nothing; none of the old `flux-git`, which runs
`git`, is here yet. (What is below is Claude's, not yet read by Matt.)
- It looks for the nearest `.git` at the folder or above it. A folder
  come to by a link is looked at where it really is, as git does.
- A `.git` that is a file (a worktree's, a submodule's) is followed once
  and ends the search, so one that names itself goes round nothing.
- A detached head is its commit's first seven letters.
- None is a folder in no repository, one that is not there, and a
  repository that keeps its branches in git's reftable, whose `HEAD` does not say.
- Both files are taken as anyone's: a plain file, 8 KiB at most, and
  nothing git would not write there. A name is bytes, with no control
  character in it, 1 KiB at most, as it is measured where it is drawn.
- A file that is there and is not so is an `Unread`, and so is a folder
  that cannot be come to. It names no folder, and two of a kind are
  equal, so whoever logs them says each once.
Limits: it reads no `GIT_DIR` and no setting of git's. It waits on the
disk as long as the disk takes, for ever on a network folder that is
dead, so it is not called on the thread that draws (`flux-engine`,
"Branches"); a `.git` file in a hostile repository may name such a
folder. A file is looked at and then opened, in two steps: one made a
pipe between them holds the thread up too.
It names none of Flux's crates.
