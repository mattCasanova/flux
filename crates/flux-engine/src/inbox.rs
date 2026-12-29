use std::collections::HashSet;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::news::News;
use crate::wake::Wake;

// What other threads have told the engine and it has not yet looked
// at. The engine owns it; a thread has only a `Messenger`, so
// nothing of the engine's is shared with it.
#[derive(Debug)]
pub struct Inbox {
    news: Receiver<News>,
}

// A thread's way to tell the engine something.
#[derive(Clone, Debug)]
pub struct Messenger {
    news: Sender<News>,
    wake: Wake,
}

impl Inbox {
    #[must_use]
    pub fn new(wake: Wake) -> (Self, Messenger) {
        let (sender, receiver) = channel();
        (Self { news: receiver }, Messenger { news: sender, wake })
    }

    // A shell that has something new says so once however often it
    // was said: one take gives all there is, and each take lets the
    // shell's reader in to say it again. A take for each saying is as
    // many as the last look made, and never fewer: seen at 450 a look,
    // each one a whole frame made under the shell's lock.
    pub(crate) fn take(&self) -> Vec<News> {
        let mut shells = HashSet::new();
        self.news
            .try_iter()
            .filter(|news| match news {
                News::Shell(pane) => shells.insert(*pane),
                _ => true,
            })
            .collect()
    }
}

impl Messenger {
    // In the inbox first, then the wake: the engine, once woken, must
    // find it there.
    pub fn tell(&self, news: News) {
        match self.news.send(news) {
            Ok(()) => self.wake.wake(),
            // The engine is gone only when Flux is: a write still
            // going as it closes has nobody to tell.
            Err(unsent) => log::debug!("nobody is left to tell of {}", unsent.0.kind()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use flux_config::{Change, NewValue, WriteError};
    use flux_math::{Rect, Size};
    use flux_mux::{Axis, Mux, Tab};
    use flux_testlog::logged;
    use log::Level;

    use super::Inbox;
    use crate::news::{News, NotSaved};
    use crate::wake::Wake;

    // Stands for what the person typed, which later news will hold.
    const TYPED: &str = "s3cret";

    fn news() -> News {
        News::NotSaved(NotSaved {
            changes: vec![Change {
                table: Some("theme"),
                key: "name",
                to: NewValue::Text(TYPED.to_owned()),
            }],
            cause: WriteError::ReadOnly,
        })
    }

    // On a build that wakes first, the engine could look, find
    // nothing, and sleep on the news that came a moment later.
    #[test]
    fn news_is_in_the_inbox_by_the_time_the_wake_is_sent() {
        let inbox_to_look_in = Arc::new(Mutex::new(None::<Inbox>));
        let found_at_the_wake = Arc::new(AtomicUsize::new(0));
        let (looked_in, found) = (
            Arc::clone(&inbox_to_look_in),
            Arc::clone(&found_at_the_wake),
        );
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            let waiting = looked_in
                .lock()
                .unwrap_or_else(|poisoned| panic!("{poisoned}"))
                .as_ref()
                .map_or(0, |inbox| inbox.take().len());
            found.store(waiting, Ordering::SeqCst);
        }));
        *inbox_to_look_in
            .lock()
            .unwrap_or_else(|poisoned| panic!("{poisoned}")) = Some(inbox);
        messenger.tell(news());
        assert_eq!(found_at_the_wake.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn what_is_taken_is_all_that_was_told_in_order_and_is_taken_once() {
        let (inbox, messenger) = Inbox::new(Wake::new(|| {}));
        assert!(inbox.take().is_empty());
        let of_another_thread = messenger.clone();
        messenger.tell(news());
        of_another_thread.tell(news());
        assert_eq!(inbox.take().len(), 2);
        assert!(inbox.take().is_empty());
    }

    #[test]
    fn a_shell_told_of_many_times_before_a_look_is_told_of_once_and_each_shell_is() {
        let mux = Mux::new(None);
        let one = mux.current_tab().map(Tab::focus).expect("a tab in front");
        let mut split = Mux::new(None);
        split
            .split(
                Axis::Across,
                Rect::new(0.0, 0.0, 1000.0, 600.0),
                Size::new(0.0, 0.0),
            )
            .unwrap_or_else(|error| panic!("{error}"));
        let another = split.tabs()[0].pane_ids()[1];
        assert_ne!(one, another);

        let (inbox, messenger) = Inbox::new(Wake::new(|| {}));
        for _ in 0..3_u8 {
            messenger.tell(News::Shell(one));
        }
        messenger.tell(news());
        messenger.tell(News::Shell(another));
        messenger.tell(News::Shell(one));
        messenger.tell(news());
        let kinds: Vec<String> = inbox
            .take()
            .iter()
            .map(|news| match news {
                News::Shell(pane) => format!("{pane:?}"),
                other => other.kind().to_owned(),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                format!("{one:?}"),
                "a setting not saved".to_owned(),
                format!("{another:?}"),
                "a setting not saved".to_owned(),
            ]
        );

        // Told of again after a look, it is news again.
        messenger.tell(News::Shell(one));
        assert_eq!(inbox.take().len(), 1);
    }

    // The line names the kind of news and nothing it holds.
    #[test]
    fn with_the_engine_gone_nobody_is_woken_and_the_log_says_so_quietly() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&wakes);
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }));
        drop(inbox);
        let ((), said) = logged(|| messenger.tell(news()));
        assert_eq!(wakes.load(Ordering::SeqCst), 0);
        assert_eq!(
            said,
            [(
                Level::Debug,
                "nobody is left to tell of a setting not saved".to_owned()
            )]
        );
    }

    #[test]
    fn neither_a_messenger_nor_an_inbox_prints_the_news_it_holds() {
        let (inbox, messenger) = Inbox::new(Wake::new(|| {}));
        messenger.tell(news());
        assert!(!format!("{messenger:?}").contains(TYPED));
        assert!(!format!("{inbox:?}").contains(TYPED));
    }
}
