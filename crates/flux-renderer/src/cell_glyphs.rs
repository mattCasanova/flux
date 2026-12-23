use std::collections::HashMap;
use std::sync::Arc;

use flux_drawlist::CellText;
use flux_font::{Face, Font, Slant, Weight};
use flux_math::Scale;

use crate::glyphs::Glyph;

// What a cell's text is shaped in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub(crate) font: Font,
    pub(crate) scale: Scale,
}

// The size and the scale as their bits, so two are the same only
// when nothing differs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    face: Face,
    size: u32,
    weight: Weight,
    slant: Slant,
    scale: u32,
    text: CellText,
}

impl Key {
    fn new(look: Look, text: &CellText) -> Self {
        Self {
            face: look.font.face,
            size: look.font.size.to_bits(),
            weight: look.font.weight,
            slant: look.font.slant,
            scale: look.scale.0.to_bits(),
            text: text.clone(),
        }
    }
}

// The glyphs of each cell drawn so far, placed from its cell's top
// left: a character, or a cluster as the old Flux's `joined` kept it,
// is shaped the first time it is met in a look and never again. A
// frame of a full screen is a lookup a cell, and no shaping. Each
// list is shared, so handing one out copies no glyph and holds no
// borrow of whoever shapes the next.
#[derive(Debug, Default)]
pub(crate) struct CellGlyphs {
    kept: HashMap<Key, Arc<[Glyph]>>,
}

impl CellGlyphs {
    pub(crate) fn get(&self, look: Look, text: &CellText) -> Option<Arc<[Glyph]>> {
        self.kept.get(&Key::new(look, text)).map(Arc::clone)
    }

    pub(crate) fn keep(&mut self, look: Look, text: &CellText, glyphs: Vec<Glyph>) -> Arc<[Glyph]> {
        let glyphs: Arc<[Glyph]> = glyphs.into();
        self.kept.insert(Key::new(look, text), Arc::clone(&glyphs));
        glyphs
    }

    pub(crate) fn clear(&mut self) {
        self.kept.clear();
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use flux_drawlist::CellText;
    use flux_font::{Face, Font, Slant, Weight};
    use flux_math::Scale;

    use super::{CellGlyphs, Look};
    use crate::atlas::Uv;
    use crate::glyphs::Glyph;

    const REGULAR: Look = Look {
        font: Font {
            face: Face::Mono,
            size: 14.0,
            weight: Weight::Regular,
            slant: Slant::Upright,
        },
        scale: Scale(1.0),
    };

    const fn glyph(width: u32) -> Glyph {
        Glyph {
            x: 0,
            y: 0,
            width,
            height: 1,
            uv: Uv {
                left: 0.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            },
            own_colors: false,
        }
    }

    fn widths(kept: &CellGlyphs, look: Look, text: &CellText) -> Option<Vec<u32>> {
        let glyphs = kept.get(look, text)?;
        Some(glyphs.iter().map(|glyph| glyph.width).collect())
    }

    #[test]
    fn a_character_and_a_cluster_are_each_found_once_kept() {
        let mut kept = CellGlyphs::default();
        let letter = CellText::from('é');
        let accented = CellText::from("e\u{301}");
        assert_eq!(widths(&kept, REGULAR, &letter), None);
        let handed = kept.keep(REGULAR, &letter, vec![glyph(7)]);
        assert_eq!(handed.len(), 1);
        let _two = kept.keep(REGULAR, &accented, vec![glyph(7), glyph(3)]);
        assert_eq!(widths(&kept, REGULAR, &letter), Some(vec![7]));
        assert_eq!(widths(&kept, REGULAR, &accented), Some(vec![7, 3]));
    }

    #[test]
    fn another_weight_slant_size_or_scale_is_kept_apart() {
        let mut kept = CellGlyphs::default();
        let font = REGULAR.font;
        let looks = [
            REGULAR,
            Look {
                font: Font {
                    weight: Weight::Bold,
                    ..font
                },
                ..REGULAR
            },
            Look {
                font: Font {
                    slant: Slant::Italic,
                    ..font
                },
                ..REGULAR
            },
            Look {
                font: Font { size: 15.0, ..font },
                ..REGULAR
            },
            Look {
                scale: Scale(2.0),
                ..REGULAR
            },
        ];
        let letter = CellText::from('M');
        for (width, look) in (1_u32..).zip(looks) {
            assert_eq!(widths(&kept, look, &letter), None, "{look:?}");
            let _kept = kept.keep(look, &letter, vec![glyph(width)]);
        }
        for (width, look) in (1_u32..).zip(looks) {
            assert_eq!(widths(&kept, look, &letter), Some(vec![width]), "{look:?}");
        }
    }

    #[test]
    fn cleared_it_holds_nothing() {
        let mut kept = CellGlyphs::default();
        let letter = CellText::from('M');
        let _kept = kept.keep(REGULAR, &letter, vec![glyph(1)]);
        kept.clear();
        assert!(kept.is_empty());
        assert_eq!(widths(&kept, REGULAR, &letter), None);
    }
}
