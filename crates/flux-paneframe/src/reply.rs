use flux_blocks::HiddenBytes;

// What became of a thing sent to the shell: a line to run, or an ask for
// what lies on its line. Each has one, and they come in the order those
// were sent: so one to a later number says that what was sent before it and
// has none never came, or that its reply was broken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    // The number it was sent with. Whoever sent it knows that, and drops a
    // reply to any other. None where it was cut short of its number.
    pub to: Option<u32>,
    // The number of the line the shell took last. None where it has taken
    // none. It settles a line whose own reply never came.
    pub last: Option<u32>,
    pub said: Replied,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replied {
    // What lay on the shell's line, which is empty since: typed before its
    // prompt was there, or put there by the shell. Empty where none did.
    Line(HiddenBytes),
    // It lies on the shell's line still.
    LineTooLong,
    // The shell has the line it was sent, and reads it next. Until this
    // whoever sent it keeps it.
    Taken,
    // It did not come whole, and nothing was done.
    Cut,
    // The shell reads something else than a command, and nothing was done.
    NotAtAPrompt,
}
