use flux_keys::Asked;
use flux_paneframe::{Modes, Screen};

// Where a turn of the wheel over a pane goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WheelGoes {
    // The main screen is in front: the view goes through the lines
    // kept above it, whatever the program asked of the mouse.
    ThroughTheLinesKept,
    // The alternate screen keeps no lines. Its program asked to be
    // told of the mouse.
    ToTheProgramAsTheMouse,
    // It asked for no mouse, and the wheel is the arrows that move
    // it, which is so until a program says otherwise (mode 1007).
    ToTheProgramAsArrows,
    // It asked for no mouse and for no arrows.
    Nowhere,
}

// What a program asked, as what is made of it here: what a key is
// turned into bytes by, where the wheel goes, whether a paste goes
// in its marks, and whether the program is told of the keyboard
// gained and lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Asks {
    pub(crate) keys: Asked,
    pub(crate) wheel: WheelGoes,
    pub(crate) marked_paste: bool,
    pub(crate) focus_reports: bool,
}

// Every field of `Modes` is named, so one it gains stops the build
// here.
pub(crate) const fn read(modes: Modes) -> Asks {
    let Modes {
        app_cursor,
        in_front,
        mouse_reports,
        alternate_scroll,
        bracketed_paste,
        focus_reports,
    } = modes;
    let keys = Asked {
        app_cursor,
        // The Kitty protocol's three stay off until the screen lets
        // a program turn them on (step T6c): until then a program
        // that asks whether Flux speaks it gets no answer, and sends
        // none of this.
        tell_apart: false,
        all_keys: false,
        with_text: false,
    };
    let wheel = match (in_front, mouse_reports, alternate_scroll) {
        (Screen::Main, _, _) => WheelGoes::ThroughTheLinesKept,
        (Screen::Alternate, true, _) => WheelGoes::ToTheProgramAsTheMouse,
        (Screen::Alternate, false, true) => WheelGoes::ToTheProgramAsArrows,
        (Screen::Alternate, false, false) => WheelGoes::Nowhere,
    };
    Asks {
        keys,
        wheel,
        marked_paste: bracketed_paste,
        focus_reports,
    }
}
