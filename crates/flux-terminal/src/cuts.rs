use flux_blocks::{CommandLine, End, HiddenBytes, Scrollback};
use flux_marks::{MarkKind, ShellMark};
use flux_math::{PaneHeights, RowsTall};
use flux_paneframe::{Replied, Reply};
use flux_screenbuffer::{Feed, ScreenBuffer, Title};

use crate::input_box::BoxHasRoom;
use crate::titles::Titles;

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
    // The shell has taken a line at it: a command starts next, or another
    // prompt, or it reads the rest of the line at a prompt of its own.
    LineTaken,
}

impl Prompt {
    pub(crate) const fn is_drawn_or_being_drawn(self) -> bool {
        matches!(self, Self::Drawing | Self::Open)
    }
}

// Cuts what a program wrote into blocks where its shell's marks say: a
// command's marks take the rows before them off the screen, so what
// comes after begins at the screen's top.
#[derive(Debug, Default)]
pub(crate) struct Cuts {
    // As it was said last, for what is started after.
    folder: Option<HiddenBytes>,
    prompt: Prompt,
    prompts_opened: usize,
    box_has_room: BoxHasRoom,
    // How much taller than for one row the box still is for a line that was
    // taken at it, until that has run or another prompt is there.
    box_stays: RowsTall,
    // Since the last take.
    replies: Vec<Reply>,
    started: Vec<HiddenBytes>,
    names: Option<HiddenBytes>,
    // With the alternate screen in front the main one's rows are out
    // of reach, so what a mark would cut there waits until it is
    // back: a command's end, until the prompt after it.
    owed: Vec<Cut>,
    titles: Titles,
}

#[derive(Clone, Debug)]
enum Cut {
    Start(CommandLine, Option<HiddenBytes>),
    End(End),
    // No cut, but of the command those before it leave running.
    Title(Option<HiddenBytes>),
}

impl Cuts {
    pub(crate) const fn prompt(&self) -> Prompt {
        self.prompt
    }

    pub(crate) const fn prompts_opened(&self) -> usize {
        self.prompts_opened
    }

    pub(crate) const fn box_has_room(&self) -> BoxHasRoom {
        self.box_has_room
    }

    // Nothing but the next prompt gives it back.
    pub(crate) const fn box_loses_its_room(&mut self) {
        if matches!(self.box_has_room, BoxHasRoom::Yes) {
            self.box_has_room = BoxHasRoom::Lost;
        }
    }

    pub(crate) const fn box_stays(&self) -> RowsTall {
        self.box_stays
    }

    pub(crate) const fn box_falls(&mut self) {
        self.box_stays = RowsTall::NONE;
    }

    pub(crate) const fn folder(&self) -> Option<&HiddenBytes> {
        self.folder.as_ref()
    }

    pub(crate) const fn has_news(&self) -> bool {
        !self.replies.is_empty() || !self.started.is_empty() || self.names.is_some()
    }

    pub(crate) fn take_replies(&mut self) -> Vec<Reply> {
        std::mem::take(&mut self.replies)
    }

    pub(crate) fn take_started(&mut self) -> Vec<HiddenBytes> {
        std::mem::take(&mut self.started)
    }

    pub(crate) const fn take_names(&mut self) -> Option<HiddenBytes> {
        self.names.take()
    }

