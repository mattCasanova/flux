# flux-words

A command line read as a shell reads it, and a name written into one.

- **A name put in must never run.** `at_caret` gives no word where it
  is not sure how a shell at a prompt reads the place
  (`Cursor::is_sure`). A new doubt goes there, and `flux-complete`
  offers nothing where there is one.
- `written` writes a name for the quote it is told is open. Ask
  `at_caret` first.
- `tokens` has no doubts. It is for showing a line, never for putting a
  name in.
- This is the one reader. The old Flux had two, which did not agree.
- `Debug` prints nothing typed.
