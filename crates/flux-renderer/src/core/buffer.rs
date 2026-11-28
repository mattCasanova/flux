//! Instance buffer management for the renderer.
//!
//! Owns the rule that "output + input + (future) selection + popup
//! instances get concatenated into one GPU buffer and drawn in one
//! call". Also owns the `color_matches` helper used by `set_grid`
//! to decide whether a cell's bg rect needs to be emitted at all.
//!
//! The `rebuild_combined_buffer` method lives here as an `impl Renderer`
//! block — same pattern every sibling module uses (see Phase -1 D1).

use super::types::CellInstance;
use crate::renderer::Renderer;
use flux_types::Color;

/// Starting capacity for the instance buffer. Enough for a 200×60 grid
/// without reallocating. Grows on demand in `rebuild_combined_buffer`.
pub(crate) const INITIAL_MAX_CELLS: usize = 200 * 60;

/// Approximate color equality — used to skip painting cell backgrounds that
/// match the window clear color, since those are already filled by the
/// render pass' clear step.
pub(crate) fn color_matches(a: Color, b: Color) -> bool {
    const EPS: f32 = 1.0 / 512.0;
    (a.r - b.r).abs() < EPS
        && (a.g - b.g).abs() < EPS
        && (a.b - b.b).abs() < EPS
        && (a.a - b.a).abs() < EPS
}

impl Renderer {
    /// Rebuild the combined instance buffer from the persistent
    /// output / selection / input / popup vecs.
    ///
    /// Paint order: **output → selection → scrollbar → input → popup**. This is
    /// the draw order inside a single `draw(0..4, 0..instance_count)`
    /// call, which means later slices render on top of earlier ones.
    /// The selection tint composites over the grid but under the
    /// input chrome; popups (autocomplete from F7, search overlay
    /// from F14) must be visible over everything, so they sit last.
    ///
    /// Grows the GPU buffer if the combined size exceeds current
    /// capacity.
    pub(crate) fn rebuild_combined_buffer(&mut self) {
        // Paint order: panes → selection → scrollbars → frames → input
        // → tabs → titlebar → popup → notice → overlay.
        let mut slices: Vec<&Vec<CellInstance>> = Vec::new();
        let mut pane_ids: Vec<&u64> = self.pane_instances.keys().collect();
        pane_ids.sort();
        for id in &pane_ids {
            slices.push(&self.pane_instances[id]);
        }
        slices.push(&self.selection_instances);
        for id in &pane_ids {
            if let Some(bar) = self.pane_scrollbars.get(id) {
                slices.push(bar);
            }
        }
        slices.push(&self.frame_instances);
        slices.push(&self.input_instances);
        slices.push(&self.tab_instances);
        slices.push(&self.titlebar_instances);
        slices.push(&self.popup_instances);
        slices.push(&self.notice_instances);
        slices.push(&self.overlay_instances);

        let total: usize = slices.iter().map(|s| s.len()).sum();
        if total == 0 {
            self.instance_count = 0;
            return;
        }

        if total > self.instance_capacity {
            self.instance_capacity = total * 2;
            self.instance_buffer =
                super::resources::create_instance_buffer(&self.gpu.device, self.instance_capacity);
            log::info!("Grew instance buffer to {} cells", self.instance_capacity);
        }

        let mut offset: u64 = 0;
        for slice in slices {
            if !slice.is_empty() {
                self.gpu.queue.write_buffer(
                    &self.instance_buffer,
                    offset,
                    bytemuck::cast_slice(slice),
                );
                offset += (slice.len() * std::mem::size_of::<CellInstance>()) as u64;
            }
        }

        self.instance_count = total as u32;
    }
}
