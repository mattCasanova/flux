# flux-keys

What Flux can do, which keys do it, and what a key or a paste sends a
program.

- Every `Action` is one row of the table in `constants.rs`, and is in
  one menu and no more.
- Quit is Flux's own action, never the system's menu line, which would
  end Flux without asking.
- A key is asked of the keymap once (`key_is`): a chord's press, the
  rest of a chord, or typing. So a held chord's repeats are never typed.
- What a key or a paste sends is pure, and the keyboard is handed in,
  so every keyboard's bytes are tested on any machine.
- A key with Cmd held sends a program nothing.
- A marked paste has every escape, U+009B and Ctrl+C taken out, so
  nothing in it can end the paste early and be read as typed.
