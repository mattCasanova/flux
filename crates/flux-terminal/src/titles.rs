use flux_blocks::HiddenBytes;
use flux_screenbuffer::Title;

// Whose the pane's title is. One set while a command runs is that
// command's. One that stood as it began is the shell's own, which a theme
// sets at each prompt and before each command, or an earlier program's.
#[derive(Debug, Default)]
pub(crate) struct Titles {
    now: Option<HiddenBytes>,
    as_it_began: Option<HiddenBytes>,
}

impl Titles {
    pub(crate) fn command_starts(&mut self) {
        self.as_it_began.clone_from(&self.now);
    }

    // The title of the command that runs, if one does, from here on. An
    // editor keeps the title it finds and puts it back as it leaves: that
    // is none of its own, where what it set to the same words is.
    pub(crate) fn told(&mut self, title: Title) -> Option<HiddenBytes> {
        let hidden = |text: String| HiddenBytes::from(text.into_bytes());
        let (title, is_put_back) = match title {
            Title::Set(title) => (title.map(hidden), false),
            Title::PutBack(title) => (title.map(hidden), true),
        };
        self.now.clone_from(&title);
        title.filter(|title| !is_put_back || self.as_it_began.as_ref() != Some(title))
    }
}
