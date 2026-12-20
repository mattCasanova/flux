use std::fmt::Debug;

use flux_config::{Config, SettingsFile};

// What `Saved` asks of the settings file: a trait, so its rule is
// tested with a stand-in that only notes what it was asked.
pub(crate) trait Settings: Debug {
    fn save_sidebar_width(&self, width: f32);
}

impl Settings for SettingsFile {
    fn save_sidebar_width(&self, width: f32) {
        Self::save_sidebar_width(self, width);
    }
}

// What the settings file holds of the settings Flux itself changes,
// so each is saved when it comes to differ and at no other time:
// whatever changed it (a drag today, the settings page later) need
// not say so. Nothing is asked twice.
#[derive(Debug)]
pub(crate) struct Saved {
    // None when there is no settings file to save in: nothing names
    // its folder, or its writer could not start.
    settings: Option<Box<dyn Settings>>,
    sidebar_width: f32,
}

impl Saved {
    pub(crate) fn new(settings: Option<Box<dyn Settings>>, config: &Config) -> Self {
        Self {
            settings,
            sidebar_width: config.sidebar.width,
        }
    }

    pub(crate) fn keep_sidebar_width(&mut self, width: f32) {
        if (width - self.sidebar_width).abs() <= f32::EPSILON {
            return;
        }
        self.sidebar_width = width;
        match &self.settings {
            Some(settings) => settings.save_sidebar_width(width),
            None => log::info!(
                "the sidebar's width is not saved: there is no settings file to save it in"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use flux_config::Config;
    use flux_testlog::{at, logged};
    use log::Level;

    use super::{Saved, Settings};

    // Notes each width it is asked to save, and saves none.
    #[derive(Debug, Default)]
    struct Noted(Rc<RefCell<Vec<f32>>>);

    impl Settings for Noted {
        fn save_sidebar_width(&self, width: f32) {
            self.0.borrow_mut().push(width);
        }
    }

    // As at start, with the file holding the default width, 230.
    fn saved() -> (Saved, Rc<RefCell<Vec<f32>>>) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let settings = Noted(Rc::clone(&asked));
        (
            Saved::new(Some(Box::new(settings)), &Config::default()),
            asked,
        )
    }

    #[test]
    fn a_width_that_is_the_files_is_not_saved() {
        let (mut saved, asked) = saved();
        saved.keep_sidebar_width(230.0);
        assert_eq!(*asked.borrow(), []);
    }

    #[test]
    fn a_new_width_is_saved_once_however_often_it_is_kept() {
        let (mut saved, asked) = saved();
        saved.keep_sidebar_width(300.0);
        saved.keep_sidebar_width(300.0);
        saved.keep_sidebar_width(300.0);
        assert_eq!(*asked.borrow(), [300.0]);
    }

    #[test]
    fn each_width_it_comes_to_rest_at_is_saved_and_so_is_a_return_to_the_first() {
        let (mut saved, asked) = saved();
        for width in [300.0, 180.0, 180.0, 230.0] {
            saved.keep_sidebar_width(width);
        }
        assert_eq!(*asked.borrow(), [300.0, 180.0, 230.0]);
    }

    #[test]
    fn with_no_settings_file_the_log_says_the_width_is_not_saved_once() {
        let mut saved = Saved::new(None, &Config::default());
        let ((), said) = logged(|| saved.keep_sidebar_width(300.0));
        assert_eq!(
            at(&said, Level::Info),
            ["the sidebar's width is not saved: there is no settings file to save it in"]
        );
        let ((), again) = logged(|| saved.keep_sidebar_width(300.0));
        assert_eq!(at(&again, Level::Info), Vec::<&str>::new());
    }
}
