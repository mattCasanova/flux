# flux-window

The window and its event loop.

- No type of winit or muda is public. `os_input.rs` is the one file
  that reads winit's events.
- The loop ends only when the app says it is quitting. The close button
  is an input.
- Wakes from other threads are merged. The loop notes that none is
  waiting before it calls the app, so a wake sent while the app works
  wakes it again.
- No log line uses winit's own `Debug` of an event: it prints what a
  key typed.
- Nobody can press a key in a test. What winit sends for a dead key, an
  input method and an Option that is Alt was read from winit 0.30.13's
  source (`platform_impl/macos/view.rs`): read it again at an upgrade.
- Only a Mac has a menu bar: on Linux muda would pull in GTK.
- `pointer_place.rs` is the one file that names `objc2-app-kit`, for
  where a file was dropped. It goes, with the crate, when winit says
  the place: read `WindowEvent`'s drag events at an upgrade.
