//! The cursor shape the renderer draws for the config's word.

use flux_config::CursorConfig;
use flux_renderer::CursorStyle;

/// The style as the renderer knows it.
///
/// A style that is neither is refused when the config is read (see
/// `FluxConfig::usable_or`). One that got here all the same was not
/// checked, which is a bug: it is logged, and a block is drawn.
pub(crate) fn style(cursor: &CursorConfig) -> CursorStyle {
    match cursor.style.as_str() {
        "block" => CursorStyle::Block,
        "underline" => CursorStyle::Underline,
        other => {
            log::error!(
                "the cursor style is {other:?}, neither \"block\" nor \"underline\", and was not refused when the config was read; a block is drawn"
            );
            CursorStyle::Block
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `style` is reached only with a word `usable_or` let through.
    /// One that got there unchecked draws a block, and the log says
    /// what it was.
    #[test]
    fn a_cursor_style_that_was_never_checked_is_logged_and_drawn_as_a_block() {
        use flux_testlog::{at, logged};
        let mut cursor = CursorConfig::default();
        for (word, look) in [
            ("block", CursorStyle::Block),
            ("underline", CursorStyle::Underline),
        ] {
            cursor.style = word.into();
            let (drawn, log) = logged(|| style(&cursor));
            assert_eq!(drawn, look);
            assert!(log.is_empty(), "{log:?}");
        }
        cursor.style = "beam".into();
        let (drawn, log) = logged(|| style(&cursor));
        assert_eq!(drawn, CursorStyle::Block);
        assert_eq!(
            at(&log, log::Level::Error),
            [
                "the cursor style is \"beam\", neither \"block\" nor \"underline\", and was not refused when the config was read; a block is drawn"
            ]
        );
    }
}
