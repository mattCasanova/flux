# flux-input

Flux's own events, pure: `Input` (`input.rs`), keys
and `Modifiers` (`key.rs`), mouse buttons and the wheel
(`pointer.rs`), and what an input method sends in place of the
keys it took (`compose.rs`): `Composing`, the text it is still
putting together (a dead key's accent waiting for its letter, the
sounds a Chinese word is picked from) with the part of it the
method marks, in bytes, which is its caret where that part is
empty; and `Composed`, the text it made. `Composing` with no text
says nothing is being composed any more. No window type is in
them; the window makes them.
One thing goes the other way: `PointerShape`, what the pointer is
drawn as (an arrow, or resize arrows across or up and down: the
old Flux's shapes, one by one as a step needs it), which the
engine hands the window.
A key's input never prints what was typed, so no line of the log
can hold it: `Debug` for `KeyInput` and `Key` is written by hand
(`key.rs`) and says only that a key typed and how many characters,
with Space as any other character. A key that types nothing a
person reads (Enter, an arrow) is printed by name. Text from an
input method is typed text too: `Debug` for `Composing` and
`Composed` says how many characters, and of a marked part only
that there is one, as its bytes beside that count would tell one
alphabet from another. `hidden.rs` is the one place that says
how hidden text is printed. Its public
tests are `tests/flux_input_tests.rs`.
(The old Flux's `flux-input` was its command-line editor; that
comes back under another name.)
