use std::fmt::Debug;

use flux_config::{Change, Config, SettingsFile};

// What `Saved` asks of the settings file: a trait, so its rule is
// tested with a stand-in that only notes what it was asked.
pub trait Settings: Debug {
    // False where no word of these changes will come back: nothing
    // writes them.
    fn save(&self, changes: Vec<Change>) -> bool;
}

impl Settings for SettingsFile {
    fn save(&self, changes: Vec<Change>) -> bool {
        Self::save(self, changes)
    }
}

// What Flux itself saves in the settings file. The sidebar's width is
// saved when it comes to differ from what the file holds and at no other
// time, so whatever changed it (a drag, the settings page) need not say
// so. Every other setting is saved as the settings page asks (`keep`).
#[derive(Debug)]
pub struct Saved {
    // None when there is no settings file to save in: nothing names
    // its folder, or its writer could not start.
    settings: Option<Box<dyn Settings>>,
    sidebar_width: f32,
    // What the writer was asked for and has not said it wrote or could
    // not: the last value asked of each key.
    on_its_way: Vec<Change>,
}

impl Saved {
    #[must_use]
    pub fn new(settings: Option<Box<dyn Settings>>, config: &Config) -> Self {
        Self {
            settings,
            sidebar_width: config.sidebar.width,
            on_its_way: Vec::new(),
        }
    }

    pub fn keep_sidebar_width(&mut self, width: f32) {
        if (width - self.sidebar_width).abs() <= f32::EPSILON {
            return;
        }
        self.sidebar_width = width;
        self.keep(flux_config::rows::SIDEBAR_WIDTH.set_to(width));
    }

    // A line of the file the settings page asked for.
    pub fn keep(&mut self, change: Change) {
        let Some(settings) = &self.settings else {
            log::info!("{change} is not saved: there is no settings file to save it in");
            return;
        };
        if !settings.save(vec![change.clone()]) {
            return;
        }
        self.on_its_way
            .retain(|asked| !is_of_one_key(asked, &change));
        self.on_its_way.push(change);
    }

    // The writer wrote these, or could not. A key is on its way until
    // the value last asked of it is the one told of: word of an older
    // one leaves it. True when that was the last of them.
    pub(crate) fn heard(&mut self, told: &[Change]) -> bool {
        let before = self.on_its_way.len();
        self.on_its_way.retain(|asked| !told.contains(asked));
        before > 0 && self.on_its_way.is_empty()
    }

    // The file was read, and a read taken is what the file holds: a width
    // the window still differs from is asked for again when it next
    // settles, and one it has is not written back.
    pub(crate) const fn the_file_has(&mut self, sidebar_width: f32) {
        self.sidebar_width = sidebar_width;
    }

    pub(crate) const fn has_one_on_its_way(&self) -> bool {
        !self.on_its_way.is_empty()
    }
}

fn is_of_one_key(one: &Change, other: &Change) -> bool {
    one.table == other.table && one.key == other.key
}
