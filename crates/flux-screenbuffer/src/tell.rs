use std::collections::VecDeque;
use std::mem;

use crate::constants::{NAME_ANSWER_BEGINS, NAME_ANSWER_ENDS, TERM_PROGRAM, TERM_PROGRAM_VERSION};
use crate::finder::Found;
use crate::happened::{Happened, Screen, Title};
use crate::listener::TitleNow;

// What the library said by itself of a stretch of bytes.
pub(crate) struct Said {
    pub(crate) answers: Vec<Vec<u8>>,
    pub(crate) title: Option<TitleNow>,
}

// What is told of one stretch of bytes the screen has just been fed,
// which ends at the last byte of what was found: the answers the
// screen gave in it, then what was found, in the order it came. The
// screens are those in front `before` the stretch and `after` it.
pub(crate) fn tell(
    told: &mut VecDeque<Happened>,
    Said { answers, mut title }: Said,
    found: &mut Vec<Found>,
    before: Screen,
    after: Screen,
) {
    let asked = found.iter().any(|one| matches!(one, Found::MayAnswer));
    if !answers.is_empty() && !asked {
        log::warn!(
            "the screen gave {} answers at a byte the feed did not stop for: each is told with what comes next, and the screen may be past it",
            answers.len()
        );
    }
    told.extend(answers.into_iter().map(Happened::Replied));
    let mut switched = before != after;
    for one in found.drain(..) {
        match one {
            Found::Osc { payload, ended } => {
                told.push_back(Happened::Osc { payload, ended });
                told.extend(title.take().map(set));
            }
            Found::OscNotWhole(why) => {
                told.push_back(Happened::OscNotWhole(why));
                told.extend(title.take().map(set));
            }
            Found::Cleared(what) => told.push_back(Happened::Cleared(what)),
            Found::Batch(batch) => told.push_back(Happened::Batch(batch)),
            Found::ScreenAsked => {
                if mem::take(&mut switched) {
                    told.push_back(Happened::Switched(after));
                }
            }
            // A reset brings the main screen back in front first.
            Found::Reset => {
                if mem::take(&mut switched) {
                    told.push_back(Happened::Switched(after));
                }
                told.push_back(Happened::Reset);
            }
            Found::AskedItsName => told.push_back(Happened::Replied(its_name())),
            Found::MayAnswer | Found::MayPush(_) | Found::ErasedBelow(_) | Found::Up => {}
        }
    }
    // By no OSC, so by the one other thing that changes it.
    told.extend(title.map(|now| Happened::Titled(Title::PutBack(now.title))));
    if switched {
        log::error!(
            "the screens switched at a byte where nothing was found to ask it: {after:?} is told as in front all the same"
        );
        told.push_back(Happened::Switched(after));
    }
}

// In fixed words: nothing a program wrote goes back to it.
fn its_name() -> Vec<u8> {
    format!("{NAME_ANSWER_BEGINS}{TERM_PROGRAM} {TERM_PROGRAM_VERSION}{NAME_ANSWER_ENDS}")
        .into_bytes()
}

fn set(now: TitleNow) -> Happened {
    Happened::Titled(Title::Set(now.title))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use flux_testlog::logged;
    use log::Level;

    use super::{Said, tell};
    use crate::finder::Found;
    use crate::happened::{Cleared, Happened, Screen};

    fn told(
        answers: Vec<Vec<u8>>,
        mut found: Vec<Found>,
        before: Screen,
        after: Screen,
    ) -> Vec<Happened> {
        let mut told = VecDeque::new();
        let said = Said {
            answers,
            title: None,
        };
        tell(&mut told, said, &mut found, before, after);
        assert!(found.is_empty(), "what was found is used up");
        told.into()
    }

    #[test]
    fn an_answer_nothing_stopped_for_is_told_first_and_said_by_its_count_alone() {
        let (told, lines) = logged(|| {
            told(
                vec![b"\x1b[3;7R".to_vec()],
                vec![Found::Cleared(Cleared::Screen)],
                Screen::Main,
                Screen::Main,
            )
        });
        assert_eq!(
            told,
            [
                Happened::Replied(b"\x1b[3;7R".to_vec()),
                Happened::Cleared(Cleared::Screen)
            ]
        );
        assert_eq!(
            lines,
            [(
                Level::Warn,
                "the screen gave 1 answers at a byte the feed did not stop for: each is told with what comes next, and the screen may be past it"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn an_answer_that_was_stopped_for_is_told_and_nothing_is_said() {
        let (told, lines) = logged(|| {
            told(
                vec![b"\x1b[0n".to_vec()],
                vec![Found::MayAnswer],
                Screen::Main,
                Screen::Main,
            )
        });
        assert_eq!(told, [Happened::Replied(b"\x1b[0n".to_vec())]);
        assert_eq!(lines, []);
    }

    #[test]
    fn a_switch_nothing_asked_for_is_told_and_is_an_error_in_the_log() {
        let (told, lines) =
            logged(|| told(Vec::new(), Vec::new(), Screen::Main, Screen::Alternate));
        assert_eq!(told, [Happened::Switched(Screen::Alternate)]);
        assert_eq!(
            lines,
            [(
                Level::Error,
                "the screens switched at a byte where nothing was found to ask it: Alternate is told as in front all the same"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn a_mode_asked_twice_in_one_sequence_tells_one_switch_and_none_when_nothing_moved() {
        let twice = vec![Found::ScreenAsked, Found::ScreenAsked];
        assert_eq!(
            told(Vec::new(), twice, Screen::Main, Screen::Alternate),
            [Happened::Switched(Screen::Alternate)]
        );
        let unmoved = vec![Found::ScreenAsked];
        assert_eq!(
            told(Vec::new(), unmoved, Screen::Alternate, Screen::Alternate),
            []
        );
    }
}
