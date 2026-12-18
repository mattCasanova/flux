//! What a row offers to change a value. The renderer draws it. The
//! caller says what a press means.

use crate::Color;

/// What a row offers to change its value.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Control {
    /// Nothing to change: a row that only says something.
    #[default]
    None,
    /// On or off.
    Toggle(bool),
    /// A number with a button either side to lower and raise it.
    Stepper(String),
    /// A stepper whose number is being typed over: a field between
    /// its buttons. `selected` marks all of `value`, which the next
    /// key typed replaces.
    StepperTyping {
        /// The text in the field.
        value: String,
        /// Whether all of it is selected.
        selected: bool,
    },
    /// One of a list; a press moves to the next.
    Choice(String),
    /// Free text. `editing` shows a text cursor after it.
    Text {
        /// The text in the field.
        value: String,
        /// Whether it is being typed into.
        editing: bool,
    },
    /// Something to do, not a value.
    Button(String),
    /// A color: a swatch and its hex code, which can be typed over.
    Swatch {
        /// The color the swatch is filled with.
        color: Color,
        /// The text in the field beside it: the color's hex code, or
        /// what has been typed over it.
        hex: String,
        /// Whether `hex` is being typed over: shows a text cursor after it.
        editing: bool,
    },
}
