// Many lines entered in a pane's box over a shell that is slow, that gets some
// of them cut short or not at all, and whose word of them is broken on its
// way. Each word typed is unlike any other, so that one lost or run twice is
// known by its name.

use std::collections::VecDeque;
use std::mem;
use std::time::Duration;

use flux_engine::CompletionAsked;
use flux_input::{Modifiers, NamedKey};
use flux_math::Size;
use flux_testscene::{named, typed};

use crate::box_pane::{Pane, broken, ctrl, ends, mark, opens, replies, runs_line};
use crate::branches::in_folder;
use crate::completion::answer;
use crate::dice::Dice;
use crate::drive::{WINDOW, handed};

const SEEDS: u64 = 60;
const STEPS: usize = 200;
// So few that a box shows all of its lines.
const MOST_WORDS_ABOUT: usize = 12;
const MOST_ROWS_TYPED: usize = 6;
const LEAST_OF_EACH: usize = 20;
// Only where a whole line was typed ahead. It is 12 times.
const LEAST_LOOKING: usize = 5;
const LEAST_PICKED: usize = 8;
// Too small for a box.
const SMALL: Size = Size::new(1000.0, 34.0 + 50.0);

const SUBMIT_KEY: &str = "\x1b[=133;1~";
const ASK_KEY: &str = "\x1b[=133;2~";
const END: &str = "\x1b[201~";

// What the shell has yet to read.
#[derive(Clone, Debug)]
enum Unread {
    Key(char),
    Ask {
        number: u32,
        awaited: Option<u32>,
        is_cut: bool,
    },
    Submit {
        number: u32,
        awaited: Option<u32>,
        line: String,
        is_cut: bool,
    },
}

// How often each thing went wrong, or came late.
#[derive(Clone, Copy, Debug, Default)]
struct Wrongs {
    cut: usize,
    never_came: usize,
    broken: usize,
    taken_and_broken: usize,
    behind_another: usize,
    typed_past: usize,
    // Not wrong: walks back through the history, and how often one was still
    // under way as the keys went to the shell.
    looked_back: usize,
    looking_as_the_keys_went: usize,
    lines_ended: usize,
    lines_submitted_as_one: usize,
    tabs_answered: usize,
    tabs_answered_too_late: usize,
    menus_opened: usize,
    picked_in_a_menu: usize,
}

// A Tab after the start of a word, which is what the box has of it.
struct Tab {
    asked: CompletionAsked,
    start: String,
    // Anything at all was done by hand since.
    is_over: bool,
}

// As `flux-shell`'s script does it, by its own tests.
struct Shell {
    unread: VecDeque<Unread>,
    // Written, and not yet read by the pane.
    said: String,
    line: String,
    handed_back: Vec<(u32, String)>,
    has_stayed: bool,
    last_taken: Option<u32>,
    runs: bool,
    ran: Vec<String>,
}

struct Walk {
    pane: Pane,
    shell: Shell,
    dice: Dice,
    is_well: bool,
    is_small: bool,
    // The box shows a command run before, and what was typed is put away.
    looks_back: bool,
    // How many it had when it last had the keys: while a command runs the box
    // shows one of them.
    rows: usize,
    words: Vec<String>,
    given_up: Vec<String>,
    tab: Option<Tab>,
    // The start of a word that a menu was opened for, and what may be in its
    // place since.
    offered: Option<(String, [String; 2])>,
    // A blank where the last word has none after it, for a Tab.
    before_a_word: &'static str,
    wrongs: Wrongs,
    // Said where a check fails.
    story: Vec<String>,
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split_whitespace().map(str::to_owned)
}

fn unescaped(escaped: &str) -> String {
    escaped.replace("%20", " ").replace("%0A", "\n")
}

fn escaped(line: &str) -> String {
    line.replace('\n', "%0A")
}

impl Shell {
    fn new() -> Self {
        Self {
            unread: VecDeque::new(),
            said: [in_folder("/w"), opens()].concat(),
            line: String::new(),
            handed_back: Vec::new(),
            has_stayed: false,
            last_taken: None,
            runs: false,
            ran: Vec::new(),
        }
    }

