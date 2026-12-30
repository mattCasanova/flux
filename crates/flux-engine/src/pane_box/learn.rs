use flux_paneframe::{Facts, Reply};

use super::{Ask, Keys, PaneBox};

#[expect(
    clippy::multiple_inherent_impl,
    reason = "what a take tells the box is its own file, and pane_box.rs is at the line limit"
)]
impl PaneBox {
    // As a take said. A question has shown its words and reads a line
    // with echo off; the line editor reads keys with canonical mode off.
    pub(crate) fn learn(
        &mut self,
        facts: &Facts,
        replies: Vec<Reply>,
        asks_for_a_line: bool,
        wrote: bool,
    ) {
        for reply in replies {
            self.hears(&reply);
        }
        self.is_open = facts.box_is_open;
        self.prompts_opened = facts.prompts_opened;
        self.prompt_drawn = facts.prompt.is_some();
        self.shell_asks = !self.prompt_drawn && asks_for_a_line && wrote;
        if self.shell_asks {
            self.waits_to_submit = false;
        }
        if self.folder != facts.folder {
            self.folder.clone_from(&facts.folder);
            self.completing.stop();
        }
        // Of a line typed ahead at a prompt nobody saw, the command has only
        // now begun, and an ask due at the last prompt is not due at this.
        // The first prompt is not that: a Tab typed ahead still waits for
        // its answer, and the line is the one that asked.
        if self.handover.is_at(facts.prompts_opened) {
            self.keys = Keys::JustGone;
            self.ask = Ask::None;
            if facts.prompts_opened > 1 {
                self.completing.stop();
            }
        }
        self.note_who_has_the_keys();
        if !self.is_open || self.prompts_opened == 0 || !self.handover.is_to_ask() {
            self.ask = Ask::None;
        } else if self.ask == Ask::None {
            self.ask = Ask::Wanted;
        } else {
            // It is due already.
        }
    }

    fn hears(&mut self, reply: &Reply) {
        let Some(came) = self.handover.replied(reply) else {
            log::debug!(
                "the shell of {:?} replies to what was not sent, and it is dropped",
                self.pane
            );
            return;
        };
        if came.is_taken {
            self.input_box.is_taken();
        }
        if self.input_box.put_in_front(&came.in_front) || came.is_taken {
            self.completing.stop();
        }
    }

    pub(super) fn note_who_has_the_keys(&mut self) {
        if self.has_keys() {
            self.keys = Keys::Here;
            return;
        }
        self.stop_composing();
        self.completing.stop();
        if self.keys == Keys::Here {
            self.keys = Keys::JustGone;
        }
    }
}
