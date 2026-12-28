use crate::color_question::Answer;
use crate::constants::STATUS_ANSWER;
use crate::status::Asked;

// What a feed gives back: the bytes to write to the program, in the
// order they came.
//
// Nothing of a program's goes back to it: its shell would read that
// as typed, and run it. So this takes three things and no fourth. One
// is what the screen answers by itself. Another is an `Answer`,
// which only `color_question` can make, and makes of a palette and
// never of a payload. The last is that a program `Asked` whether its
// status is listened to, which only `status` can say, and is answered
// with words that are fixed. Whatever else is read of an OSC (a title, a
// copy) is no answer: it is told to whoever holds the terminal, as
// a value of its own, and never comes this way. Only
// the loop of `feed` holds this, and no function it hands a
// program's bytes to is handed it.
#[derive(Debug, Default)]
pub(crate) struct Answers {
    bytes: Vec<u8>,
}

impl Answers {
    pub(crate) fn screen_answered(&mut self, reply: Vec<u8>) {
        self.bytes.extend(reply);
    }

    pub(crate) fn colors_answered(&mut self, answers: Vec<Answer>) {
        for answer in answers {
            self.bytes.extend(answer.into_bytes());
        }
    }

    pub(crate) fn status_is_listened_to(&mut self, _asked: Asked) {
        self.bytes.extend(STATUS_ANSWER.as_bytes());
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}
