use std::fmt::{self, Debug, Formatter};

use flux_input::Composing;

use super::Holds;

// What an input method is putting together in a line, as the line
// shows it: split where its marked part is when it comes, so nothing
// later cuts it. None of it is the line's text until it is
// composed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Composition(Option<Parts>);

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Parts {
    pub(crate) before: String,
    // Empty where the input method marks only its caret, or nothing.
    pub(crate) marked: String,
    pub(crate) after: String,
    // Whether the input method has a caret, after `marked`: it has
    // none while it marks a part, and may say it shows none.
    pub(crate) caret: bool,
}

// As what is typed, it is not printed.
impl Debug for Parts {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl Composition {
    pub(super) const fn none() -> Self {
        Self(None)
    }

    pub(super) const fn parts(&self) -> Option<&Parts> {
        self.0.as_ref()
    }

    // With no text it ends. True when what is shown changed.
    pub(super) fn set(&mut self, composing: &Composing) -> bool {
        let next = Parts::of(composing);
        let changed = self.0 != next;
        self.0 = next;
        changed
    }

    // Nothing of it is kept. True when there was any.
    pub(super) fn end(&mut self) -> bool {
        self.0.take().is_some()
    }
}

impl Parts {
    fn of(composing: &Composing) -> Option<Self> {
        let Composing { text, marked } = composing;
        let (before, marked, after, caret) = match marked {
            None => (text.as_str(), "", "", false),
            Some(range) => split(text, range.start, range.end).unwrap_or_else(|| {
                log::error!(
                    "an input method marked bytes {} to {} of {} bytes being composed, which is no run of whole characters; none is marked",
                    range.start,
                    range.end,
                    text.len()
                );
                (text.as_str(), "", "", false)
            }),
        };
        let parts = Self {
            before: Holds::OneLine.of(before),
            marked: Holds::OneLine.of(marked),
            after: Holds::OneLine.of(after),
            caret,
        };
        let any = !(parts.before.is_empty() && parts.marked.is_empty() && parts.after.is_empty());
        any.then_some(parts)
    }
}

fn split(text: &str, start: usize, end: usize) -> Option<(&str, &str, &str, bool)> {
    Some((
        text.get(..start)?,
        text.get(start..end)?,
        text.get(end..)?,
        start == end,
    ))
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use flux_input::Composing;
    use flux_testlog::logged;

    use super::{Composition, Parts};

    fn parts(text: &str, marked: Option<Range<usize>>) -> Option<Parts> {
        let mut composition = Composition::none();
        let _changed = composition.set(&Composing {
            text: text.to_owned(),
            marked,
        });
        composition.parts().cloned()
    }

    fn split(before: &str, marked: &str, after: &str, caret: bool) -> Parts {
        Parts {
            before: before.to_owned(),
            marked: marked.to_owned(),
            after: after.to_owned(),
            caret,
        }
    }

    #[test]
    fn an_empty_marked_part_is_the_input_methods_caret() {
        assert_eq!(parts("a b", Some(1..1)), Some(split("a", "", " b", true)));
        assert_eq!(parts("´", Some(2..2)), Some(split("´", "", "", true)));
    }

    #[test]
    fn a_marked_part_is_split_out_and_there_is_no_caret() {
        assert_eq!(
            parts("にほんご", Some(6..12)),
            Some(split("にほ", "んご", "", false))
        );
    }

    #[test]
    fn with_no_marked_part_it_is_whole_and_has_no_caret() {
        assert_eq!(parts("ab", None), Some(split("ab", "", "", false)));
    }

    #[test]
    fn a_marked_part_that_cuts_a_character_is_logged_and_none_is_marked() {
        let backwards = Range { start: 2, end: 0 };
        for bad in [1..1, 0..1, 2..9, backwards] {
            let (made, lines) = logged(|| parts("´e", Some(bad.clone())));
            assert_eq!(made, Some(split("´e", "", "", false)), "{bad:?}");
            assert_eq!(lines.len(), 1, "{bad:?}: {lines:?}");
            assert!(
                !lines.iter().any(|(_, line)| line.contains('´')),
                "the text is not logged"
            );
        }
    }

    #[test]
    fn what_one_line_cannot_hold_is_left_out_of_each_part() {
        assert_eq!(
            parts("a\nb\u{2028}c", Some(2..3)),
            Some(split("a", "b", "c", false))
        );
        assert_eq!(parts("\n", Some(1..1)), None);
    }

    #[test]
    fn setting_says_whether_what_is_shown_changed_and_ending_whether_there_was_any() {
        let accent = Composing {
            text: "´".to_owned(),
            marked: Some(2..2),
        };
        let mut composition = Composition::none();
        assert!(!composition.end());
        assert!(!composition.set(&Composing::ended()));
        assert!(composition.set(&accent));
        assert!(!composition.set(&accent), "the same again");
        assert!(composition.set(&Composing::ended()));
        assert!(composition.set(&accent));
        assert!(composition.end());
        assert_eq!(composition.parts(), None);
    }
}
