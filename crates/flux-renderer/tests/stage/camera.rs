//! The camera: takes the pictures of one stage into a folder.

use std::path::PathBuf;

use super::{Stage, distinct};
use flux_renderer::{GlyphStyle, Renderer, TerminalFont};
use flux_types::ResolvedTheme;

/// Takes the pictures of one stage into a folder, and keeps the name
/// of each.
pub(crate) struct Camera {
    pub(crate) dir: PathBuf,
    pub(crate) stage: Stage,
    pub(crate) taken: Vec<String>,
}

impl Camera {
    /// A new renderer for this stage, its text in `style` where a
    /// cell asks for none.
    pub(crate) fn renderer(&self, style: GlyphStyle) -> Renderer {
        self.renderer_in("Menlo", style)
    }

    /// As [`Self::renderer`], asked for the terminal font `family`.
    pub(crate) fn renderer_in(&self, family: &str, style: GlyphStyle) -> Renderer {
        self.renderer_with(family, 1.2, style)
    }

    /// As [`Self::renderer_in`], its lines `line_height` times the
    /// text's size.
    pub(crate) fn renderer_with(
        &self,
        family: &str,
        line_height: f32,
        style: GlyphStyle,
    ) -> Renderer {
        let stage = self.stage;
        let font = TerminalFont {
            family,
            size: stage.font,
            line_height,
        };
        let mut renderer = Renderer::new_headless(stage.width, stage.height, font, style)
            .expect("scenes need a GPU: no headless renderer could be built");
        let mut theme = ResolvedTheme::default();
        if stage.distinct {
            theme.ui = distinct(theme.ui);
        }
        renderer.set_clear_color(theme.background);
        renderer.set_ui_theme(theme.ui);
        renderer.set_ui_scale(stage.ui);
        renderer.set_content_top(stage.top());
        renderer.set_padding(stage.px(8.0), stage.px(8.0));
        renderer
    }

    /// Write what `renderer` shows now as `<name>@<stage>.png`.
    pub(crate) fn snap(&mut self, name: &str, renderer: &Renderer) {
        let frame = renderer.capture().unwrap();
        let path = self.dir.join(format!("{name}@{}.png", self.stage.name));
        frame.write_png(&path).unwrap();
        self.taken.push(name.to_string());
    }

    /// Draw one scene on a new renderer and write it.
    pub(crate) fn shot(&mut self, name: &str, draw: impl FnOnce(&mut Renderer, Stage)) {
        self.shot_in(name, GlyphStyle::Regular, draw);
    }

    /// As [`Self::shot`], with the terminal's text in `style` where a
    /// cell asks for none.
    pub(crate) fn shot_in(
        &mut self,
        name: &str,
        style: GlyphStyle,
        draw: impl FnOnce(&mut Renderer, Stage),
    ) {
        let mut renderer = self.renderer(style);
        draw(&mut renderer, self.stage);
        self.snap(name, &renderer);
    }
}
