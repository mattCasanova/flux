//! Instance buffer management for the renderer.
//!
//! Owns the rule that every element's instance list is concatenated
//! into one GPU buffer and drawn in one call. Also owns the
//! `color_matches` helper `set_pane_grid` uses to decide whether a
//! cell's background rect needs to be emitted at all.
//!
//! The `rebuild_combined_buffer` method lives here as an `impl Renderer`
//! block — same pattern every sibling module uses (see Phase -1 D1).

use super::types::CellInstance;
use crate::renderer::Renderer;
use flux_types::{Color, num};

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
    /// Rebuild the combined instance buffer from the per-element
    /// instance lists.
    ///
    /// Everything is one `draw(0..4, 0..instance_count)` call, so the
    /// order of the lists IS the paint order: later lists draw over
    /// earlier ones. Selection and search tints are not a list of
    /// their own — they are baked into each pane's cells.
    ///
    /// Grows the GPU buffer if the combined size exceeds current
    /// capacity.
    pub(crate) fn rebuild_combined_buffer(&mut self) {
        self.upload_lists(false);
    }

    /// As [`Self::rebuild_combined_buffer`], for when only the sidebar
    /// has changed: the lists painted before it (every pane's cells,
    /// the bulk of the buffer) are on the GPU as they are, and are not
    /// sent again. A working tab's bar is redrawn many times a second;
    /// this is what a frame of it costs.
    pub(crate) fn rebuild_from_sidebar(&mut self) {
        self.upload_lists(true);
    }

    fn upload_lists(&mut self, from_sidebar: bool) {
        // Paint order: panes → scrollbars → frames → input → page
        // → popup → history → sidebar → titlebar → card → notice →
        // overlay. (The
        // popup — find bar, completions — belongs to a pane, and a
        // rail that is open lies over the panes.)
        let mut slices: Vec<&Vec<CellInstance>> = Vec::new();
        let mut pane_ids: Vec<&u64> = self.pane_instances.keys().collect();
        pane_ids.sort();
        for id in &pane_ids {
            slices.push(&self.pane_instances[id]);
        }
        for id in &pane_ids {
            if let Some(bar) = self.pane_scrollbars.get(id) {
                slices.push(bar);
            }
        }
        slices.push(&self.frame_instances);
        slices.push(&self.input_instances);
        slices.push(&self.page_instances);
        slices.push(&self.popup_instances);
        slices.push(&self.history_instances);
        slices.push(&self.sidebar_instances);
        slices.push(&self.titlebar_instances);
        slices.push(&self.card_instances);
        slices.push(&self.notice_instances);
        slices.push(&self.overlay_instances);

        let before_sidebar: usize = slices
            .iter()
            .take_while(|list| !std::ptr::eq(**list, &raw const self.sidebar_instances))
            .map(|list| list.len())
            .sum();
        let total: usize = slices.iter().map(|s| s.len()).sum();
        if total == 0 {
            self.instance_count = 0;
            self.sent_before_sidebar = 0;
            return;
        }
        // Lists before the sidebar's keep their place only if the
        // buffer is the one they were written to.
        let mut skip = if from_sidebar && total <= self.instance_capacity && !self.lists_unsent {
            let before = slices
                .iter()
                .position(|list| std::ptr::eq(*list, &raw const self.sidebar_instances))
                .expect("the sidebar's list is always among the lists");
            // What is painted before the sidebar must be what was
            // last sent. Whoever changes one of those lists sends
            // everything (or sets `lists_unsent`); a change in their
            // total size here means someone did not.
            let cells: usize = slices[..before].iter().map(|list| list.len()).sum();
            debug_assert_eq!(
                cells, self.sent_before_sidebar,
                "a list painted before the sidebar changed without being sent"
            );
            before
        } else {
            0
        };

        if total > self.instance_capacity {
            self.instance_capacity = total * 2;
            self.instance_buffer =
                super::resources::create_instance_buffer(&self.gpu.device, self.instance_capacity);
            log::info!("Grew instance buffer to {} cells", self.instance_capacity);
        }

        let mut offset: u64 = 0;
        for slice in slices {
            if !slice.is_empty() {
                if skip == 0 {
                    self.gpu.queue.write_buffer(
                        &self.instance_buffer,
                        offset,
                        bytemuck::cast_slice(slice),
                    );
                }
                offset += (slice.len() * size_of::<CellInstance>()) as u64;
            }
            skip = skip.saturating_sub(1);
        }

        self.instance_count = num::u32_from_usize(total);
        self.lists_unsent = false;
        self.sent_before_sidebar = before_sidebar;
    }
}
