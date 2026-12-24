use flux_blocks::{CommandLine, End, HiddenBytes, Scrollback};
use flux_cells::Row;
use flux_marks::{MarkKind, ShellMark};
use flux_screenbuffer::Feed;

// Whether the shell's prompt is there to be typed at, as its marks
// say it. Which row it is on is the screen's to say, as a shell draws
// its prompt again with no mark (`Feed::prompt_starts`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Prompt {
    // A command runs, or the shell has sent no prompt's mark yet.
    #[default]
    Closed,
    // The shell is drawing it.
    Drawing,
    // It is drawn, and what is typed goes to it.
    Open,
}

// Cuts what a program wrote into blocks where its shell's marks say:
// each mark takes the rows before it off the screen, so what comes
// after it begins at the screen's top.
#[derive(Debug, Default)]
pub(crate) struct Cuts {
    // For the commands started after it was said.
    folder: Option<HiddenBytes>,
    prompt: Prompt,
    // With the alternate screen in front the main one's rows are out
    // of reach, so what a mark would cut there waits until it is
    // back: one or two for each command run meanwhile.
    owed: Vec<Cut>,
}

#[derive(Clone, Debug)]
enum Cut {
    Start(CommandLine, Option<HiddenBytes>),
    End(End),
}

impl Cuts {
    pub(crate) const fn prompt(&self) -> Prompt {
        self.prompt
    }

    pub(crate) fn whole(
        &mut self,
        mark: ShellMark,
        feed: &mut Feed<'_>,
        scrollback: &mut Scrollback,
    ) {
        match mark {
            ShellMark::PromptStart => self.prompt_starts(feed, scrollback),
            ShellMark::PromptEnd => self.prompt_ends(feed),
            ShellMark::CommandStart(line) => self.command_starts(said(line), feed, scrollback),
            ShellMark::CommandEnd { exit_code, ran_for } => {
                self.command_ends(End::Known { exit_code, ran_for }, feed, scrollback);
            }
            ShellMark::Folder(folder) => self.folder = Some(folder.into_bytes().into()),
        }
    }

    // A mark that could not be read still says what happened, and not
    // what with.
    pub(crate) fn broken(
        &mut self,
        kind: Option<MarkKind>,
        feed: &mut Feed<'_>,
        scrollback: &mut Scrollback,
    ) {
        match kind {
            Some(MarkKind::PromptStart) => self.prompt_starts(feed, scrollback),
            Some(MarkKind::PromptEnd) => self.prompt_ends(feed),
            Some(MarkKind::CommandStart) => {
                self.command_starts(CommandLine::NotKnown, feed, scrollback);
            }
            Some(MarkKind::CommandEnd) => self.command_ends(End::NotKnown, feed, scrollback),
            Some(MarkKind::Folder) => self.folder = None,
            None => {}
        }
    }

    // The main screen is in front again, as it was left.
    pub(crate) fn main_is_back(&mut self, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        for cut in std::mem::take(&mut self.owed) {
            self.cut(cut, feed, scrollback);
        }
    }

    // A shell at its prompt runs no command: one that still does here
    // has lost its end mark.
    fn prompt_starts(&mut self, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        let runs = match self.owed.last() {
            Some(last) => matches!(last, Cut::Start(..)),
            None => scrollback.is_running(),
        };
        if runs {
            self.cut(Cut::End(End::NotKnown), feed, scrollback);
        }
        self.prompt = Prompt::Drawing;
        feed.prompt_starts();
    }

    // Its start was missed where none is being drawn: then it is taken
    // to be of one line.
    fn prompt_ends(&mut self, feed: &mut Feed<'_>) {
        if self.prompt == Prompt::Closed {
            feed.prompt_starts();
        }
        self.prompt = Prompt::Open;
    }

    const fn prompt_closes(&mut self, feed: &mut Feed<'_>) {
        self.prompt = Prompt::Closed;
        feed.prompt_is_left();
    }

    fn command_starts(
        &mut self,
        line: CommandLine,
        feed: &mut Feed<'_>,
        scrollback: &mut Scrollback,
    ) {
        self.prompt_closes(feed);
        self.cut(Cut::Start(line, self.folder.clone()), feed, scrollback);
    }

    fn command_ends(&mut self, end: End, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        self.prompt_closes(feed);
        self.cut(Cut::End(end), feed, scrollback);
    }

    fn cut(&mut self, cut: Cut, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        let Some(rows) = rows_before(&cut, feed) else {
            self.owed.push(cut);
            return;
        };
        match cut {
            Cut::Start(line, folder) => scrollback.start(&rows, line, folder),
            Cut::End(end) => scrollback.end(&rows, end),
        }
    }
}

// A start leaves the cursor's row on the screen, as what is on it may
// be the command's own already. None on the alternate screen.
fn rows_before(cut: &Cut, feed: &mut Feed<'_>) -> Option<Vec<Row>> {
    match cut {
        Cut::Start(..) => feed.lift_above_cursor(),
        Cut::End(_) => feed.lift_all(),
    }
}

fn said(line: flux_marks::CommandLine) -> CommandLine {
    match line {
        flux_marks::CommandLine::Said(line) => CommandLine::Said(line.into_bytes().into()),
        flux_marks::CommandLine::TooLong => CommandLine::TooLong,
        flux_marks::CommandLine::NotSaid => CommandLine::NotKnown,
    }
}
