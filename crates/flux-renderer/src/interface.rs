use cosmic_text::fontdb::Database;

use crate::constants::MAC_UI_FAMILY;

// The family of Flux's own screens: the one the settings name, where one
// is named and installed, and else the system's own. None is whatever
// sans-serif the shaper finds.
pub(crate) fn family(fonts: &Database, asked: &str) -> Option<String> {
    let installed = |family: &str| {
        fonts.faces().any(|face| {
            face.families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(family))
        })
    };
    if !asked.is_empty() {
        if installed(asked) {
            log::info!("interface font: {asked}");
            return Some(asked.to_owned());
        }
        log::warn!("no font named {asked:?} is installed: Flux's own text is in the system's font");
    }
    if installed(MAC_UI_FAMILY) {
        log::info!("interface font: {MAC_UI_FAMILY}");
        Some(MAC_UI_FAMILY.to_owned())
    } else {
        log::info!("interface font: {MAC_UI_FAMILY} is not installed; the system's sans-serif");
        None
    }
}
