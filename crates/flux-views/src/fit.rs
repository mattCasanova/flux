use std::iter;

use flux_font::{Font, Measure};

use crate::constants::CUT_MARK;

// The longest start of `text` that fits `room`.
pub(crate) fn head<'a>(text: &'a str, font: Font, room: f32, measure: &dyn Measure) -> &'a str {
    starts(text)
        .find(|start| measure.width(start, font) <= room)
        .unwrap_or_default()
}

// The longest end of `text` that fits `room`.
pub(crate) fn tail<'a>(text: &'a str, font: Font, room: f32, measure: &dyn Measure) -> &'a str {
    text.char_indices()
        .filter_map(|(start, _)| text.get(start..))
        .find(|end| measure.width(end, font) <= room)
        .unwrap_or_default()
}

// `text` whole where it fits `room`; else its longest start that
// fits with the mark after it; else none. Each try is measured with
// its mark: shaped text is not as wide as its parts added up.
pub(crate) fn cut(text: &str, font: Font, room: f32, measure: &dyn Measure) -> Option<String> {
    if measure.width(text, font) <= room {
        return Some(text.to_owned());
    }
    starts(text)
        .map(|start| format!("{}{CUT_MARK}", start.trim_end()))
        .find(|cut| measure.width(cut, font) <= room)
}

// Every start of `text`, the longest first: all of it down to none.
fn starts(text: &str) -> impl Iterator<Item = &str> {
    let shorter = text
        .char_indices()
        .rev()
        .filter_map(|(end, _)| text.get(..end));
    iter::once(text).chain(shorter)
}

#[cfg(test)]
mod tests {
    use flux_font::{Face, Font, Weight};

    use super::{cut, head, tail};
    use crate::constants::TEXT_SIZE;
    use crate::view::tests::HalfItsSize;

    // Each character is 6.5 wide.
    const FONT: Font = Font {
        face: Face::Ui,
        size: TEXT_SIZE,
        weight: Weight::Regular,
    };

    #[test]
    fn a_start_or_an_end_never_splits_a_character_of_several_bytes() {
        assert_eq!(tail("日本語", FONT, 13.0, &HalfItsSize), "本語");
        assert_eq!(head("日本語", FONT, 13.0, &HalfItsSize), "日本");
        assert_eq!(tail("日本語", FONT, 0.0, &HalfItsSize), "");
        assert_eq!(head("日本語", FONT, 0.0, &HalfItsSize), "");
        assert_eq!(tail("日本語", FONT, 100.0, &HalfItsSize), "日本語");
        assert_eq!(head("日本語", FONT, 100.0, &HalfItsSize), "日本語");
    }

    #[test]
    fn a_cut_leaves_no_space_before_its_mark_and_splits_no_character() {
        let cut = |text, room| cut(text, FONT, room, &HalfItsSize);
        assert_eq!(cut("abcdef ghij", 52.0).as_deref(), Some("abcdef…"));
        assert_eq!(cut("añoñoñoño", 26.0).as_deref(), Some("año…"));
        assert_eq!(cut("fits", 26.0).as_deref(), Some("fits"));
        assert_eq!(cut("abcdef", 6.5).as_deref(), Some("…"));
        assert_eq!(cut("abcdef", 6.0), None, "no room for the mark");
    }
}
