# flux-words

A command line read as a shell reads it, and a name written into one. Pure:
it names no other crate of Flux's. The old Flux had two readers, its
completion's and its colors', which did not agree on `x+=1`: this is the one.
(What is not the old Flux's is Claude's, not yet read by Matt.)
- `tokens` hands back a line's words and signs, over several lines, and each
  user goes through them. A word says what it is by where it stands (`Role`),
  and its pieces are its characters less their quoting. What only the shell
  can say (`$NAME`, a sum) is an `Expansion`. A `$(…)` is one piece that says
  where the line inside it is, to be read in its turn.
- `at_caret` is the word at the caret, in the innermost `$(…)` it is in, and
  what is left of that word past it. Whatever is put there is to leave the
  quote that is open there open (`Quotes::after`).
- **A name put in must never run.** So there is no word at a caret where it is
  not sure how a shell at a prompt reads the place, or that all after it would
  still be read as it was: inside a pair of backticks, where a layer of
  backslashes goes first; inside a sign, a variable, or what a backslash
  escapes; where the word touches a `(`, `<` or `>`; before a `#`; between a
  `>` and the file it has; in a quote that nothing after closes; and anywhere
  after a comment (zsh at a prompt takes `#` for a character, and the quotes
  after it for quotes), the text a `<<` takes, a `!` or a line's first `^`
  that calls back a command, `case`, `$[`, or a `${…}` or a sum with quotes or
  the like in it (`Cursor::is_sure`). A new doubt goes there.
- `written` writes a name for the quote it is told is open. A shell reads it
  back as that name where that is the quote, and else it may run: ask
  `at_caret` first. In double quotes `!` and a backtick, and in single ones
  `'` and a backslash, are written outside them, as fish misread the old
  Flux's. A name with a control character cannot be written (`is_writable`).
- It is one walk with a list of the levels it is in, so a line as deep as it
  is long costs no more than another and nothing calls itself.
`tokens` reads as a POSIX shell does, with zsh's and bash's `$'…'`, `<(…)` and
`NAME=(…)`, and has no doubts: it is for showing a line. Limits: it takes a
comment for one. The patterns of a `case` after its first are taken for
commands, and in a `$(…)` one's `)` ends it. `((` is always a sum, and what is
in one, or in `${…}`, is not gone into. The line inside backticks still has
its layer of backslashes. Fish has `(…)` for `$(…)`. An alias, or an option
that changes what is a quote, is not known.
`tests/flux_words_tests/shells.rs` has 20,000 names written after no quote and
read back by `sh`, zsh, bash and fish where they are (those in `$'…'` by zsh
and bash), and 3,000 lines of quotes, blanks and comments read as `sh -c`
reads them. What zsh does at a prompt is tested in `flux-complete`.
Nothing typed is printed by `Debug`.