    pub(crate) fn whole(
        &mut self,
        mark: ShellMark,
        heights: PaneHeights,
        feed: &mut Feed<'_>,
        scrollback: &mut Scrollback,
    ) {
        match mark {
            ShellMark::PromptStart => self.prompt_starts(feed, scrollback),
            ShellMark::PromptEnd => self.prompt_ends(feed, scrollback),
            ShellMark::CommandStart(line) => self.command_starts(said(line), feed, scrollback),
            ShellMark::CommandEnd { exit_code, ran_for } => {
                self.command_ends(End::Known { exit_code, ran_for }, feed, scrollback);
            }
            ShellMark::Folder(folder) => self.folder = Some(folder.into_bytes().into()),
            ShellMark::Reply(flux_marks::Reply { to, last, said }) => {
                let said = replied(said);
                if said == Replied::Taken {
                    if self.prompt == Prompt::Open {
                        self.box_stays = heights.box_grows;
                    }
                    self.line_is_taken();
                }
                self.replies.push(Reply { to, last, said });
            }
            ShellMark::LineGoesOn => self.line_goes_on(),
            ShellMark::Names(names) => self.names = Some(names.into_bytes().into()),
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
            Some(MarkKind::PromptEnd) => self.prompt_ends(feed, scrollback),
            Some(MarkKind::CommandStart) => {
                self.command_starts(CommandLine::NotKnown, feed, scrollback);
            }
            Some(MarkKind::CommandEnd) => self.command_ends(End::NotKnown, feed, scrollback),
            Some(MarkKind::Folder) => self.folder = None,
            Some(MarkKind::LineGoesOn) => self.line_goes_on(),
            // What it was to is not known, nor what it said.
            Some(MarkKind::Reply | MarkKind::Names) | None => {}
        }
    }

