//! The terminal's font, as the renderer is asked for it, and the
//! font used in its place when it is not installed.

use anyhow::Result;
use cosmic_text::FontSystem;
use cosmic_text::fontdb::{Database, ID, Source};

/// The font the terminal's grid is drawn in, a character a cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalFont<'a> {
    /// The family's name, as the system lists it.
    pub family: &'a str,
    /// The size of the text, in pixels.
    pub size: f32,
    /// The height of a line, as a multiple of `size`.
    pub line_height: f32,
}

/// Monospace families Flux knows by name, tried in this order when
/// the family asked for is not installed: the Mac's, then the three
/// most Linux systems have one of, then two older ones.
const KNOWN_MONOSPACE: [&str; 6] = [
    "Menlo",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Monaco",
    "Courier New",
];

/// The system's fonts as they are now, with the icon font compiled
/// into Flux added, and that font's faces. Reading them takes up to
/// a second.
pub(crate) fn installed_fonts() -> Result<(FontSystem, Vec<ID>)> {
    let mut font_system = FontSystem::new();
    let icon_faces = font_system
        .db_mut()
        .load_font_source(Source::Binary(std::sync::Arc::new(super::icons::ICON_FONT)))
        .to_vec();
    anyhow::ensure!(
        !icon_faces.is_empty(),
        "the icon font compiled into Flux could not be read"
    );
    Ok((font_system, icon_faces))
}

/// Whether a font of this family is installed (or compiled in).
/// Names are compared without regard to case, as fonts are looked up.
pub(crate) fn has_family(fonts: &Database, family: &str) -> bool {
    fonts.faces().any(|face| {
        face.families
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(family))
    })
}

/// The family to draw the terminal's text in when `asked` is wanted:
/// `asked` itself if it is installed. If not, the first of
/// [`KNOWN_MONOSPACE`] that is, else the installed monospace family
/// first by name; with `say`, the log says which was asked for and
/// which is used. Left to itself the text shaper takes some other font for an
/// unknown name, not a monospace one, and its metrics with it.
pub(crate) fn family_to_use(fonts: &Database, asked: &str, say: bool) -> String {
    if has_family(fonts, asked) {
        return asked.to_string();
    }
    let known = KNOWN_MONOSPACE
        .into_iter()
        .find(|family| has_family(fonts, family))
        .map(str::to_string);
    let used = known.or_else(|| {
        fonts
            .faces()
            .filter(|face| face.monospaced)
            .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
            .min()
    });
    if let Some(used) = used {
        if !say {
            return used;
        }
        log::warn!(
            "no font named \"{asked}\" is installed: the terminal's text is drawn in \"{used}\""
        );
        return used;
    }
    log::error!(
        "no font named \"{asked}\" is installed, and no monospace font was found to use in \
         its place: the terminal's text is drawn in whatever font the system gives"
    );
    asked.to_string()
}
