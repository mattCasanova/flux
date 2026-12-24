// The marks a shell's script sends, each an OSC (`ESC ]`, the payload,
// then BEL or `ESC \`). NONCE is the pane's, 32 hex digits:
//
//   133;A;flux=NONCE;COUNT                    a prompt starts
//   133;B;flux=NONCE;COUNT                    it ends; typing starts
//   133;C;flux=NONCE;line=LINE;COUNT          a command starts
//   133;C;flux=NONCE;line-too-long;COUNT      its line is over 64 KiB
//   133;C;flux=NONCE;COUNT                    its line is not known
//   133;D;CODE;flux=NONCE;ms=TIME;COUNT       it ended
//   133;D;CODE;flux=NONCE;COUNT               the shell has no clock
//   133;F;flux=NONCE;folder=FOLDER;COUNT      the shell's folder
//
// The parts come in this order and no other. In LINE and FOLDER a
// byte that is not printable ASCII, a `%` and a `;` are each sent as
// `%` and two hex digits, in either case; any other byte may be. CODE
// is a whole number, which zsh lets be negative. TIME is whole
// milliseconds.
//
// COUNT is how many bytes of the payload are before it, from the
// `133` to the last `;`, with no zero in front: `${#mark}` of a mark
// built so far. What a background job prints, or a key echoed, can
// land in the middle of a mark, and the parser hands that on as part
// of it, as it hands on a mark cut short as if it were whole. Then
// the count does not match, wherever it fell. In the signature it
// falls on what makes the payload Flux's, which is then forged, or no
// mark: missed, and never misread.
//
// How this grows: the script and this reader ship as one, and a
// script's folder is named by a hash of what is in it, so two versions
// of Flux whose scripts differ never share one. A far machine is sent this Flux's own. So the
// grammar may change with no word to anyone. Were an old reader ever
// to meet a new script, a key of another name (`flux2=`) would be no
// mark to it. The line a shell has not run yet, which it will hand
// back when asked, will be a new kind.

use std::str::{self, FromStr};
use std::time::Duration;

use crate::constants::{
    BETWEEN_PARTS, COMMAND_END, COMMAND_START, FOLDER, FOLDER_IS, LINE_IS, LINE_TOO_LONG,
    MOST_BYTES, PROMPT_END, PROMPT_START, ROOT, RUN_TIME_IS, SHELL_MARK, SIGNATURE_IS,
};
use crate::encoding::unescaped;
use crate::error::{Fault, MarkError};
use crate::mark::{CommandLine, MarkKind, ShellBytes, ShellMark};
use crate::nonce::Nonce;

// None is an OSC that does not say it is Flux's: another OSC, or a
// mark of a shell Flux did not start. An error is one that does say
// so and cannot be read. The signature is looked at before anything
// else is, so of a payload that is not signed nothing more is told.
pub fn read(payload: &[u8], nonce: &Nonce) -> Result<Option<ShellMark>, MarkError> {
    let Some(mark) = payload.strip_prefix(SHELL_MARK) else {
        return Ok(None);
    };
    let parts: Vec<&[u8]> = mark.split(|byte| *byte == BETWEEN_PARTS).collect();
    let signed = parts.iter().enumerate().find_map(|(place, part)| {
        let signature = part.strip_prefix(SIGNATURE_IS)?;
        Some((parts.get(..place)?, signature, parts.get(place + 1..)?))
    });
    let Some((before, signature, after)) = signed else {
        return Ok(None);
    };
    if !nonce.is(signature) {
        return Err(MarkError::Forged);
    }
    let kind = before.first().copied().and_then(kind_of);
    signed_mark(payload.len(), kind, before, after)
        .map(Some)
        .map_err(|why| MarkError::Broken { kind, why })
}

const fn kind_of(letter: &[u8]) -> Option<MarkKind> {
    match letter {
        PROMPT_START => Some(MarkKind::PromptStart),
        PROMPT_END => Some(MarkKind::PromptEnd),
        COMMAND_START => Some(MarkKind::CommandStart),
        COMMAND_END => Some(MarkKind::CommandEnd),
        FOLDER => Some(MarkKind::Folder),
        _ => None,
    }
}

// What is before the signature and what is after it, of a payload of
// so many bytes.
fn signed_mark(
    length: usize,
    kind: Option<MarkKind>,
    before: &[&[u8]],
    after: &[&[u8]],
) -> Result<ShellMark, Fault> {
    let [said @ .., count] = after else {
        return Err(Fault::NotAsSent);
    };
    if *count != (length - count.len()).to_string().as_bytes() {
        return Err(Fault::NotAsSent);
    }
    let kind = kind.ok_or(Fault::UnknownKind)?;
    match (kind, before, said) {
        (MarkKind::PromptStart, [_], []) => Ok(ShellMark::PromptStart),
        (MarkKind::PromptEnd, [_], []) => Ok(ShellMark::PromptEnd),
        (MarkKind::CommandStart, [_], _) => line(said).map(ShellMark::CommandStart),
        (MarkKind::CommandEnd, [_, exit_code], _) => command_end(exit_code, said),
        (MarkKind::Folder, [_], [part]) => folder(part).map(ShellMark::Folder),
        (
            MarkKind::PromptStart
            | MarkKind::PromptEnd
            | MarkKind::CommandStart
            | MarkKind::CommandEnd
            | MarkKind::Folder,
            _,
            _,
        ) => Err(Fault::WrongParts),
    }
}

fn line(said: &[&[u8]]) -> Result<CommandLine, Fault> {
    let escaped = match said {
        [] => return Ok(CommandLine::NotSaid),
        [LINE_TOO_LONG] => return Ok(CommandLine::TooLong),
        [part] => part.strip_prefix(LINE_IS).ok_or(Fault::WrongParts)?,
        _ => return Err(Fault::WrongParts),
    };
    let bytes = unescaped(escaped)?;
    Ok(if bytes.len() > MOST_BYTES {
        CommandLine::TooLong
    } else {
        CommandLine::Said(ShellBytes::new(bytes))
    })
}

fn command_end(exit_code: &[u8], said: &[&[u8]]) -> Result<ShellMark, Fault> {
    let run_time = match said {
        [] => None,
        [part] => Some(part.strip_prefix(RUN_TIME_IS).ok_or(Fault::WrongParts)?),
        _ => return Err(Fault::WrongParts),
    };
    let exit_code = number(exit_code).ok_or(Fault::NoExitCode)?;
    let ran_for = run_time
        .map(|time| number(time).ok_or(Fault::NoRunTime))
        .transpose()?
        .map(Duration::from_millis);
    Ok(ShellMark::CommandEnd { exit_code, ran_for })
}

fn folder(part: &[u8]) -> Result<ShellBytes, Fault> {
    let escaped = part.strip_prefix(FOLDER_IS).ok_or(Fault::WrongParts)?;
    let bytes = unescaped(escaped)?;
    if bytes.first() != Some(&ROOT) {
        return Err(Fault::NotFromTheRoot);
    }
    if bytes.len() > MOST_BYTES {
        return Err(Fault::FolderTooLong);
    }
    Ok(ShellBytes::new(bytes))
}

// Rust reads a number with a plus before it, which no shell writes.
fn number<N: FromStr>(written: &[u8]) -> Option<N> {
    str::from_utf8(written)
        .ok()
        .filter(|text| !text.starts_with('+'))
        .and_then(|text| text.parse().ok())
}
