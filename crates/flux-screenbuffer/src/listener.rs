use std::sync::mpsc::{Receiver, Sender, channel};

use alacritty_terminal::event::{Event, EventListener};

// What the library reports while it reads bytes, which it does
// through a `&self`: so the answers it gives a program go down a
// queue, and the screen reads them out in the order they were
// given. A queue and not a shared cell, so the screen can be handed
// to another thread whole.
#[derive(Debug)]
pub(crate) struct Listener {
    answers: Sender<Vec<u8>>,
}

#[derive(Debug)]
pub(crate) struct Answers(Receiver<Vec<u8>>);

pub(crate) fn listener() -> (Listener, Answers) {
    let (answers, given) = channel();
    (Listener { answers }, Answers(given))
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
            // here too would be a second one. A title is read from
            // its OSC, as told. A bell waits for the step that
            // rings it. The rest are hints to a window, or come
            // from the library's own PTY loop, which is not run.
            Event::ColorRequest(..)
            | Event::Title(_)
            | Event::ResetTitle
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
        let (listener, answers) = listener();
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
    fn an_answer_lost_to_a_closed_queue_is_said_without_its_bytes() {
        let (listener, answers) = listener();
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
