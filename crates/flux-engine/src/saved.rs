use std::fmt::Debug;

use flux_config::rows::{WINDOW_HEIGHT, WINDOW_WIDTH, WINDOW_X, WINDOW_Y};
use flux_config::{Change, Config, Number, Setting, SettingsFile, Whole};
use flux_math::num::{f32_from_u32, whole_i64};
use flux_math::{Point, Size};
use flux_window::WindowFrame;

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
// so. The window's size and place are saved the same way, at a quit
// alone (`keep_window`). Every other setting is saved as the settings
// page asks (`keep`).
#[derive(Debug)]
pub struct Saved {
    // None when there is no settings file to save in: nothing names
    // its folder, or its writer could not start.
    settings: Option<Box<dyn Settings>>,
    sidebar_width: f32,
    // As the file had them at the start, and as Flux has asked for them
    // since.
    window_size: Size,
    window_place: Option<Point>,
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
            window_size: config.window.size,
            window_place: config.window.place,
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

    // At a quit: the window's size and place, for the next start to open
    // it as it was left (Matt, 2026-12-31). At a quit alone: a window
    // dragged is somewhere new hundreds of times, and each would write
    // the file, under any editor that has it open. A quit waits for the
    // thread that writes (`flux-file`'s `Writer`). In whole points, as a
    // person would write them, and only what differs from the file.
    // None is a window in full screen, whose size is the screen's: the
    // file keeps the last size that was the window's own.
    pub fn keep_window(&mut self, frame: Option<WindowFrame>) {
        let Some(frame) = frame else {
            log::debug!("a window in full screen has no size or place of its own to save");
            return;
        };
        let corner = frame.place.unwrap_or_default();
        let said = [frame.size.width, frame.size.height, corner.x, corner.y];
        if !said.iter().all(|points| points.is_finite()) {
            log::error!("the window is not saved: it says it is {frame:?}");
            return;
        }
        let had = self.window_size;
        let width = within_whole(&WINDOW_WIDTH, frame.size.width);
        let height = within_whole(&WINDOW_HEIGHT, frame.size.height);
        self.window_size = Size::new(width, height);
        self.keep_side(&WINDOW_WIDTH, had.width, width);
        self.keep_side(&WINDOW_HEIGHT, had.height, height);
        let Some(place) = frame.place else {
            return;
        };
        let was_at = self.window_place;
        let x = within(&WINDOW_X, place.x);
        let y = within(&WINDOW_Y, place.y);
        self.window_place = Some(Point::new(x, y));
        // Half a place is none to the file's reader: with none before,
        // both are written.
        if was_at.is_none_or(|was_at| differs(was_at.x, x)) {
            self.keep(WINDOW_X.set_to(x));
        }
        if was_at.is_none_or(|was_at| differs(was_at.y, y)) {
            self.keep(WINDOW_Y.set_to(y));
        }
    }

    fn keep_side(&mut self, row: &Setting<Whole>, had: f32, has: f32) {
        if !differs(had, has) {
            return;
        }
        match whole_i64(has).map(u32::try_from) {
            Some(Ok(points)) => self.keep(row.set_to(points)),
            Some(Err(_)) | None => log::error!(
                "[{}] {} is not saved: the window says it is {has} points",
                row.section,
                row.key
            ),
        }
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

// Whole points apart or the same: both are whole.
fn differs(one: f32, other: f32) -> bool {
    (one - other).abs() >= 0.5
}

// The nearest whole number of points the row takes: one past its range
// would be refused when the file is next read.
const fn within(row: &Setting<Number>, points: f32) -> f32 {
    points.round().clamp(row.kind.least, row.kind.most)
}

const fn within_whole(row: &Setting<Whole>, points: f32) -> f32 {
    points
        .round()
        .clamp(f32_from_u32(row.kind.least), f32_from_u32(row.kind.most))
}

fn is_of_one_key(one: &Change, other: &Change) -> bool {
    one.table == other.table && one.key == other.key
}
