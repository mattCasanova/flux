use alacritty_terminal::vte::ansi;
use flux_core_parser::{
    CharsetSlot, Color, CursorShape, KeyboardModes, Look, Mode, Named, PrivateMode, Rgb,
};

pub(crate) const fn named(named: Named) -> ansi::NamedColor {
    match named {
        Named::Black => ansi::NamedColor::Black,
        Named::Red => ansi::NamedColor::Red,
        Named::Green => ansi::NamedColor::Green,
        Named::Yellow => ansi::NamedColor::Yellow,
        Named::Blue => ansi::NamedColor::Blue,
        Named::Magenta => ansi::NamedColor::Magenta,
        Named::Cyan => ansi::NamedColor::Cyan,
        Named::White => ansi::NamedColor::White,
        Named::BrightBlack => ansi::NamedColor::BrightBlack,
        Named::BrightRed => ansi::NamedColor::BrightRed,
        Named::BrightGreen => ansi::NamedColor::BrightGreen,
        Named::BrightYellow => ansi::NamedColor::BrightYellow,
        Named::BrightBlue => ansi::NamedColor::BrightBlue,
        Named::BrightMagenta => ansi::NamedColor::BrightMagenta,
        Named::BrightCyan => ansi::NamedColor::BrightCyan,
        Named::BrightWhite => ansi::NamedColor::BrightWhite,
        Named::Foreground => ansi::NamedColor::Foreground,
        Named::Background => ansi::NamedColor::Background,
    }
}

pub(crate) const fn rgb(color: Rgb) -> ansi::Rgb {
    ansi::Rgb {
        r: color.red,
        g: color.green,
        b: color.blue,
    }
}

pub(crate) const fn color(color: Color) -> ansi::Color {
    match color {
        Color::Named(name) => ansi::Color::Named(named(name)),
        Color::Indexed(index) => ansi::Color::Indexed(index),
        Color::Rgb(spec) => ansi::Color::Spec(rgb(spec)),
    }
}

pub(crate) fn look(look: Look) -> ansi::Attr {
    match look {
        Look::Reset => ansi::Attr::Reset,
        Look::Bold => ansi::Attr::Bold,
        Look::Dim => ansi::Attr::Dim,
        Look::Italic => ansi::Attr::Italic,
        Look::Underline => ansi::Attr::Underline,
        Look::DoubleUnderline => ansi::Attr::DoubleUnderline,
        Look::Undercurl => ansi::Attr::Undercurl,
        Look::DottedUnderline => ansi::Attr::DottedUnderline,
        Look::DashedUnderline => ansi::Attr::DashedUnderline,
        Look::BlinkSlow => ansi::Attr::BlinkSlow,
        Look::BlinkFast => ansi::Attr::BlinkFast,
        Look::Reverse => ansi::Attr::Reverse,
        Look::Hidden => ansi::Attr::Hidden,
        Look::Strike => ansi::Attr::Strike,
        Look::CancelBold => ansi::Attr::CancelBold,
        Look::CancelBoldDim => ansi::Attr::CancelBoldDim,
        Look::CancelItalic => ansi::Attr::CancelItalic,
        Look::CancelUnderline => ansi::Attr::CancelUnderline,
        Look::CancelBlink => ansi::Attr::CancelBlink,
        Look::CancelReverse => ansi::Attr::CancelReverse,
        Look::CancelHidden => ansi::Attr::CancelHidden,
        Look::CancelStrike => ansi::Attr::CancelStrike,
        Look::Foreground(of) => ansi::Attr::Foreground(color(of)),
        Look::Background(of) => ansi::Attr::Background(color(of)),
        Look::UnderlineColor(of) => ansi::Attr::UnderlineColor(of.map(color)),
    }
}

pub(crate) const fn mode(mode: Mode) -> ansi::Mode {
    match mode {
        Mode::Insert => ansi::Mode::Named(ansi::NamedMode::Insert),
        Mode::LineFeedNewLine => ansi::Mode::Named(ansi::NamedMode::LineFeedNewLine),
        Mode::Unknown(number) => ansi::Mode::Unknown(number),
    }
}

pub(crate) const fn private_mode(mode: PrivateMode) -> ansi::PrivateMode {
    use ansi::NamedPrivateMode as Old;
    let name = match mode {
        PrivateMode::CursorKeys => Old::CursorKeys,
        PrivateMode::ColumnMode => Old::ColumnMode,
        PrivateMode::Origin => Old::Origin,
        PrivateMode::LineWrap => Old::LineWrap,
        PrivateMode::BlinkingCursor => Old::BlinkingCursor,
        PrivateMode::ShowCursor => Old::ShowCursor,
        PrivateMode::ReportMouseClicks => Old::ReportMouseClicks,
        PrivateMode::ReportCellMouseMotion => Old::ReportCellMouseMotion,
        PrivateMode::ReportAllMouseMotion => Old::ReportAllMouseMotion,
        PrivateMode::ReportFocusInOut => Old::ReportFocusInOut,
        PrivateMode::Utf8Mouse => Old::Utf8Mouse,
        PrivateMode::SgrMouse => Old::SgrMouse,
        PrivateMode::AlternateScroll => Old::AlternateScroll,
        PrivateMode::UrgencyHints => Old::UrgencyHints,
        PrivateMode::SwapScreenAndSetRestoreCursor => Old::SwapScreenAndSetRestoreCursor,
        PrivateMode::BracketedPaste => Old::BracketedPaste,
        PrivateMode::SyncUpdate => Old::SyncUpdate,
        PrivateMode::Unknown(number) => return ansi::PrivateMode::Unknown(number),
    };
    ansi::PrivateMode::Named(name)
}

pub(crate) const fn slot(slot: CharsetSlot) -> ansi::CharsetIndex {
    match slot {
        CharsetSlot::G0 => ansi::CharsetIndex::G0,
        CharsetSlot::G1 => ansi::CharsetIndex::G1,
        CharsetSlot::G2 => ansi::CharsetIndex::G2,
        CharsetSlot::G3 => ansi::CharsetIndex::G3,
    }
}

pub(crate) const fn shape(shape: CursorShape) -> ansi::CursorShape {
    match shape {
        CursorShape::Block => ansi::CursorShape::Block,
        CursorShape::Underline => ansi::CursorShape::Underline,
        CursorShape::Beam => ansi::CursorShape::Beam,
    }
}

pub(crate) const fn keyboard(modes: KeyboardModes) -> ansi::KeyboardModes {
    ansi::KeyboardModes::from_bits_truncate(modes.0)
}
