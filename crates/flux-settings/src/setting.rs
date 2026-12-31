use std::borrow::Cow;

use flux_theme::Slot;

use crate::{color, constants};

// One row of the settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Setting {
    TextSize,
    Font,
    AllFonts,
    LineHeight,
    Bold,
    Italic,
    PaddingAcross,
    PaddingDown,
    BoldIsBright,
    InputColor,
    CompletionHidden,
    CursorUnderline,
    CursorBlink,
    RestoreTabs,
    ProgramsCopy,
    Theme,
    // One color of the theme in use.
    Color(Slot),
    SidebarShown,
    SidebarRail,
    SidebarWidth,
    SidebarAnimate,
    FooterShown,
    FooterMuted,
    Scrollback,
    InterfaceSize,
    InterfaceFont,
    InterfaceWeight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub name: &'static str,
    pub rows: &'static [Setting],
}

impl Setting {
    #[must_use]
    pub fn label(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Self::Color(slot) => return Cow::Owned(slot.label()),
            Self::TextSize => constants::TEXT_SIZE,
            Self::Font => constants::FONT,
            Self::AllFonts => constants::ALL_FONTS,
            Self::LineHeight => constants::LINE_HEIGHT,
            Self::Bold => constants::BOLD,
            Self::Italic => constants::ITALIC,
            Self::PaddingAcross => constants::PADDING_ACROSS,
            Self::PaddingDown => constants::PADDING_DOWN,
            Self::BoldIsBright => constants::BOLD_IS_BRIGHT,
            Self::InputColor => constants::INPUT_COLOR,
            Self::CompletionHidden => constants::COMPLETION_HIDDEN,
            Self::CursorUnderline => constants::CURSOR_UNDERLINE,
            Self::CursorBlink => constants::CURSOR_BLINK,
            Self::RestoreTabs => constants::RESTORE_TABS,
            Self::ProgramsCopy => constants::PROGRAMS_COPY,
            Self::Theme => constants::THEME,
            Self::SidebarShown => constants::SIDEBAR_SHOWN,
            Self::SidebarRail => constants::SIDEBAR_RAIL,
            Self::SidebarWidth => constants::SIDEBAR_WIDTH,
            Self::SidebarAnimate => constants::SIDEBAR_ANIMATE,
            Self::FooterShown => constants::FOOTER_SHOWN,
            Self::FooterMuted => constants::FOOTER_MUTED,
            Self::Scrollback => constants::SCROLLBACK,
            Self::InterfaceSize => constants::INTERFACE_SIZE,
            Self::InterfaceFont => constants::INTERFACE_FONT,
            Self::InterfaceWeight => constants::INTERFACE_WEIGHT,
        })
    }

    // The row's second line: what the setting is, in a few words.
    #[must_use]
    pub fn detail(self) -> &'static str {
        match self {
            Self::Color(slot) => color::detail(slot),
            Self::TextSize => constants::TEXT_SIZE_DETAIL,
            Self::Font => constants::FONT_DETAIL,
            Self::AllFonts => constants::ALL_FONTS_DETAIL,
            Self::LineHeight => constants::LINE_HEIGHT_DETAIL,
            Self::Bold => constants::BOLD_DETAIL,
            Self::Italic => constants::ITALIC_DETAIL,
            Self::PaddingAcross => constants::PADDING_ACROSS_DETAIL,
            Self::PaddingDown => constants::PADDING_DOWN_DETAIL,
            Self::BoldIsBright => constants::BOLD_IS_BRIGHT_DETAIL,
            Self::InputColor => constants::INPUT_COLOR_DETAIL,
            Self::CompletionHidden => constants::COMPLETION_HIDDEN_DETAIL,
            Self::CursorUnderline => constants::CURSOR_UNDERLINE_DETAIL,
            Self::CursorBlink => constants::CURSOR_BLINK_DETAIL,
            Self::RestoreTabs => constants::RESTORE_TABS_DETAIL,
            Self::ProgramsCopy => constants::PROGRAMS_COPY_DETAIL,
            Self::Theme => constants::THEME_DETAIL,
            Self::SidebarShown => constants::SIDEBAR_SHOWN_DETAIL,
            Self::SidebarRail => constants::SIDEBAR_RAIL_DETAIL,
            Self::SidebarWidth => constants::SIDEBAR_WIDTH_DETAIL,
            Self::SidebarAnimate => constants::SIDEBAR_ANIMATE_DETAIL,
            Self::FooterShown => constants::FOOTER_SHOWN_DETAIL,
            Self::FooterMuted => constants::FOOTER_MUTED_DETAIL,
            Self::Scrollback => constants::SCROLLBACK_DETAIL,
            Self::InterfaceSize => constants::INTERFACE_SIZE_DETAIL,
            Self::InterfaceFont => constants::INTERFACE_FONT_DETAIL,
            Self::InterfaceWeight => constants::INTERFACE_WEIGHT_DETAIL,
        }
    }
}
