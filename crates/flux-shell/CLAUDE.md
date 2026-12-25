# flux-shell

What to start as a pane's shell, and the script that has it send marks.

- It is pure: no environment, file or thread, and none of Flux's
  crates. Whoever calls it writes the script files.
- A `Marks` needs a `WrittenScripts`. A zsh started by files that are
  not there would read none of the person's own.
- `Debug` of a `Launch` hides the nonce, and the script takes it out of
  the environment first thing.
- `zsh/marks.zsh` runs before each prompt in the person's own shell. It
  keeps their hooks, options, `$?`, `$_` and `$pipestatus` as they
  would be, and says how in the file. Change it with care, and run
  `tests/pty/` outside the sandbox after.
- It changes two things of theirs: `PROMPT` and `RPROMPT` are empty
  while a prompt is there, and `PROMPT_SP` is off.

What a reader of the marks must know:

- Each prompt sends the command's end (`D`) before any `precmd` hook of
  the person's; then, after them all, a new folder (`F`), new names
  (`N`), the prompt's start (`A`) and where typing starts (`B`). A
  command's start (`C`) comes after their `preexec` hooks.
- Ctrl+C, Enter on an empty line and a line that does not parse send
  `A` and `B` alone. `exit` and `exec` send a `C` and no `D`.
- A prompt drawn again sends nothing new.
- Flux sends two keys no keyboard has (`line_keys.rs`): one runs the
  line, one hands it back. The shell replies (`R`) to each, in order.
  Until `taken` comes, whoever sent a line keeps its text. No reply
  comes to a key that was lost.
