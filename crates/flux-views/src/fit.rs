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
// fits with the mark after it, down to the mark alone; else none. Each
// try is measured with its mark: shaped text is not as wide as its parts
// added up.
pub(crate) fn cut(text: &str, font: Font, room: f32, measure: &dyn Measure) -> Option<String> {
    cut_between(text, ["", ""], font, room, measure).or_else(|| {
        let mark = CUT_MARK.to_string();
        (measure.width(&mark, font) <= room).then_some(mark)
    })
}

// A folder's path whole where it fits `room`; else as many of its last
// names as fit after the mark, as those say more than its first; else as
// much of the end of its last. A path may be long, so the place to cut it
// is halved to, as `cut_between`'s is.
pub(crate) fn cut_path(path: &str, font: Font, room: f32, measure: &dyn Measure) -> Option<String> {
    if measure.width(path, font) <= room {
        return Some(path.to_owned());
    }
    let cut_at = |start: usize| path.get(start..).map(|end| format!("{CUT_MARK}{end}"));
    let too_wide =
        |start: &usize| cut_at(*start).is_some_and(|cut| measure.width(&cut, font) > room);
    let longest_of = |starts: Vec<usize>| {
        let first = starts.partition_point(too_wide);
        starts.get(first).and_then(|start| cut_at(*start))
    };
    let ends = || path.char_indices().skip(1);
    let names = ends().filter(|(_, character)| *character == '/');
    longest_of(names.map(|(start, _)| start).collect())
        .or_else(|| longest_of(ends().map(|(start, _)| start).collect()))
}

// The least of a path that says its last name whole, as `cut_path` cuts
// it.
pub(crate) fn last_name(path: &str) -> String {
    match path.rfind('/').and_then(|start| path.get(start..)) {
        Some(end) if end.len() < path.len() => format!("{CUT_MARK}{end}"),
        _ => path.to_owned(),
    }
}

// `text` with what stands `before` and `after` it, whole where it fits
// `room`; else its longest start that does, and the mark, between the
// two; else none, as the mark alone says nothing. The text may be as long
// as whoever made it liked, so it is halved to the place to cut it, and
// not tried at each: a longer start is taken to be no narrower.
pub(crate) fn cut_between(
    text: &str,
    [before, after]: [&str; 2],
    font: Font,
    room: f32,
    measure: &dyn Measure,
) -> Option<String> {
    let fits = |said: &String| measure.width(said, font) <= room;
    let whole = format!("{before}{text}{after}");
    if fits(&whole) {
        return Some(whole);
    }
    let ends: Vec<usize> = text.char_indices().skip(1).map(|(end, _)| end).collect();
    let cut_at = |end: usize| {
        let start = text.get(..end)?.trim_end();
        Some(format!("{before}{start}{CUT_MARK}{after}"))
    };
    let count = ends.partition_point(|end| cut_at(*end).is_some_and(|cut| fits(&cut)));
    let last = count.checked_sub(1).and_then(|last| ends.get(last))?;
    cut_at(*last)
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
    use std::cell::Cell;

    use flux_font::{CellSize, Font, Measure, Weight};
    use flux_testscene::HalfItsSize;

    use super::{cut, cut_between, cut_path, head, last_name, tail};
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
    fn the_least_of_a_path_is_its_last_name_after_the_mark_where_there_is_more() {
        for (path, least) in [
            ("~/src/flux", "\u{2026}/flux"),
            ("~/a", "\u{2026}/a"),
            ("/a", "/a"),
            ("/", "/"),
            ("~", "~"),
        ] {
            assert_eq!(last_name(path), least);
        }
    }

    #[test]
    fn a_text_cut_between_two_others_loses_its_end_and_neither_of_them() {
        let cut = |text, room| cut_between(text, ["(", ")"], FONT, room, &HalfItsSize);
        assert_eq!(cut("main", 39.0).as_deref(), Some("(main)"));
        assert_eq!(cut("main", 38.0).as_deref(), Some("(ma\u{2026})"));
        assert_eq!(cut("main", 26.0).as_deref(), Some("(m\u{2026})"));
        assert_eq!(cut("main", 25.0), None);
        assert_eq!(cut("日本語", 26.0).as_deref(), Some("(日\u{2026})"));
        assert_eq!(cut("m", 19.0), None, "it has no shorter start");
        let long = "x".repeat(100_000);
        let kept = cut(&long, 65.0).expect("ten characters fit");
        assert_eq!(kept.chars().count(), 10);
    }

    #[derive(Debug, Default)]
    struct Counts(Cell<usize>);

    impl Measure for Counts {
        fn width(&self, content: &str, font: Font) -> f32 {
            self.0.update(|count| count + 1);
            HalfItsSize.width(content, font)
        }

        fn cell(&self, size: f32) -> CellSize {
            HalfItsSize.cell(size)
        }
    }

    #[test]
    fn a_long_name_is_cut_in_a_few_tries_and_not_in_one_a_character() {
        let counts = Counts::default();
        let kept = cut(&"x".repeat(255), FONT, 65.0, &counts).expect("ten characters fit");
        assert_eq!(kept.chars().count(), 10);
        assert!(counts.0.get() <= 10, "{}", counts.0.get());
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