    fn lets_go(&mut self, awaited: Option<u32>) -> String {
        self.handed_back
            .retain(|(ask, _)| awaited.is_some_and(|first| *ask >= first));
        self.handed_back
            .iter()
            .map(|(_, text)| text.as_str())
            .collect()
    }

    fn runs_a_line(&mut self, line: &str) {
        self.line.clear();
        self.has_stayed = false;
        if line.trim().is_empty() {
            self.said.push_str(&opens());
            return;
        }
        self.ran.extend(words(line));
        self.runs = true;
        self.said.push_str(&runs_line(&escaped(line)));
    }

    // What is sent now lies behind a command, or a line typed ahead.
    fn is_busy(&self) -> bool {
        let is_an_enter = |unread: &Unread| matches!(unread, Unread::Key('\r'));
        self.runs || self.unread.iter().any(is_an_enter)
    }

    fn command_ends(&mut self) {
        self.runs = false;
        self.said.push_str(&ends());
    }

    // The terminal empties its queue, and no command is left to run.
    fn is_interrupted(&mut self) -> Vec<String> {
        let gone = words(&[&*self.line, &self.unread_text()].concat()).collect();
        self.unread.clear();
        self.line.clear();
        self.has_stayed = false;
        let before = if mem::take(&mut self.runs) {
            mark("D;130")
        } else {
            String::new()
        };
        self.said.push_str(&[before, opens()].concat());
        gone
    }

    fn unread_text(&self) -> String {
        self.unread
            .iter()
            .filter_map(|unread| match unread {
                Unread::Key(key) => Some(*key),
                Unread::Ask { .. } | Unread::Submit { .. } => None,
            })
            .collect()
    }

    // Every word it could still run or hand back.
    fn holds(&self) -> Vec<String> {
        let handed_back = self.handed_back.iter().map(|(_, text)| text.as_str());
        let all: Vec<&str> = handed_back.chain([self.line.as_str()]).collect();
        // The two are one word where a part of it is read.
        words(&[&*all.concat(), &self.unread_text()].concat()).collect()
    }
}

impl Walk {
    fn new(seed: u64) -> Self {
        Self {
            pane: Pane::new(),
            shell: Shell::new(),
            dice: Dice::new(seed),
            is_well: false,
            is_small: false,
            looks_back: false,
            rows: 1,
            words: Vec::new(),
            given_up: Vec::new(),
            tab: None,
            offered: None,
            before_a_word: "",
            wrongs: Wrongs::default(),
            story: Vec::new(),
        }
    }

    // One time in so many, and never once all is well.
    fn goes_wrong(&mut self, one_in: u16) -> bool {
        !self.is_well && self.dice.below(one_in) == 0
    }

    fn passes(&mut self, milliseconds: u64) {
        self.pane.passes(Duration::from_millis(milliseconds));
        self.sends();
    }

    // What left the box, and the keys that went past it, on their way to the
    // shell.
    fn sends(&mut self) {
        self.notes_what_was_picked();
        for bytes in self.pane.sent() {
            let sent = String::from_utf8(bytes).expect("all that is typed here is text");
            self.story.push(format!("sent {sent:?}"));
            let mut rest = sent.as_str();
            while !rest.is_empty() {
                rest = self.sends_one(rest);
            }
        }
    }

