use std::collections::HashMap;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

use crate::atlas::{Atlas, Uv};
use flux_drawlist::Icon;
use flux_math::num::f32_from_u32;

const fn svg(icon: Icon) -> &'static str {
    match icon {
        Icon::ChevronDown => include_str!("../lucide/chevron-down.svg"),
        Icon::ChevronRight => include_str!("../lucide/chevron-right.svg"),
        Icon::EllipsisVertical => include_str!("../lucide/ellipsis-vertical.svg"),
        Icon::File => include_str!("../lucide/file.svg"),
        Icon::Folder => include_str!("../lucide/folder.svg"),
        Icon::FolderFilled => include_str!("../lucide/folder-filled.svg"),
        Icon::GitBranch => include_str!("../lucide/git-branch.svg"),
        Icon::Palette => include_str!("../lucide/palette.svg"),
        Icon::PanelBottom => include_str!("../lucide/panel-bottom.svg"),
        Icon::PanelLeft => include_str!("../lucide/panel-left.svg"),
        Icon::Plus => include_str!("../lucide/plus.svg"),
        Icon::Search => include_str!("../lucide/search.svg"),
        Icon::Settings => include_str!("../lucide/settings.svg"),
        Icon::SquareTerminal => include_str!("../lucide/square-terminal.svg"),
        Icon::X => include_str!("../lucide/x.svg"),
    }
}

// Each icon at each size it has been drawn at, kept in the atlas.
#[derive(Debug, Default)]
pub(crate) struct Icons {
    // None: nothing to draw, or no room in the atlas.
    regions: HashMap<(Icon, u32), Option<Uv>>,
}

impl Icons {
    pub(crate) fn get(
        &mut self,
        atlas: &mut Atlas,
        queue: &wgpu::Queue,
        icon: Icon,
        side: u32,
    ) -> Option<Uv> {
        *self.regions.entry((icon, side)).or_insert_with(|| {
            let pixels = rasterize(icon, side)?;
            atlas.add(queue, side, side, &pixels)
        })
    }
}

// As the atlas keeps a glyph: white, with the icon's coverage as alpha,
// so it takes the color it is drawn in. Lucide draws in currentColor,
// which is black here: only the alpha is kept.
fn rasterize(icon: Icon, side: u32) -> Option<Vec<u8>> {
    let mut pixmap = Pixmap::new(side, side)?;
    let tree = match Tree::from_str(svg(icon), &Options::default(), &Resolvers::default()) {
        Ok(tree) => tree,
        Err(error) => {
            log::error!("the {icon:?} icon's SVG does not parse ({error}): it will be blank");
            return None;
        }
    };
    let drawn = tree.size();
    let wanted = f32_from_u32(side);
    let scale = Transform::from_scale(wanted / drawn.width(), wanted / drawn.height());
    resvg::render(&tree, scale, &mut pixmap.as_mut());
    Some(
        pixmap
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[_, _, _, alpha]| [u8::MAX, u8::MAX, u8::MAX, alpha])
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use flux_drawlist::Icon;

    use super::rasterize;

    const EVERY: [Icon; 15] = [
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::EllipsisVertical,
        Icon::X,
        Icon::Palette,
        Icon::PanelBottom,
        Icon::PanelLeft,
        Icon::Plus,
        Icon::Search,
        Icon::File,
        Icon::Folder,
        Icon::FolderFilled,
        Icon::GitBranch,
        Icon::Settings,
        Icon::SquareTerminal,
    ];

    fn coverage(pixels: &[u8], side: usize, x: usize, y: usize) -> u8 {
        pixels
            .get((y * side + x) * 4 + 3)
            .copied()
            .unwrap_or_default()
    }

    #[test]
    fn every_icon_draws_white_with_some_of_it_covered() {
        for icon in EVERY {
            let pixels = rasterize(icon, 32).unwrap_or_default();
            assert_eq!(pixels.len(), 32 * 32 * 4, "{icon:?}");
            let (chunks, _) = pixels.as_chunks::<4>();
            assert!(chunks.iter().all(|pixel| pixel[..3] == [255, 255, 255]));
            let covered = chunks.iter().filter(|pixel| pixel[3] > 128).count();
            assert!(covered > 50, "{icon:?} covers {covered} pixels");
        }
    }

    // Lucide's panel-left: a box from 3 to 21 of 24, with a line down
    // it at 9. At 24 pixels each unit is a pixel.
    #[test]
    fn panel_left_is_a_box_with_a_line_down_its_left_part() {
        let pixels = rasterize(Icon::PanelLeft, 24).unwrap_or_default();
        let at = |x, y| coverage(&pixels, 24, x, y);
        assert!(at(12, 3) > 128, "the top edge");
        assert!(at(12, 20) > 128, "the bottom edge");
        assert!(at(9, 12) > 128, "the line down");
        assert_eq!(at(15, 12), 0, "inside the box, right of the line");
        assert_eq!(at(0, 0), 0, "outside the box");
    }

    // Lucide's folder is from 2 to 22 across and 3 to 20 down.
    #[test]
    fn a_filled_folder_is_covered_inside_where_a_folder_is_not() {
        let covered = |icon| {
            let pixels = rasterize(icon, 24).unwrap_or_default();
            coverage(&pixels, 24, 12, 13)
        };
        assert_eq!(covered(Icon::Folder), 0);
        assert_eq!(covered(Icon::FolderFilled), u8::MAX);
    }

    #[test]
    fn an_icon_with_no_size_draws_nothing() {
        assert_eq!(rasterize(Icon::PanelLeft, 0), None);
    }
}
