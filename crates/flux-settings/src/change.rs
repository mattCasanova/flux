use flux_color::Color;
use flux_config::{Config, CursorStyle, FontStyle, FontWeight, UiWeight, rows};
use flux_theme::Slot;

use crate::color;
use crate::has::Has;
use crate::setting::Setting;

// One setting set to one value: what is put on the running window and
// written to the settings file. Each holds a value of its setting's own
// kind, so none can be made that its setting does not take.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    TextSize(f32),
    Font(String),
    AllFonts(bool),
    LineHeight(f32),
    Bold(bool),
    Italic(bool),
    PaddingAcross(f32),
    PaddingDown(f32),
    BoldIsBright(bool),
    InputColor(bool),
    CompletionHidden(bool),
    CursorUnderline(bool),
    CursorBlink(bool),
    RestoreTabs(bool),
    ProgramsCopy(bool),
    // By the name the settings file takes.
    Theme(String),
    // A color of the theme in use: written in a theme's file, and in no
    // line of the settings file.
    Color(Slot, Color),
    SidebarShown(bool),
    SidebarRail(bool),
    SidebarWidth(f32),
    SidebarAnimate(bool),
    FooterShown(bool),
    FooterMuted(bool),
    Scrollback(u32),
    InterfaceSize(f32),
    // By its family's name. None at all is the system's own.
    InterfaceFont(String),
    InterfaceWeight(UiWeight),
}

impl Change {
    #[must_use]
    pub const fn setting(&self) -> Setting {
        match self {
            Self::TextSize(_) => Setting::TextSize,
            Self::Font(_) => Setting::Font,
            Self::AllFonts(_) => Setting::AllFonts,
            Self::LineHeight(_) => Setting::LineHeight,
            Self::Bold(_) => Setting::Bold,
            Self::Italic(_) => Setting::Italic,
            Self::PaddingAcross(_) => Setting::PaddingAcross,
            Self::PaddingDown(_) => Setting::PaddingDown,
            Self::BoldIsBright(_) => Setting::BoldIsBright,
            Self::InputColor(_) => Setting::InputColor,
            Self::CompletionHidden(_) => Setting::CompletionHidden,
            Self::CursorUnderline(_) => Setting::CursorUnderline,
            Self::CursorBlink(_) => Setting::CursorBlink,
            Self::RestoreTabs(_) => Setting::RestoreTabs,
            Self::ProgramsCopy(_) => Setting::ProgramsCopy,
            Self::Theme(_) => Setting::Theme,
            Self::Color(slot, _) => Setting::Color(*slot),
            Self::SidebarShown(_) => Setting::SidebarShown,
            Self::SidebarRail(_) => Setting::SidebarRail,
            Self::SidebarWidth(_) => Setting::SidebarWidth,
            Self::SidebarAnimate(_) => Setting::SidebarAnimate,
            Self::FooterShown(_) => Setting::FooterShown,
            Self::FooterMuted(_) => Setting::FooterMuted,
            Self::Scrollback(_) => Setting::Scrollback,
            Self::InterfaceSize(_) => Setting::InterfaceSize,
            Self::InterfaceFont(_) => Setting::InterfaceFont,
            Self::InterfaceWeight(_) => Setting::InterfaceWeight,
        }
    }

    // The settings as they are once the change is made.
    pub fn put_in(&self, config: &mut Config) {
        match self {
            Self::TextSize(size) => config.font.size = *size,
            Self::Font(family) => config.font.family.clone_from(family),
            Self::AllFonts(on) => config.ui.all_fonts = *on,
            Self::LineHeight(height) => config.font.line_height = *height,
            Self::Bold(on) => config.font.weight = weight(*on),
            Self::Italic(on) => config.font.style = style(*on),
            Self::PaddingAcross(points) => config.window.padding.across = *points,
            Self::PaddingDown(points) => config.window.padding.down = *points,
            Self::BoldIsBright(on) => config.theme.bold_is_bright = *on,
            Self::InputColor(on) => config.input.color = *on,
            Self::CompletionHidden(on) => config.completion.show_hidden = *on,
            Self::CursorUnderline(on) => config.cursor.style = cursor(*on),
            Self::CursorBlink(on) => config.cursor.blink = *on,
            Self::RestoreTabs(on) => config.session.restore = *on,
            Self::ProgramsCopy(on) => config.terminal.osc52_write = *on,
            Self::Theme(name) => config.theme.name = Some(name.clone()),
            // No setting: the theme's file holds it.
            Self::Color(..) => {}
            Self::SidebarShown(on) => config.sidebar.shown = *on,
            Self::SidebarRail(on) => config.sidebar.rail = *on,
            Self::SidebarWidth(points) => config.sidebar.width = *points,
            Self::SidebarAnimate(on) => config.sidebar.animate = *on,
            Self::FooterShown(on) => config.footer.show = *on,
            Self::FooterMuted(on) => config.footer.muted = *on,
            Self::Scrollback(lines) => config.scrollback.lines = *lines,
            Self::InterfaceSize(points) => config.ui.font_size = *points,
            Self::InterfaceFont(family) => config.ui.font_family.clone_from(family),
            Self::InterfaceWeight(weight) => config.ui.font_weight = *weight,
        }
    }