    fn sends_one<'a>(&mut self, sent: &'a str) -> &'a str {
        let (is_a_line, body) = match (sent.strip_prefix(SUBMIT_KEY), sent.strip_prefix(ASK_KEY)) {
            (Some(body), _) => (true, body),
            (_, Some(body)) => (false, body),
            (None, None) => {
                let key = sent.chars().next().expect("something is left");
                self.sends_a_key(key);
                return sent.split_at(key.len_utf8()).1;
            }
        };
        let (body, rest) = body.split_once(END).expect("an end");
        let parts: Vec<&str> = body.split(';').collect();
        let number = parts[0].parse().expect("a number");
        let awaited = (!parts[1].is_empty()).then(|| parts[1].parse().expect("an ask"));
        let is_cut = self.goes_wrong(6);
        self.wrongs.cut += usize::from(is_cut);
        let unread = if is_a_line {
            if self.goes_wrong(8) {
                self.wrongs.never_came += 1;
                return rest;
            }
            self.wrongs.behind_another += usize::from(self.shell.is_busy());
            self.wrongs.lines_submitted_as_one += usize::from(parts[2].contains("%0A"));
            Unread::Submit {
                number,
                awaited,
                line: unescaped(parts[2]),
                is_cut,
            }
        } else {
            Unread::Ask {
                number,
                awaited,
                is_cut,
            }
        };
        self.shell.unread.push_back(unread);
        rest
    }

    fn sends_a_key(&mut self, key: char) {
        if key == '\x03' {
            let gone = self.shell.is_interrupted();
            self.given_up.extend(gone);
        } else {
            self.wrongs.typed_past += 1;
            self.shell.unread.push_back(Unread::Key(key));
        }
    }

    // The shell reads one thing, at a prompt alone.
    fn reads(&mut self) {
        if self.shell.runs {
            return;
        }
        match self.shell.unread.pop_front() {
            None => {}
            Some(Unread::Key('\r')) => {
                let line = mem::take(&mut self.shell.line);
                self.shell.runs_a_line(&line);
            }
            Some(Unread::Key(key)) => {
                self.shell.line.push(key);
                // An echo is news of the pane.
                self.shell.said.push_str("\x1b[m");
            }
            Some(Unread::Ask {
                number,
                is_cut: true,
                ..
            }) => {
                self.shell.has_stayed = true;
                self.replies(number, "cut");
            }
            Some(Unread::Submit {
                number,
                is_cut: true,
                ..
            }) => self.replies(number, "cut"),
            Some(Unread::Ask {
                number, awaited, ..
            }) => {
                let before = self.shell.lets_go(awaited);
                let line = mem::take(&mut self.shell.line);
                let said = [before.as_str(), line.as_str()].concat();
                self.shell.has_stayed = false;
                if !line.is_empty() {
                    self.shell.handed_back.push((number, line));
                }
                self.replies(number, &format!("line={said}"));
            }
            Some(Unread::Submit {
                number,
                awaited,
                line,
                ..
            }) => {
                let mut whole = self.shell.lets_go(awaited);
                if awaited.is_some() && self.shell.has_stayed {
                    whole.push_str(&self.shell.line);
                }
                whole.push_str(&line);
                self.shell.handed_back.clear();
                self.shell.last_taken = Some(number);
                self.replies(number, "taken");
                self.shell.runs_a_line(&whole);
            }
        }
    }

    fn replies(&mut self, to: u32, said: &str) {
        let whole = replies(to, self.shell.last_taken, said);
        self.story.push(format!("the shell says {to} {said}"));
        let reply = if self.goes_wrong(5) {
            self.wrongs.broken += 1;
            self.wrongs.taken_and_broken += usize::from(said == "taken");
            broken(&whole)
        } else {
            whole
        };
        self.shell.said.push_str(&reply);
    }

    fn is_heard(&mut self) {
        let said = mem::take(&mut self.shell.said);
        if !said.is_empty() {
            self.pane.writes(&said);
            self.sends();
            // A Tab that waited for the folder is asked now, with none of
            // this walk's Tabs waiting for it.
            if self.tab.is_none() {
                let _dropped = self.pane.wanted.asked();
            }
        }
    }

    fn box_holds(&self) -> Vec<String> {
        words(&self.pane.text()).collect()
    }

    fn box_has_the_keys(&self) -> bool {
        self.pane.line().is_some() && self.pane.caret().is_some()
    }

    fn types_a_word(&mut self) {
        if self.has_words_enough() {
            return;
        }
        self.is_done_by_hand();
        let word = format!("w{}", self.words.len());
        // Past the box it would be no use there.
        let blank = if self.box_has_the_keys() {
            mem::take(&mut self.before_a_word)
        } else {
            ""
        };
        self.pane.types(&format!("{blank}{word} "));
        self.words.push(word);
        // Past the box it would be an Enter.
        if self.dice.below(3) == 0
            && self.box_has_the_keys()
            && self.pane.box_rows() < MOST_ROWS_TYPED
        {
            let shift = Modifiers {
                shift: true,
                ..Modifiers::default()
            };
            assert!(self.pane.presses(named(NamedKey::Enter), shift));
            self.wrongs.lines_ended += 1;
        }
        self.sends();
    }

    fn is_done_by_hand(&mut self) {
        if let Some(tab) = &mut self.tab {
            tab.is_over = true;
        }
    }

    fn has_words_enough(&self) -> bool {
        let ran = &self.shell.ran;
        let is_about = |word: &&String| !ran.contains(word) && !self.given_up.contains(word);
        self.words.iter().filter(is_about).count() >= MOST_WORDS_ABOUT
    }

    // The start of a word, and a Tab or two. Its answer comes at once, or
    // some steps later, or never.
    fn presses_tab(&mut self) {
        if !self.box_has_the_keys() || !self.before_a_word.is_empty() || self.has_words_enough() {
            return;
        }
        self.is_done_by_hand();
        let start = format!("t{}-", self.words.len());
        // A word by itself is a command's, and no path.
        self.pane.types(&format!("+ {start}"));
        self.words.push(start.clone());
        self.before_a_word = " ";
        for _ in 0..=self.dice.below(2) {
            assert!(
                !self
                    .pane
                    .presses(named(NamedKey::Tab), Modifiers::default())
            );
        }
        let mut asked = self.pane.wanted.asked();
        asked.dedup();
        // Before the shell has said a folder, a Tab asks nothing.
        if asked.is_empty() {
            return;
        }
        assert_eq!(asked.len(), 1, "one question");
        self.tab = asked.pop().map(|asked| Tab {
            asked,
            start,
            is_over: false,
        });
        match self.dice.below(4) {
            0 => self.is_answered(),
            1 => self.tab = None,
            _ => {}
        }
    }

    fn has_to_do_with_a_tab(&mut self) -> &'static str {
        if self.dice.below(3) == 0 {
            self.is_answered();
            return "an answer";
        }
        self.presses_tab();
        "a Tab"
    }

    fn is_answered(&mut self) {
        let Some(tab) = self.tab.take() else {
            return;
        };
        let [whole, other] = ["done", "gone"].map(|end| format!("{}{end}", tab.start));
        if self.dice.below(2) == 0 {
            let two = answer(&tab.asked, &[&whole, &other]);
            let _drawn = self.pane.router.hear(two, handed(self.pane.now));
            self.sends();
            if self.pane.menu_card().is_some() {
                assert!(!tab.is_over && self.box_has_the_keys(), "{:#?}", self.story);
                self.wrongs.menus_opened += 1;
                self.offered = Some((tab.start, [whole, other]));
                self.is_at_a_menu();
            } else {
                self.wrongs.tabs_answered_too_late += 1;
            }
            return;
        }
        let before = self.pane.line().map(|_| self.pane.text());
        let news = answer(&tab.asked, &[&whole]);
        let _drawn = self.pane.router.hear(news, handed(self.pane.now));
        self.sends();
        let after = self.pane.line().map(|_| self.pane.text());
        if after == before {
            self.wrongs.tabs_answered_too_late += 1;
            return;
        }
        assert!(!tab.is_over && self.box_has_the_keys(), "{:#?}", self.story);
        self.wrongs.tabs_answered += 1;
        for word in &mut self.words {
            if *word == tab.start {
                word.clone_from(&whole);
            }
        }
    }

    // Some keys of its own, which may leave it open for whatever comes next.
    fn is_at_a_menu(&mut self) {
        for _ in 0..self.dice.below(4) {
            self.pane
                .presses(named(NamedKey::ArrowDown), Modifiers::default());
        }
        match self.dice.below(4) {
            0 | 1 => self.enters(),
            2 => self.closes_the_menu(),
            _ => {}
        }
    }

    fn closes_the_menu(&mut self) {
        if self.offered.is_some() && self.pane.menu_card().is_some() {
            let before = self.pane.text();
            self.pane
                .presses(named(NamedKey::Escape), Modifiers::default());
            assert_eq!(self.pane.menu_card(), None);
            assert_eq!(self.pane.text(), before);
        }
    }

    // An Enter at a menu puts one in, and sends nothing.
    fn notes_what_was_picked(&mut self) {
        let Some((start, wholes)) = &self.offered else {
            return;
        };
        if self.pane.line().is_none() {
            return;
        }
        let held = self.box_holds();
        let Some(whole) = wholes.iter().find(|whole| held.contains(whole)) else {
            return;
        };
        for word in &mut self.words {
            if word == start {
                word.clone_from(whole);
            }
        }
        self.wrongs.picked_in_a_menu += 1;
        self.offered = None;
    }

    fn enters(&mut self) {
        self.is_done_by_hand();
        self.pane.enters();
        self.sends();
    }

    fn interrupts(&mut self) {
        self.is_done_by_hand();
        if self.box_has_the_keys() {
            let gone = self.box_holds();
            self.given_up.extend(gone);
        }
        self.pane.presses(typed("c"), ctrl());
        self.sends();
    }

    fn erases_a_word(&mut self) {
        self.is_done_by_hand();
        if self.box_has_the_keys() {
            let held = self.box_holds();
            self.pane
                .presses(named(NamedKey::End), Modifiers::default());
            self.pane.presses(typed("w"), ctrl());
            let left = self.box_holds();
            self.given_up
                .extend(held.into_iter().filter(|word| !left.contains(word)));
        }
    }

    // Up some way, with what the shell wrote heard there or not.
    fn looks_back(&mut self) {
        if !self.box_has_the_keys() || self.shell.ran.is_empty() {
            return;
        }
        self.is_done_by_hand();
        self.closes_the_menu();
        let before = (self.pane.text(), self.pane.caret());
        for _ in 0..=self.dice.below(4) {
            self.looks_back |= self
                .pane
                .presses(named(NamedKey::ArrowUp), Modifiers::default());
        }
        self.wrongs.looked_back += usize::from(self.looks_back);
        if self.dice.below(2) == 0 {
            for _ in 0..=self.dice.below(12) {
                self.reads();
            }
            self.is_heard();
            self.wrongs.looking_as_the_keys_went += usize::from(!self.box_has_the_keys());
        } else {
            self.comes_back();
            assert_eq!((self.pane.text(), self.pane.caret()), before);
        }
    }

    // Down until there is no more of that, and to the end of what was typed,
    // where all typing here is done.
    fn comes_back(&mut self) {
        while self
            .pane
            .presses(named(NamedKey::ArrowDown), Modifiers::default())
        {}
        self.pane
            .presses(named(NamedKey::End), Modifiers::default());
        self.looks_back = false;
        assert_eq!(self.pane.sent(), [b""; 0], "a walk sends nothing");
    }

    fn resizes(&mut self) {
        self.is_small = !self.is_small;
        let size = if self.is_small { SMALL } else { WINDOW.size };
        self.pane.resizes(size);
        self.sends();
    }

    fn steps(&mut self) -> &'static str {
        if self.looks_back && self.box_has_the_keys() {
            self.comes_back();
            return "back from the history";
        }
        match self.dice.below(42) {
            0..=3 | 26 => {
                self.types_a_word();
                "a word"
            }
            4..=7 => {
                self.enters();
                "an Enter"
            }
            8 if self.dice.below(3) == 0 => {
                self.interrupts();
                "an interrupt"
            }
            9 if self.dice.below(3) == 0 => {
                self.erases_a_word();
                "a word erased"
            }
            10 if self.is_small || self.dice.below(4) == 0 => {
                self.resizes();
                "a new size"
            }
            11 | 12 | 27 if self.shell.runs => {
                self.shell.command_ends();
                self.is_heard();
                "a command's end"
            }
            32..=35 => {
                self.looks_back();
                "a look back"
            }
            36.. => self.has_to_do_with_a_tab(),
            13..=16 => {
                self.is_heard();
                "what the shell wrote"
            }
            17..=19 => {
                self.passes(60);
                "a moment"
            }
            20..=25 => {
                self.is_heard();
                self.passes(60);
                while !self.shell.runs && !self.shell.unread.is_empty() {
                    self.reads();
                }
                self.is_heard();
                "a while"
            }
            _ => {
                for _ in 0..=self.dice.below(12) {
                    self.reads();
                }
                "the shell reads"
            }
        }
    }

    fn check(&mut self, when: &str) {
        for word in &self.words {
            let times = self.shell.ran.iter().filter(|ran| *ran == word).count();
            assert!(
                times < 2,
                "{when}: {word} ran {times} times: {:#?}",
                self.story
            );
        }
        if self.box_has_the_keys() {
            self.rows = self.pane.box_rows();
        }
        let hides_some = !self.box_has_the_keys() && self.rows > 1;
        if self.pane.line().is_none() || self.looks_back || hides_some {
            return;
        }
        let mut held = self.box_holds();
        held.extend(self.shell.holds());
        held.extend(self.shell.ran.iter().cloned());
        for word in &self.words {
            assert!(
                held.contains(word) || self.given_up.contains(word),
                "{when}: {word} is nowhere: {:?} {:#?}",
                self.pane.text(),
                self.story
            );
        }
    }

    // From here on nothing goes wrong and all is quick, so each word still
    // about comes to be in the box, and runs with the last Enter.
    fn ends(&mut self) {
        self.is_well = true;
        if self.is_small {
            self.resizes();
        }
        for round in 0..9_u8 {
            self.settles();
            if self.looks_back && self.box_has_the_keys() {
                self.comes_back();
            }
            self.check(&format!("round {round} of the end"));
            if self.box_has_the_keys() && self.shell.line.is_empty() {
                break;
            }
            // Past the box, as a person would who sees that it waits.
            self.enters();
        }
        assert!(
            self.box_has_the_keys(),
            "it is the person's again: {:#?}",
            self.story
        );
        self.closes_the_menu();
        self.enters();
        self.settles();
        for word in &self.words {
            assert!(
                self.shell.ran.contains(word) || self.given_up.contains(word),
                "{word} never ran"
            );
        }
        self.check("the end");
        assert_eq!(self.box_holds(), [""; 0]);
    }

    fn settles(&mut self) {
        for _ in 0..200_u8 {
            self.reads();
            if self.shell.runs {
                self.shell.command_ends();
            }
            self.is_heard();
            if self.shell.unread.is_empty() {
                self.passes(60);
            }
        }
    }
}

