use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use flux_theme::Themes;

use crate::constants::THEME_WRITER_THREAD;
use crate::inbox::Messenger;
use crate::news::News;
use crate::settings;
use crate::theme_files::{ColorAsked, Colored, ColoredTheme, ThemeFiles, ThemeJob};

// The thread that writes themes' files, one job at a time in the order
// they were asked, so whoever asks (the thread that draws) never waits on
// the disk. Word of each color goes back as news.
#[derive(Debug)]
pub(crate) struct ThemeWriter {
    // Before `worker`, so it is dropped first: the closed channel tells
    // the thread to finish, and `worker` then waits for it. A color asked
    // for is in its file before Flux has closed.
    jobs: Sender<ThemeJob>,
    #[expect(dead_code, reason = "held for its drop, which waits for the thread")]
    worker: Worker,
}

impl ThemeWriter {
    pub(crate) fn start(folder: Option<&Path>, messenger: Messenger) -> std::io::Result<Self> {
        let (jobs, waiting) = channel();
        let folder = folder.map(Path::to_path_buf);
        let worker = std::thread::Builder::new()
            .name(THEME_WRITER_THREAD.to_owned())
            .spawn(move || {
                // Made here: what loads a theme keeps what it has said
                // once, and is not shared between threads.
                let themes = settings::themes(folder.as_deref());
                work(&themes, &waiting, &messenger);
            })?;
        Ok(Self {
            jobs,
            worker: Worker(Some(worker)),
        })
    }
}

impl ThemeFiles for ThemeWriter {
    fn ask(&self, job: ThemeJob) -> bool {
        let sent = self.jobs.send(job).is_ok();
        if !sent {
            log::error!("the thread that writes themes has ended: a color is not set");
        }
        sent
    }
}

#[derive(Debug)]
struct Worker(Option<JoinHandle<()>>);

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(worker) = self.0.take()
            && worker.join().is_err()
        {
            log::error!("the thread that writes themes ended badly: a color may not be set");
        }
    }
}

fn work(themes: &Themes, waiting: &Receiver<ThemeJob>, messenger: &Messenger) {
    while let Ok(job) = waiting.recv() {
        match job {
            ThemeJob::Discard(name) => themes.discard(&name),
            ThemeJob::Color(asked) => {
                let result = colored(themes, &asked);
                messenger.tell(News::Colored(Colored { asked, result }));
            }
        }
    }
}

// The color is set, and the theme it was set in is read again from its
// file. The log has why not; the notice has the same words.
fn colored(themes: &Themes, asked: &ColorAsked) -> Result<ColoredTheme, String> {
    let edited = themes
        .set_color(asked.theme.as_deref(), asked.slot, asked.color)
        .map_err(|error| {
            let why = flux_log::chain(&error);
            log::warn!("a color was not set: {why}");
            why
        })?;
    match themes.load(&edited.name) {
        Ok(loaded) => Ok(ColoredTheme {
            name: edited.name,
            title: loaded.title,
            theme: Box::new(loaded.theme),
            is_a_copy: edited.is_a_copy,
        }),
        Err(error) => {
            let why = flux_log::chain(&error);
            log::error!("a color was set in a theme that does not load after: {why}");
            if edited.is_a_copy {
                themes.discard(&edited.name);
            }
            Err(why)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use flux_color::Color;
    use flux_testdir::Scratch;
    use flux_theme::Slot;

    use super::ThemeWriter;
    use crate::inbox::Inbox;
    use crate::news::News;
    use crate::theme_files::{ColorAsked, ThemeFiles as _, ThemeJob};
    use crate::wake::Wake;

    const TEAL: Color = Color::hex(0x00_80_80);

    fn color_in(theme: Option<&str>) -> ThemeJob {
        ThemeJob::Color(ColorAsked {
            theme: theme.map(str::to_owned),
            slot: Slot::BACKGROUND,
            color: TEAL,
        })
    }

    // On its own thread a color goes in a copy of the theme that ships,
    // the word back holds the copy as its file reads, a copy not used is
    // taken away, and a color that cannot be set says why.
    #[test]
    fn a_color_is_written_on_the_writers_thread_and_word_of_it_wakes_the_engine() {
        let scratch = Scratch::for_this_test(&[]);
        let (woke, wakes) = channel();
        let count = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&count);
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            // The test may be gone: nobody is left to tell.
            let _gone = woke.send(());
        }));
        let writer = ThemeWriter::start(Some(scratch.path()), messenger)
            .unwrap_or_else(|error| panic!("{error}"));
        let themes = flux_config::themes_in(scratch.path());
        let told = |job: ThemeJob| {
            assert!(writer.ask(job));
            wakes
                .recv_timeout(Duration::from_secs(10))
                .unwrap_or_else(|error| panic!("no word of a color: {error}"));
            inbox.take()
        };

        let [News::Colored(copied)] = &*told(color_in(Some("nord"))) else {
            panic!("one word of one color");
        };
        let copy = copied.result.clone().unwrap_or_else(|why| panic!("{why}"));
        assert_eq!(
            (copy.name.as_str(), copy.title.as_str(), copy.is_a_copy),
            ("nord-custom", "Nord (custom)", true)
        );
        assert_eq!(copy.theme.background, TEAL);
        assert!(themes.join("nord-custom.toml").is_file());

        let [News::Colored(not_set)] = &*told(color_in(Some("mine"))) else {
            panic!("one word of one color");
        };
        assert_eq!(
            not_set.result,
            Err("theme mine could not be changed: there is no file to change".to_owned())
        );

        assert!(writer.ask(ThemeJob::Discard("nord-custom".to_owned())));
        // Dropped, it waits for its thread, which has then done all asked.
        drop(writer);
        assert!(!themes.join("nord-custom.toml").exists());
        assert_eq!(
            count.load(Ordering::SeqCst),
            2,
            "a copy removed sends no word"
        );
    }
}
