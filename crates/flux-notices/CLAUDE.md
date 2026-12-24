# flux-notices

What Flux has to say for a few seconds, the rules
only, ported from the old Flux's `notices.rs`. A `Notice` is one
line of words and a `Tone` (a warning for a thing refused or
failed, or information). `Notices` holds the one showing: `say`
puts a notice up in place of any other, `current` gives the one
showing at a moment, which is none once it has been up 4 seconds
(`SHOWN_FOR`), `expire` takes down one whose time is up and says
whether it did, and `deadline` is the next moment that changes
what shows. It never asks the time: each of these is handed the
moment, so its tests use made-up ones. The words are not its
own: each error says its own (`NoSplit`, `TabsFull`), and the
engine hands them over. Not ported yet, each with the step that
needs it: a notice that waits its turn behind the one showing,
and the question a second press answers. A toast and a notice
are one thing, and "notice" is the word (Matt, 2026-12-21). It
depends on nothing.
