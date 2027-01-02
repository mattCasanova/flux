use flux_paneframe::Modes;
use flux_screenbuffer::{Mouse, Screen, ScreenBuffer};

// The screen says what a program asked for in a type of its own, and a
// pane's frame in another, so that neither crate names the other: one is
// turned into the other here, every field by name, so one the screen
// comes to tell stops the build here and is not left unsaid.
pub(crate) const fn of(screen: &ScreenBuffer) -> Modes {
    let flux_screenbuffer::Modes {
        app_cursor,
        in_front,
        mouse,
        mouse_sgr,
        alternate_scroll,
        bracketed_paste,
        focus_reports,
    } = screen.modes();
    Modes {
        app_cursor,
        in_front: match in_front {
            Screen::Main => flux_paneframe::Screen::Main,
            Screen::Alternate => flux_paneframe::Screen::Alternate,
        },
        mouse: match mouse {
            Mouse::NotAsked => flux_paneframe::Mouse::NotAsked,
            Mouse::Presses => flux_paneframe::Mouse::Presses,
            Mouse::Drags => flux_paneframe::Mouse::Drags,
            Mouse::Moves => flux_paneframe::Mouse::Moves,
        },
        mouse_sgr,
        alternate_scroll,
        bracketed_paste,
        focus_reports,
    }
}