    // Whether the window has it already, so there is nothing to do or to
    // write.
    #[must_use]
    pub fn is_had(&self, has: &Has) -> bool {
        if let Self::Color(slot, color) = self {
            return color::is_had(*slot, *color, has);
        }
        let mut after = has.config.clone();
        self.put_in(&mut after);
        after == has.config
    }

    // The line of the settings file the change is written as. None for a
    // color, which is a line of its theme's file.
    #[must_use]
    pub fn line(&self) -> Option<flux_config::Change> {
        Some(match self {
            Self::Color(..) => return None,
            Self::TextSize(size) => rows::FONT_SIZE.set_to(*size),
            Self::Font(family) => rows::FONT_FAMILY.set_to(family),
            Self::AllFonts(on) => rows::UI_ALL_FONTS.set_to(*on),
            Self::LineHeight(height) => rows::FONT_LINE_HEIGHT.set_to(*height),
            Self::Bold(on) => rows::FONT_WEIGHT.set_to(weight(*on)),
            Self::Italic(on) => rows::FONT_STYLE.set_to(style(*on)),
            Self::PaddingAcross(points) => rows::WINDOW_PADDING_HORIZONTAL.set_to(*points),
            Self::PaddingDown(points) => rows::WINDOW_PADDING_VERTICAL.set_to(*points),
            Self::BoldIsBright(on) => rows::THEME_BOLD_IS_BRIGHT.set_to(*on),
            Self::InputColor(on) => rows::INPUT_COLOR.set_to(*on),
            Self::CompletionHidden(on) => rows::COMPLETION_SHOW_HIDDEN.set_to(*on),
            Self::CursorUnderline(on) => rows::CURSOR_STYLE.set_to(cursor(*on)),
            Self::CursorBlink(on) => rows::CURSOR_BLINK.set_to(*on),
            Self::RestoreTabs(on) => rows::SESSION_RESTORE.set_to(*on),
            Self::ProgramsCopy(on) => rows::TERMINAL_OSC52_WRITE.set_to(*on),
            Self::Theme(name) => rows::THEME_NAME.set_to(name),
            Self::SidebarShown(on) => rows::SIDEBAR_VISIBLE.set_to(*on),
            Self::SidebarRail(on) => rows::SIDEBAR_RAIL.set_to(*on),
            Self::SidebarWidth(points) => rows::SIDEBAR_WIDTH.set_to(*points),
            Self::SidebarAnimate(on) => rows::SIDEBAR_ANIMATE.set_to(*on),
            Self::FooterShown(on) => rows::FOOTER_SHOW.set_to(*on),
            Self::FooterMuted(on) => rows::FOOTER_MUTED.set_to(*on),
            Self::Scrollback(lines) => rows::SCROLLBACK_LINES.set_to(*lines),
            Self::InterfaceSize(points) => rows::UI_FONT_SIZE.set_to(*points),
            Self::InterfaceFont(family) => rows::UI_FONT_FAMILY.set_to(family),
            Self::InterfaceWeight(weight) => rows::UI_FONT_WEIGHT.set_to(*weight),
        })
    }
}

const fn weight(bold: bool) -> FontWeight {
    if bold {
        FontWeight::Bold
    } else {
        FontWeight::Normal
    }
}

const fn style(italic: bool) -> FontStyle {
    if italic {
        FontStyle::Italic
    } else {
        FontStyle::Normal
    }
}

const fn cursor(underline: bool) -> CursorStyle {
    if underline {
        CursorStyle::Underline
    } else {
        CursorStyle::Block
    }
}
