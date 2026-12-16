//! The notice: one line in a pill near the top of the content, for
//! a close confirmation or a word about something that just happened.

use crate::atlas::{UiWeight, ui_line_height};
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, Shadow, measure};
use flux_types::{Color, Rect};

/// How a notice reads: something to act on, or something to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeTone {
    /// Asks for care: a close that needs a second press, a failure.
    Warning,
    /// States a fact: the pane is zoomed, a file is opening.
    Info,
}

impl Renderer {
    /// Where notices go: a strip `width` pixels wide starting `x`
    /// pixels from the window's left edge (the window less the
    /// sidebar). Takes effect at the next [`Self::set_notice`].
    pub const fn set_notice_area(&mut self, x: f32, width: f32) {
        self.notice_area = (x, width);
    }

    /// Show a one-line notice centered near the top of the content area
    /// (close confirmations and the like). Own instance list, so it can
    /// coexist with the search bar / autocomplete.
    pub fn set_notice(&mut self, text: &str, tone: NoticeTone) {
        let (area_x, area_w) = self.notice_area;
        let content_top = self.content_top;
        let mut instances = std::mem::take(&mut self.notice_instances);
        instances.clear();
        self.notice_text = Some(text.to_string());

        let ui = self.ui.clone();
        let mut canvas = Canvas::new(
            &mut self.atlas,
            &self.gpu.queue,
            self.ui_scale,
            &ui,
            &mut instances,
        );
        let size = canvas.pt(measure::LABEL_PT);
        let pad_x = canvas.px(measure::NOTICE_PAD);
        let height = canvas.px(measure::NOTICE_HEIGHT);
        let margin = canvas.px(measure::NOTICE_MARGIN);
        let top_y = (content_top + margin).round();

        // A notice too long for its strip is cut with a mark, not run
        // off the window's edge.
        let room = (area_w - (pad_x + margin) * 2.0).max(0.0);
        let line = canvas.text(text, size, UiWeight::Regular, room);
        let width = (line.width + pad_x * 2.0).round();
        // Centered in its strip.
        let left_x = (area_x + ((area_w - width) * 0.5).max(0.0)).round();
        let (bg, fg) = match tone {
            NoticeTone::Warning => (ui.notice_bg, ui.notice_text),
            NoticeTone::Info => (ui.popup_selected_bg, ui.popup_selected_text),
        };
        let pill = Rect::new(left_x, top_y, width, height);
        let radius = canvas.pt(measure::RADIUS);
        let shadow = Shadow {
            blur: canvas.pt(measure::NOTICE_SHADOW_BLUR),
            right: 0.0,
            down: canvas.pt(measure::NOTICE_SHADOW_DROP),
            color: Color::new(0.0, 0.0, 0.0, measure::NOTICE_SHADOW_ALPHA),
        };
        canvas.shadow(pill, radius, shadow);
        canvas.rounded(pill, radius, bg);
        canvas.draw(
            &line,
            left_x + pad_x,
            top_y + ((height - ui_line_height(size)) * 0.5).round(),
            fg,
        );
        self.notice_left = Some(left_x);
        self.notice_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// The left edge of the notice on screen, in pixels, if any.
    pub const fn notice_left(&self) -> Option<f32> {
        self.notice_left
    }

    /// The strip notices are centered in: left edge and width.
    pub const fn notice_area(&self) -> (f32, f32) {
        self.notice_area
    }

    /// The notice on screen, if any.
    pub fn notice(&self) -> Option<&str> {
        self.notice_text.as_deref()
    }

    /// Take the notice down, if one is up.
    pub fn hide_notice(&mut self) {
        self.notice_text = None;
        self.notice_left = None;
        if !self.notice_instances.is_empty() {
            self.notice_instances.clear();
            self.rebuild_combined_buffer();
        }
    }
}
