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

// A folder's path whole where it fits `room`; else as many of its last
// names as fit after the mark, as those say more than its first; else as
// much of the end of its last.
pub(crate) fn cut_path(path: &str, font: Font, room: f32, measure: &dyn Measure) -> Option<String> {
    if measure.width(path, font) <= room {
        return Some(path.to_owned());
    }
    let ends = || path.char_indices().skip(1);
    let names = ends().filter(|(_, character)| *character == '/');
    names
        .chain(ends())
        .filter_map(|(start, _)| path.get(start..))
        .map(|end| format!("{CUT_MARK}{end}"))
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
    use flux_font::{Font, Weight};
    use flux_testscene::HalfItsSize;

    use super::{cut, cut_path, head, tail};
    use crate::constants::TEXT_SIZE;

    // Each character is 6.5 wide.
    const FONT: Font = Font::ui(TEXT_SIZE, Weight::Regular);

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
    fn a_path_keeps_its_last_names_whole_after_the_mark_or_the_end_of_its_last() {
        let cut = |text, room| cut_path(text, FONT, room, &HalfItsSize);
        assert_eq!(cut("~/src/flux", 65.0).as_deref(), Some("~/src/flux"));
        assert_eq!(cut("~/src/flux", 52.0).as_deref(), Some("…/flux"));
        assert_eq!(cut("~/src/flux", 32.5).as_deref(), Some("…flux"));
        assert_eq!(cut("~/src/flux", 19.5).as_deref(), Some("…ux"));
        assert_eq!(cut("日本語", 13.0).as_deref(), Some("…語"));
        assert_eq!(cut("abcdef", 6.5), None, "the mark alone says nothing");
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
