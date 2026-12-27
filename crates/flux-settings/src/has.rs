use std::sync::Arc;

use flux_config::Config;
use flux_font::Families;
use flux_theme::{Theme, ThemeListed};

// What the window has, for the page to show and for a press to work
// from: the settings it runs on, as the settings file would say them,
// the colors it is drawn in, and the themes and the fonts there are to
// pick from.
#[derive(Clone, Debug, PartialEq)]
pub struct Has {
    pub config: Config,
    pub theme: Theme,
    pub themes: Arc<[ThemeListed]>,
    // Empty until the renderer has said which are installed.
    pub fonts: Arc<Families>,
}
