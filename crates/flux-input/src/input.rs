use flux_math::{Point, Scale};

use crate::compose::{Composed, Composing};
use crate::dropped::Dropped;
use crate::key::{KeyInput, Modifiers};
use crate::pointer::{Button, Wheel};

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Key(KeyInput),
    Modifiers(Modifiers),
    // From an input method, in place of the keys it took: what it
    // is putting together, and then what it made.
    Composing(Composing),
    Composed(Composed),
    PointerMoved(Point),
    PointerLeft,
    Button { button: Button, press: Press },
    Wheel(Wheel),
    // One file, let go over the window. Several dragged at once come one
    // after another.
    Dropped(Dropped),
    FocusGained,
    FocusLost,
    // Whether the window can be seen at all: covered, minimized, or not
    // yet on screen counts as hidden.
    Shown,
    Hidden,
    Scale(Scale),
    // The close button; later the menu's Quit and Cmd+Q too. A request:
    // the app may ask first, or say no.
    QuitRequested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    Pressed,
    Released,
}
