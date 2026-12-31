use crate::live::SettingsRead;
use crate::news::News;
use crate::saved::Saved;
use crate::settings_watch::SettingsWatch;

// Flux writes the settings file on one thread and reads it again on
// another, and word of each comes when it comes. A read made before a
// write, and heard after a second change to the same setting, would put
// the window back. So, of the news the engine takes:
//
// - a read that comes while a write is on its way is dropped, and a read
//   is owed: the watch reads the file again whatever its stamp says, for
//   it has noted the stamp of the read that was dropped;
// - when the last write on its way is told of, a read is owed too, so
//   the window is what the file holds after Flux's own writes;
// - a write that failed leaves the window as it is (`router/live.rs`
//   takes of a read only what the file changed).
//
// None when the news goes no further.
pub(crate) fn sift(saved: &mut Saved, watch: &mut SettingsWatch, told: News) -> Option<News> {
    match told {
        News::Saved(written) => {
            if saved.heard(&written) {
                watch.owe();
            }
            None
        }
        News::NotSaved(not_saved) => {
            let _was_the_last = saved.heard(&not_saved.changes);
            Some(News::NotSaved(not_saved))
        }
        News::Settings(_) if saved.has_one_on_its_way() => {
            log::debug!("a read of the settings file is dropped: a write is on its way");
            watch.owe();
            None
        }
        News::Settings(read) => {
            if let SettingsRead::Taken { live, .. } = &read {
                saved.the_file_has(live.sidebar.width);
            }
            Some(News::Settings(read))
        }
        News::Shell(_)
        | News::Branch(_)
        | News::Changes(_)
        | News::History(_)
        | News::Completion(_)
        | News::Paths(_)
        | News::Detail(_)
        | News::Themes(_)
        | News::Fonts(_)
        | News::Colored(_)
        | News::Tabs(_) => Some(told),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    use flux_config::{Change, Config};
    use flux_testdir::Scratch;

    use super::sift;
    use crate::inbox::Inbox;
    use crate::live::SettingsRead;
    use crate::news::News;
    use crate::saved::{Saved, Settings};
    use crate::settings_watch::SettingsWatch;
    use crate::wake::Wake;

    // Only a thread that never comes waits this long.
    const NEVER_WOKEN: Duration = Duration::from_secs(20);

    #[derive(Debug)]
    struct NeverWrites;

    impl Settings for NeverWrites {
        fn save(&self, _changes: Vec<Change>) -> bool {
            true
        }
    }

    fn a_read() -> News {
        News::Settings(SettingsRead::Refused("made up".to_owned()))
    }

    // The real thread that looks, over a file that never changes: its first
    // look would only note the file's stamp.
    #[test]
    fn a_read_dropped_for_a_write_on_its_way_is_made_again_by_the_watch() {
        let scratch = Scratch::for_this_test(&[("config.toml", "[footer]\nshow = true\n")]);
        let (woke, wakes) = channel();
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            let _still_waiting = woke.send(());
        }));
        let mut watch = SettingsWatch::start(scratch.path(), messenger);
        let mut saved = Saved::new(Some(Box::new(NeverWrites)), &Config::default());
        assert!(sift(&mut saved, &mut watch, a_read()).is_some());

        saved.keep_sidebar_width(300.0);
        assert!(sift(&mut saved, &mut watch, a_read()).is_none(), "dropped");
        assert!(watch.look(Instant::now()).is_some());
        // The themes there are come first, and each is a wake of its own.
        let mut kinds = Vec::new();
        while !kinds.contains(&"the settings file, changed") {
            assert_eq!(wakes.recv_timeout(NEVER_WOKEN), Ok(()), "{kinds:?}");
            for told in inbox.take() {
                let is_refused = matches!(told, News::Settings(SettingsRead::Refused(_)));
                assert!(!is_refused, "the file reads");
                kinds.push(told.kind());
            }
        }
        assert_eq!(
            kinds,
            ["the themes there are", "the settings file, changed"]
        );
    }
}
