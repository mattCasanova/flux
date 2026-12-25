# flux-shellsession

One running shell: a terminal behind a lock, a PTY, a thread that reads
and a thread that writes.

- Whoever holds a session is drawing, so nothing it calls waits on the
  shell. The lock is handed over fairly (`fair_lock.rs`): a caller
  waits for one step of the reader at most.
- One holder is meant: what changes a session takes `&mut self`, as two
  sizes told at once could reach the PTY out of order.
- No guard leaves the crate. A lock whose holder panicked makes its
  session ended.
- The wake is called once after a step, and not again until a frame is
  taken. A wake is answered by a take, shown or not. A session not
  shown is woken only for an end, new facts, a reply or a command's
  start: a flood wakes nobody.
- What is typed and what a program is answered go through one queue, in
  order. Each kind has its own bound, 1 MiB, so neither crowds out the
  other. A send is taken whole or refused whole, and one refused is
  dropped.
- A cell's pixels that do not fit a `u16` are told as not known, never
  cut (`told.rs`).
- No line of the log says a byte that was sent, or how many.
