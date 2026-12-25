# flux-marks

Reads the marks a shell's script sends.

- The grammar is written once, at the top of `read.rs`. The script
  (`flux-shell`) and the reader ship as one, so it may change.
- A mark is missed, never misread: its last part counts the bytes
  before it, and a job's output landing in a mark breaks the count.
- The signature is looked at first. Nothing more is told of a forged
  mark, and it is logged at debug, once a pane, as a hostile file can
  hold thousands.
- The nonce is a password, sent whole in each mark. It keeps out text
  sent to the screen. It does not keep out a program running as the
  same user.
- A line and a folder are bytes, not text. Running a line again uses
  the bytes, never a copy made to show.
- `Debug` says nothing of a line, a folder or a nonce.
