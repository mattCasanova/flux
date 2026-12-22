use std::fmt::Debug;

use flux_config::{Config, SettingsFile};

// What `Saved` asks of the settings file: a trait, so its rule is
// tested with a stand-in that only notes what it was asked.
pub trait Settings: Debug {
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
pub struct Saved {
    // None when there is no settings file to save in: nothing names
    // its folder, or its writer could not start.
    settings: Option<Box<dyn Settings>>,
    sidebar_width: f32,
}

impl Saved {
    #[must_use]
    pub fn new(settings: Option<Box<dyn Settings>>, config: &Config) -> Self {
        Self {
            settings,
            sidebar_width: config.sidebar.width,
        }
    }

    pub fn keep_sidebar_width(&mut self, width: f32) {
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
