use flux_core_screenbuffer::{Answer, ScreenBuffer as Core};
use flux_math::PixelSize;

use crate::constants::{PIXELS_ANSWER_BEGINS, PIXELS_ANSWER_ENDS, PIXELS_NOT_KNOWN};

// What a program is answered, as the bytes its PTY is written. The
// core words each answer but the screen's size in pixels, which
// only whoever draws knows: that one is worded here, so that a
// program reads one size whichever way it asks.
pub(crate) struct Answers {
    pixels: PixelSize,
}

// The title a program has set, or put back: none where it took its
// title away, or set one of no characters.
pub(crate) struct TitleNow {
    pub(crate) title: Option<String>,
}

impl TitleNow {
    pub(crate) fn of(core: &Core) -> Self {
        Self {
            title: core
                .title()
                .filter(|title| !title.is_empty())
                .map(str::to_owned),
        }
    }
}

impl Answers {
    pub(crate) const fn new() -> Self {
        Self {
            pixels: PIXELS_NOT_KNOWN,
        }
    }

    pub(crate) const fn pixels_are(&mut self, screen: PixelSize) {
        self.pixels = screen;
    }

    // Each answer the core has for its program since they were last
    // taken, in the order they were asked for. A color asked for is
    // not answered: Flux has no palette to answer from yet, and a
    // program that is not answered takes the terminal's as unknown.
    pub(crate) fn take(&self, core: &mut Core) -> Vec<Vec<u8>> {
        core.take_answers()
            .into_iter()
            .filter_map(|answer| match answer {
                Answer::Bytes(bytes) => Some(bytes.into_bytes()),
                Answer::SizeInPixels => Some(self.pixels_answer()),
                Answer::Color { .. } => None,
            })
            .collect()
    }

    fn pixels_answer(&self) -> Vec<u8> {
        let PixelSize { width, height } = self.pixels;
        format!("{PIXELS_ANSWER_BEGINS}{height};{width}{PIXELS_ANSWER_ENDS}").into_bytes()
    }
}