#[test]
fn whatever_goes_wrong_no_word_entered_is_lost_and_none_runs_twice() {
    let mut all = Wrongs::default();
    for seed in 1..=SEEDS {
        let mut walk = Walk::new(seed);
        for step in 0..STEPS {
            let did = walk.steps();
            walk.story.push(did.to_owned());
            walk.check(&format!("step {step} of seed {seed}"));
        }
        walk.ends();
        all.cut += walk.wrongs.cut;
        all.never_came += walk.wrongs.never_came;
        all.broken += walk.wrongs.broken;
        all.taken_and_broken += walk.wrongs.taken_and_broken;
        all.behind_another += walk.wrongs.behind_another;
        all.typed_past += walk.wrongs.typed_past;
        all.looked_back += walk.wrongs.looked_back;
        all.looking_as_the_keys_went += walk.wrongs.looking_as_the_keys_went;
        all.lines_ended += walk.wrongs.lines_ended;
        all.lines_submitted_as_one += walk.wrongs.lines_submitted_as_one;
        all.tabs_answered += walk.wrongs.tabs_answered;
        all.tabs_answered_too_late += walk.wrongs.tabs_answered_too_late;
        all.menus_opened += walk.wrongs.menus_opened;
        all.picked_in_a_menu += walk.wrongs.picked_in_a_menu;
    }
    let Wrongs {
        cut,
        never_came,
        broken: replies_broken,
        taken_and_broken,
        behind_another,
        typed_past,
        looked_back,
        looking_as_the_keys_went,
        lines_ended,
        lines_submitted_as_one,
        tabs_answered,
        tabs_answered_too_late,
        menus_opened,
        picked_in_a_menu,
    } = all;
    for count in [
        cut,
        never_came,
        replies_broken,
        taken_and_broken,
        behind_another,
        typed_past,
        looked_back,
        lines_ended,
        lines_submitted_as_one,
        tabs_answered,
        tabs_answered_too_late,
        menus_opened,
    ] {
        assert!(count >= LEAST_OF_EACH, "{all:?}");
    }
    assert!(looking_as_the_keys_went >= LEAST_LOOKING, "{all:?}");
    assert!(picked_in_a_menu >= LEAST_PICKED, "{all:?}");
}
