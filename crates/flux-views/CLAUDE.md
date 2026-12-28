# flux-views

What Flux shows.

- A `View` lays itself out, draws, and says what is under a point, all
  from the same layout.
- A `Hit` is a place and never a deed: the engine decides what a press
  there does.
- What is on screen is one of three kinds (Matt, 2026-12-20). What Flux
  is about (the mux, the theme) is a crate that draws nothing. A thing
  with state is one object that holds it, takes its input and draws
  itself (`Sidebar`, `TextField`). A thing with none is a value built
  for one draw.
- Nothing that can be worked out is stored.
- Everything is in points. No view names a pixel type, winit, wgpu or
  the renderer, and none reads a clock (`tests/flux_views_tests/seam.rs`).
- The views know no shell: they ask for a frame through `Frames`.
- A pane's size in cells is said in one place, `MainArea::pane_sizes`,
  which the engine sizes shells by.
- A rail takes the same room from the panes however far it is open, so
  no shell is told a size as it slides.
- The input box grows to ten rows, or half its pane, at most (Matt,
  2026-12-22).
- The plus that opens a tab is at the left in every form of the sidebar
  (Matt, 2026-12-23).
- A menu marks one row, the one chosen. The pointer marks none of its
  own: the engine chooses the row it moves onto (Matt, 2026-12-28).
- `Debug` prints nothing that was typed.