    // A shell at its prompt is on the main screen. A program that died on
    // the alternate one left it in front, and nothing else would put it
    // back: the prompt would have no header there. No shell inside a
    // program comes here, as none has the nonce.
    fn bring_main_back(&mut self, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        if feed.main_to_front() {
            log::debug!("a prompt starts on the alternate screen: the main one is put back");
            self.main_is_back(feed, scrollback);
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
        self.bring_main_back(feed, scrollback);
        follow_the_prompt(feed.screen(), scrollback);
        if scrollback.running().is_some() {
            self.cut(Cut::End(End::NotKnown), feed, scrollback);
        }
        self.prompt = Prompt::Drawing;
        self.box_falls();
        self.prompt_is_here(feed, scrollback);
    }

    // Its start was missed where none is being drawn: then it is taken
    // to be of one line.
    fn prompt_ends(&mut self, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        if self.prompt == Prompt::Closed {
            self.bring_main_back(feed, scrollback);
            self.prompt_is_here(feed, scrollback);
        }
        self.prompt = Prompt::Open;
        self.box_falls();
        self.prompts_opened += 1;
    }

    const fn line_is_taken(&mut self) {
        if matches!(self.prompt, Prompt::Open) {
            self.prompt = Prompt::LineTaken;
        }
    }

    // The rest of it is read at a prompt too.
    const fn line_goes_on(&mut self) {
        self.box_falls();
        self.line_is_taken();
    }

    // Nothing is taken off the screen for it: its shell may erase what is
    // above it, as a clear from the screen's top does.
    fn prompt_is_here(&mut self, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        self.box_has_room = BoxHasRoom::Yes;
        feed.prompt_starts();
        match feed.screen().lines_above_cursor() {
            Some(above) => scrollback.start_prompt(above, self.folder.clone()),
            None => log::error!(
                "a prompt starts and the main screen is not in front: it has no block, and no header"
            ),
        }
    }

    // A shell at its prompt draws it again on the clear screen and sends
    // no mark: it is a prompt of its own from here, and what was drawn
    // of it before is one that was left.
    pub(crate) fn screen_cleared(&self, screen: &ScreenBuffer, scrollback: &mut Scrollback) {
        if let Some(above) = screen
            .lines_above_prompt()
            .filter(|_| self.prompt != Prompt::Closed)
        {
            scrollback.start_prompt(above, self.folder.clone());
        }
    }

    fn prompt_closes(&mut self, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        follow_the_prompt(feed.screen(), scrollback);
        self.prompt = Prompt::Closed;
        self.box_falls();
        feed.prompt_is_left();
    }

    fn command_starts(
        &mut self,
        line: CommandLine,
        feed: &mut Feed<'_>,
        scrollback: &mut Scrollback,
    ) {
        self.prompt_closes(feed, scrollback);
        self.titles.command_starts();
        if let CommandLine::Said(line) = &line {
            self.started.push(line.clone());
        }
        self.cut(Cut::Start(line, self.folder.clone()), feed, scrollback);
    }

    fn command_ends(&mut self, end: End, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        self.prompt_closes(feed, scrollback);
        self.cut(Cut::End(end), feed, scrollback);
    }

    // The last alone is owed: a program on the alternate screen may set
    // any number.
    pub(crate) fn titled(&mut self, title: Title, scrollback: &mut Scrollback) {
        let title = self.titles.told(title);
        if self.owed.is_empty() {
            scrollback.title_is(title);
            return;
        }
        let _replaced = self.owed.pop_if(|last| matches!(last, Cut::Title(_)));
        self.owed.push(Cut::Title(title));
    }

    fn cut(&mut self, cut: Cut, feed: &mut Feed<'_>, scrollback: &mut Scrollback) {
        // None of these is there with the alternate screen in front. A
        // start leaves the cursor's row, as what is on it may be the
        // command's own already.
        let done = match &cut {
            Cut::Start(line, folder) => feed
                .lift_above_cursor()
                .map(|rows| scrollback.start(&rows, line.clone(), folder.clone())),
            Cut::End(end) => feed.lift_all().map(|rows| scrollback.end(&rows, *end)),
            Cut::Title(title) => {
                scrollback.title_is(title.clone());
                Some(())
            }
        };
        if done.is_none() {
            self.owed.push(cut);
        }
    }
}

// The screen knows where its shell's prompt is, wherever that is drawn
// again, and no mark says so.
pub(crate) fn follow_the_prompt(screen: &ScreenBuffer, scrollback: &mut Scrollback) {
    if let Some(above) = screen.lines_above_prompt() {
        scrollback.prompt_is_at(above);
    }
}

fn said(line: flux_marks::CommandLine) -> CommandLine {
    match line {
        flux_marks::CommandLine::Said(line) => CommandLine::Said(line.into_bytes().into()),
        flux_marks::CommandLine::TooLong => CommandLine::TooLong,
        flux_marks::CommandLine::NotSaid => CommandLine::NotKnown,
    }
}

fn replied(said: flux_marks::Replied) -> Replied {
    match said {
        flux_marks::Replied::Line(line) => Replied::Line(line.into_bytes().into()),
        flux_marks::Replied::LineTooLong => Replied::LineTooLong,
        flux_marks::Replied::Taken => Replied::Taken,
        flux_marks::Replied::Cut => Replied::Cut,
        flux_marks::Replied::NotAtAPrompt => Replied::NotAtAPrompt,
    }
}

#[cfg(test)]
mod tests {
    use flux_blocks::{CommandLine, End, HiddenBytes, Scrollback};
    use flux_screenbuffer::Title;

    use super::{Cut, Cuts};

    // A program that died on the alternate screen, and then a file that
    // sets one title after another there.
    #[test]
    fn of_any_number_of_titles_set_while_a_cut_is_owed_the_last_alone_is_kept() {
        let mut scrollback = Scrollback::new(1);
        scrollback.start(&[], CommandLine::NotKnown, None);
        let mut cuts = Cuts {
            owed: vec![Cut::End(End::NotKnown)],
            ..Cuts::default()
        };
        for number in 0..1_000_u16 {
            cuts.titled(Title::Set(Some(number.to_string())), &mut scrollback);
        }
        let last = HiddenBytes::from(b"999".to_vec());
        assert!(
            matches!(&*cuts.owed, [Cut::End(_), Cut::Title(Some(title))] if *title == last),
            "{:?}",
            cuts.owed
        );
        let runs = scrollback.running().expect("its end is owed");
        assert_eq!(runs.title, None, "none of them is the first one's");
        // One for each command, where another started there.
        cuts.owed.push(Cut::Start(CommandLine::NotKnown, None));
        for _ in 0..3_u8 {
            cuts.titled(Title::Set(None), &mut scrollback);
        }
        assert_eq!(cuts.owed.len(), 4);
    }
}
