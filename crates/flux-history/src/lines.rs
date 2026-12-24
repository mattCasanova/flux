use crate::constants::TIMED;

// Whether bytes read of a file are from its start, or from wherever a bound
// on how much is read fell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begins {
    AtTheStart,
    Anywhere,
}

// Its whole lines: the last may be half written, by a shell that is not done
// or by one that was stopped, and half a command is another command. Where
// the bytes begin anywhere the first command is left out too, as it may be
// the end of one: `goes_on` says whether a line has more of it under it.
pub(crate) fn whole(
    bytes: &[u8],
    begins: Begins,
    goes_on: fn(&[u8]) -> bool,
) -> impl Iterator<Item = &[u8]> {
    let end = bytes.iter().rposition(|byte| *byte == b'\n');
    let lines = end
        .and_then(|end| bytes.get(..end))
        .into_iter()
        .flat_map(|whole| whole.split(|byte| *byte == b'\n'));
    let mut is_left_out = begins == Begins::Anywhere;
    lines.filter(move |line| {
        let this = is_left_out;
        is_left_out = is_left_out && goes_on(line);
        !this
    })
}

// When a line says its command ran, and the command.
pub(crate) fn timed(line: &[u8]) -> Option<(u64, &[u8])> {
    let (at, rest) = parted(line.strip_prefix(TIMED)?, b':')?;
    let (_took, command) = parted(rest, b';')?;
    let at = str::from_utf8(at).ok()?.trim().parse().ok()?;
    Some((at, command))
}

fn parted(line: &[u8], by: u8) -> Option<(&[u8], &[u8])> {
    let at = line.iter().position(|byte| *byte == by)?;
    let (before, rest) = line.split_at_checked(at)?;
    Some((before, rest.get(1..)?))
}
