//! Notices: what the one-line pill near the top of the window says.
//!
//! Three kinds of thing compete for it. A *question* (press again to
//! close) outranks everything while it is live. A *passing message*
//! shows for a few seconds; one that must not be lost to a later one
//! waits its turn in a queue. This file keeps those and their clocks
//! and answers "what should be on screen at this moment". It knows
//! nothing of windows or drawing, so every rule here is tested with
//! plain times.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use flux_renderer::NoticeTone;

/// How long a question waits for its second press.
pub(crate) const CONFIRM_WINDOW: Duration = Duration::from_secs(3);
/// How long a passing message stays current.
pub(crate) const FLASH_WINDOW: Duration = Duration::from_secs(4);

/// What a question is about: a kind ("tab", "pane") and an id that
/// does not change when other tabs or panes come and go.
pub(crate) type Target = (&'static str, u64);

/// Whether something shown at `at` for `window` is still current at
/// `now`. One rule for the text, the wake-up and the second press:
/// gone at the deadline itself.
pub(crate) fn live(at: Instant, window: Duration, now: Instant) -> bool {
    now.saturating_duration_since(at) < window
}

#[derive(Debug, Default)]
pub(crate) struct Notices {
    /// The passing message, and when it was shown.
    passing: Option<(String, NoticeTone, Instant)>,
    /// Messages waiting their turn behind it. The flag marks one
    /// about a fault in the theme, which a newer look at the theme
    /// makes out of date.
    waiting: VecDeque<(String, NoticeTone, bool)>,
    /// The question armed, when it was asked, and its words.
    question: Option<(Target, Instant)>,
    question_text: String,
}

impl Notices {
    /// Show `text` now, in place of any passing message.
    pub(crate) fn say(&mut self, text: String, tone: NoticeTone, now: Instant) {
        self.passing = Some((text, tone, now));
    }

    /// Show `text` once nothing else is up: now if nothing is, else
    /// when its turn comes (see [`Self::next_in_turn`]). True if it
    /// is showing now. `theme_fault` marks a message about a fault
    /// in the theme.
    pub(crate) fn say_in_turn(
        &mut self,
        text: String,
        tone: NoticeTone,
        theme_fault: bool,
        now: Instant,
    ) -> bool {
        if self.busy(now) {
            self.waiting.push_back((text, tone, theme_fault));
            false
        } else {
            self.say(text, tone, now);
            true
        }
    }

    /// The passing message has had its time: show the next one
    /// waiting, if any. True if one was shown. A live question
    /// outranks any message: one started now would spend its time
    /// hidden behind it.
    pub(crate) fn next_in_turn(&mut self, now: Instant) -> bool {
        if self.busy(now) {
            return false;
        }
        let Some((text, tone, _)) = self.waiting.pop_front() else {
            return false;
        };
        self.passing = Some((text, tone, now));
        true
    }

    /// A passing message is showing, or a question is being asked.
    fn busy(&self, now: Instant) -> bool {
        let showing = self
            .passing
            .as_ref()
            .is_some_and(|(_, _, at)| live(*at, FLASH_WINDOW, now));
        let asking = self
            .question
            .is_some_and(|(_, at)| live(at, CONFIRM_WINDOW, now));
        showing || asking
    }

    /// Ask a question about `target` in the words `text`. It
    /// outranks a passing message, which is dropped so that it does
    /// not pop back up once the question lapses.
    pub(crate) fn ask(&mut self, target: Target, text: String, now: Instant) {
        self.question = Some((target, now));
        self.question_text = text;
        self.passing = None;
    }

    /// The second press: true if a question about `target` was asked
    /// and is still live. Whatever was armed is spent either way.
    pub(crate) fn answer(&mut self, target: Target, now: Instant) -> bool {
        let armed = matches!(
            self.question,
            Some((asked, at)) if asked == target && live(at, CONFIRM_WINDOW, now)
        );
        self.question = None;
        armed
    }

    /// Stop asking, whatever was asked.
    pub(crate) const fn drop_question(&mut self) {
        self.question = None;
    }

    /// What the armed question is about, live or lapsed.
    pub(crate) fn asked_about(&self) -> Option<Target> {
        self.question.map(|(target, _)| target)
    }

    /// Take down the passing message.
    pub(crate) fn drop_passing(&mut self) {
        self.passing = None;
    }

    /// Forget waiting messages about faults in the theme: a newer
    /// look at the theme has made them out of date.
    pub(crate) fn drop_waiting_theme_faults(&mut self) {
        self.waiting.retain(|(_, _, theme_fault)| !theme_fault);
    }

    /// The notice these put on screen at `now`: a live question, else
    /// a live passing message, else none of theirs.
    pub(crate) fn current(&self, now: Instant) -> Option<(String, NoticeTone)> {
        if let Some((_, at)) = self.question
            && live(at, CONFIRM_WINDOW, now)
        {
            return Some((self.question_text.clone(), NoticeTone::Warning));
        }
        if let Some((text, tone, at)) = &self.passing
            && live(*at, FLASH_WINDOW, now)
        {
            return Some((text.clone(), *tone));
        }
        None
    }

    /// The next moment after `now` at which [`Self::current`]
    /// changes by the clock alone. `None` when nothing is on a clock.
    /// A notice is gone AT its deadline, so waking then is soon
    /// enough.
    pub(crate) fn deadline(&self, now: Instant) -> Option<Instant> {
        let question = self.question.map(|(_, at)| at + CONFIRM_WINDOW);
        let passing = self.passing.as_ref().map(|(_, _, at)| *at + FLASH_WINDOW);
        [question, passing]
            .into_iter()
            .flatten()
            .filter(|at| *at > now)
            .min()
    }

    // ---- for tests of the app ----

    /// When the passing message was shown.
    #[cfg(test)]
    pub(crate) fn passing_since(&self) -> Option<Instant> {
        self.passing.as_ref().map(|(_, _, at)| *at)
    }

    /// When the question was asked.
    #[cfg(test)]
    pub(crate) fn asked_at(&self) -> Option<Instant> {
        self.question.map(|(_, at)| at)
    }

    /// Move the question back in time, as if it had been asked `by`
    /// earlier.
    #[cfg(test)]
    pub(crate) fn age_question(&mut self, by: Duration) {
        if let Some((_, at)) = &mut self.question {
            *at -= by;
        }
    }

    /// The messages waiting, in turn.
    #[cfg(test)]
    pub(crate) fn waiting(&self) -> Vec<&str> {
        self.waiting
            .iter()
            .map(|(text, ..)| text.as_str())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAB: Target = ("tab", 7);
    fn info(text: &str) -> (String, NoticeTone) {
        (text.to_string(), NoticeTone::Info)
    }

    #[test]
    fn a_passing_message_shows_for_its_window_and_no_longer() {
        let mut notices = Notices::default();
        let t0 = Instant::now();
        assert_eq!(notices.current(t0), None);
        assert_eq!(notices.deadline(t0), None);
        notices.say("saved".into(), NoticeTone::Info, t0);
        assert_eq!(notices.current(t0), Some(info("saved")));
        assert_eq!(notices.deadline(t0), Some(t0 + FLASH_WINDOW));
        let almost = (t0 + FLASH_WINDOW)
            .checked_sub(Duration::from_millis(1))
            .unwrap();
        assert_eq!(notices.current(almost), Some(info("saved")));
        assert_eq!(
            notices.current(t0 + FLASH_WINDOW),
            None,
            "gone at the deadline"
        );
        assert_eq!(notices.deadline(t0 + FLASH_WINDOW), None);
    }

    #[test]
    fn a_later_message_replaces_one_said_outright() {
        let mut notices = Notices::default();
        let t0 = Instant::now();
        notices.say("one".into(), NoticeTone::Info, t0);
        notices.say(
            "two".into(),
            NoticeTone::Warning,
            t0 + Duration::from_secs(1),
        );
        assert_eq!(
            notices.current(t0 + Duration::from_secs(2)),
            Some(("two".to_string(), NoticeTone::Warning))
        );
        assert!(notices.waiting().is_empty());
    }

    #[test]
    fn messages_said_in_turn_are_each_shown_in_order() {
        let mut notices = Notices::default();
        let t0 = Instant::now();
        assert!(notices.say_in_turn("one".into(), NoticeTone::Info, false, t0));
        assert!(!notices.say_in_turn("two".into(), NoticeTone::Info, false, t0));
        assert!(!notices.say_in_turn("three".into(), NoticeTone::Info, false, t0));
        assert_eq!(notices.waiting(), ["two", "three"]);
        // Not before the first has had its time.
        assert!(!notices.next_in_turn(t0 + Duration::from_secs(1)));
        let t1 = t0 + FLASH_WINDOW;
        assert!(notices.next_in_turn(t1));
        assert_eq!(notices.current(t1), Some(info("two")));
        assert!(!notices.next_in_turn(t1), "two has only just come up");
        let t2 = t1 + FLASH_WINDOW;
        assert!(notices.next_in_turn(t2));
        assert_eq!(notices.current(t2), Some(info("three")));
        assert!(!notices.next_in_turn(t2 + FLASH_WINDOW), "nothing left");
    }

    #[test]
    fn a_question_outranks_messages_and_drops_the_one_showing() {
        let mut notices = Notices::default();
        let t0 = Instant::now();
        notices.say("saved".into(), NoticeTone::Info, t0);
        let asked = t0 + Duration::from_secs(1);
        notices.ask(TAB, "press again".into(), asked);
        assert_eq!(
            notices.current(asked),
            Some(("press again".to_string(), NoticeTone::Warning))
        );
        assert_eq!(notices.asked_about(), Some(TAB));
        // A message said in turn waits behind the question…
        assert!(!notices.say_in_turn("later".into(), NoticeTone::Info, false, asked));
        assert!(!notices.next_in_turn(asked + Duration::from_secs(1)));
        // …and when the question lapses, "saved" does not come back.
        let lapsed = asked + CONFIRM_WINDOW;
        assert_eq!(notices.current(lapsed), None);
        assert!(notices.next_in_turn(lapsed));
        assert_eq!(notices.current(lapsed), Some(info("later")));
    }

    #[test]
    fn a_question_is_answered_once_in_time_and_about_the_right_thing() {
        let t0 = Instant::now();
        let ask = || {
            let mut notices = Notices::default();
            notices.ask(TAB, "press again".into(), t0);
            notices
        };
        assert!(ask().answer(TAB, t0 + Duration::from_secs(1)));
        assert!(!ask().answer(TAB, t0 + CONFIRM_WINDOW), "too late");
        assert!(!ask().answer(("pane", 7), t0), "another thing");
        assert!(!ask().answer(("tab", 8), t0), "another tab");
        // Spent either way: a second answer finds nothing armed.
        let mut notices = ask();
        assert!(!notices.answer(("tab", 8), t0));
        assert!(!notices.answer(TAB, t0));
        assert_eq!(notices.asked_about(), None);
        assert_eq!(notices.current(t0), None);
    }

    #[test]
    fn the_deadline_is_the_sooner_of_question_and_message() {
        let mut notices = Notices::default();
        let t0 = Instant::now();
        notices.ask(TAB, "press again".into(), t0);
        notices.say("saved".into(), NoticeTone::Info, t0);
        assert_eq!(notices.deadline(t0), Some(t0 + CONFIRM_WINDOW));
        assert_eq!(
            notices.deadline(t0 + CONFIRM_WINDOW),
            Some(t0 + FLASH_WINDOW),
            "then the message's"
        );
        notices.drop_question();
        notices.drop_passing();
        assert_eq!(notices.deadline(t0), None);
    }

    #[test]
    fn waiting_theme_faults_can_be_dropped_and_others_keep_their_turn() {
        let mut notices = Notices::default();
        let t0 = Instant::now();
        notices.say("up".into(), NoticeTone::Info, t0);
        notices.say_in_turn("theme: bad red".into(), NoticeTone::Warning, true, t0);
        notices.say_in_turn("session kept".into(), NoticeTone::Info, false, t0);
        notices.say_in_turn("theme: bad blue".into(), NoticeTone::Warning, true, t0);
        notices.drop_waiting_theme_faults();
        assert_eq!(notices.waiting(), ["session kept"]);
    }
}
