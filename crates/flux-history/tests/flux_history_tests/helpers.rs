use flux_history::Entry;

pub(crate) type Ran<'a> = (&'a str, Option<u64>);

pub(crate) fn entry((command, at): Ran<'_>) -> Entry {
    Entry::of(command.as_bytes().to_vec(), at).unwrap_or_else(|| panic!("{command:?} is kept"))
}

pub(crate) fn entries(ran: &[Ran<'_>]) -> Vec<Entry> {
    ran.iter().copied().map(entry).collect()
}

// With no times.
pub(crate) fn untimed(commands: &str) -> Vec<Entry> {
    commands
        .split_whitespace()
        .map(|command| entry((command, None)))
        .collect()
}

pub(crate) fn said(entries: &[Entry]) -> Vec<Ran<'_>> {
    entries
        .iter()
        .map(|entry| (entry.command(), entry.at()))
        .collect()
}
