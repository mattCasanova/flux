use std::sync::mpsc::{Receiver, Sender, channel};

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::vte::ansi::Handler as _;

use crate::constants::TITLE_MOST;

// What the library reports while it reads bytes, which it does
// through a `&self`: so the answers it gives a program go down a
// queue, and the screen reads them out in the order they were
// given. A queue and not a shared cell, so the screen can be handed
// to another thread whole. A title goes down one of its own, so that it
// is never among what a program is answered.
pub(crate) struct Listener {
    answers: Sender<Vec<u8>>,
    titles: Sender<TitleNow>,
}

pub(crate) struct Answers(Receiver<Vec<u8>>);

pub(crate) struct Titles(Receiver<TitleNow>);

// What the title is once the library has sent it: none where it is empty,
// or none was ever set.
pub(crate) struct TitleNow {
    pub(crate) title: Option<String>,
    pub(crate) was_cut: bool,
}

pub(crate) fn listener() -> (Listener, Answers, Titles) {
    let (answers, given) = channel();
    let (titles, set) = channel();
    (Listener { answers, titles }, Answers(given), Titles(set))
}

impl Titles {
    // The one sent last since the last look, if any was.
    fn newest(&self) -> Option<TitleNow> {
        self.0.try_iter().last()
    }

    pub(crate) fn forget(&self) {
        let _sent = self.newest();
    }

    // The title the bytes just shown set, or put back. The library keeps one
    // whole, however long, and sets thousands aside: so it is handed the cut
    // one in its place, before a program can set the long one aside. None
    // comes first, as the library would keep the long one's room for it.
    pub(crate) fn read(&self, term: &mut Term<Listener>) -> Option<TitleNow> {
        let now = self.newest()?;
        if now.was_cut {
            term.set_title(None);
            term.set_title(now.title.clone());
            self.forget();
        }
        Some(now)
    }
}

// A row has room for a few words of one.
fn bounded(title: &str) -> TitleNow {
    let start = title.floor_char_boundary(TITLE_MOST);
    let kept = title.get(..start).unwrap_or(title);
    TitleNow {
        title: (!kept.is_empty()).then(|| kept.to_owned()),
        was_cut: kept.len() < title.len(),
    }
}

impl Listener {
    fn title_is(&self, title: TitleNow) {
        if self.titles.send(title).is_err() {
            log::error!("the screen's queue of titles is closed: a title is lost");
        }
    }
}

impl Answers {
    // Each answer given since the last take, oldest first.
    pub(crate) fn take(&self) -> Vec<Vec<u8>> {
        self.0.try_iter().collect()
    }
}

impl EventListener for Listener {
    // Every event the library can send is named, so one a new
    // version adds stops the build here and is not dropped unseen.
    fn send_event(&self, event: Event) {
        match event {
            Event::PtyWrite(answer) => {
                // The screen holds the other end for as long as it
                // holds the library, so a closed queue is a bug.
                if self.answers.send(answer.into_bytes()).is_err() {
                    log::error!("the screen's queue of answers is closed: an answer is lost");
                }
            }
            Event::Title(title) => self.title_is(bounded(&title)),
            Event::ResetTitle => self.title_is(bounded("")),
            // Answered once the screen is handed a cell's size in
            // pixels, which it is not yet.
            Event::TextAreaSizeRequest(_) => {
                log::debug!("a program asked the screen's size in pixels, and is not answered yet");
            }
            // The library is told to read no clipboard request: an
            // OSC is told with nothing read into it, this one among
            // them.
            Event::ClipboardStore(..) | Event::ClipboardLoad(..) => {
                log::error!(
                    "the library read a clipboard request it is told to leave: nothing is done with it"
                );
            }
            // The library's own word of a question about a color is
            // left unanswered on purpose: the question is told as
            // its OSC, and whoever is told answers it from that,
            // with colors the screen holds none of. An answer from
            // here too would be a second one. A bell is counted by
            // Flux's own parser (`finder.rs`). The rest are hints to a window, or
            // come from the library's own PTY loop, which is not run.
            Event::ColorRequest(..)
            | Event::Bell
            | Event::MouseCursorDirty
            | Event::CursorBlinkingChange
            | Event::Wakeup
            | Event::Exit
            | Event::ChildExit(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::event::{Event, EventListener as _};
    use alacritty_terminal::term::ClipboardType;
    use flux_testlog::logged;
    use log::Level;

    use super::listener;

    #[test]
    fn a_clipboard_request_the_library_read_is_said_without_its_text() {
        let (listener, answers, _titles) = listener();
        let ((), lines) = logged(|| {
            listener.send_event(Event::ClipboardStore(
                ClipboardType::Clipboard,
                "a secret".to_owned(),
            ));
        });
        assert_eq!(
            lines,
            [(
                Level::Error,
                "the library read a clipboard request it is told to leave: nothing is done with it"
                    .to_owned()
            )]
        );
        assert_eq!(answers.take(), Vec::<Vec<u8>>::new());
    }

    #[test]
    fn a_title_lost_to_a_closed_queue_is_said_without_its_text() {
        let (listener, _answers, titles) = listener();
        drop(titles);
        let ((), lines) = logged(|| listener.send_event(Event::Title("a secret".to_owned())));
        let said = "the screen's queue of titles is closed: a title is lost";
        assert_eq!(lines, [(Level::Error, said.to_owned())]);
    }

    #[test]
    fn an_answer_lost_to_a_closed_queue_is_said_without_its_bytes() {
        let (listener, answers, _titles) = listener();
        drop(answers);
        let ((), lines) = logged(|| listener.send_event(Event::PtyWrite("\u{1b}[5;1R".to_owned())));
        assert_eq!(
            lines,
            [(
                Level::Error,
                "the screen's queue of answers is closed: an answer is lost".to_owned()
            )]
        );
    }
}
