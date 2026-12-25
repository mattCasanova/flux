# flux-renderer

Drawing with the GPU.

- No type of wgpu, cosmic-text or resvg is public, and it does not
  depend on `flux-window`.
- A frame is one instanced draw call, in the list's order. A clip is
  each quad's own, cut in the shader.
- The terminal's cell is whole pixels. A grid's corner goes on a whole
  pixel once, and each cell is whole cells from it: rounding each cell
  alone puts rows a pixel off at a scale of 1.5.
- `cell_pixels` is the cell that is drawn, so a PTY is told the truth
  (`tests/capture/cell_pixels.rs`, at scales 1, 1.5 and 2).
- How thick a line is, is the fill's to say, in points. The renderer
  only makes it whole pixels.
- All text in the terminal's face stands on one baseline, whatever font
  a character comes from (`Glyphs::mono_baseline`).
- Block elements and box lines are drawn by rule (`ruled.rs`), not by
  the font, so they meet at every size.
- `metal.rs` holds the one `unsafe` block in Flux (Matt's yes,
  2026-12-20).
- A fill over a `█` in its own color is not seen: a selection or a
  cursor there needs the text's color tinted, as the old Flux did
  (`ruled_ink`).
