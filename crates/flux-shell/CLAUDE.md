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
- `fish/marks.fish` is read after the person's config, by
  `--init-command`. Of theirs it takes the three prompt functions,
  which then draw nothing, and it stands in front of fish's own
  `__fish_paste`. What it does not do is listed at its top. Run
  `tests/pty/fish.rs` outside the sandbox after a change, on a
  machine that has fish.
- fish is started with `--features no-query-term`, and must be
  (Matt, 2026-12-30, over having Flux wait for fish's question). One
  that asks its terminal at each prompt plays back a paste that came
  before the answer out of its place, and a line handed over as the
  prompt opens is typed in as text.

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
- Each script binds its own two keys, as fish drops zsh's: whoever
  sends asks `LineKeys` of the program it started.
- fish differs from zsh in four things. Its `D` comes after the
  person's own handlers have printed. Ctrl+C at its prompt sends
  nothing, as the prompt does not move. `exit` sends a `D`. A line
  submitted that does not parse, or is not whole, is said to be
  `taken`, is left on fish's own line, and an `S` follows.
