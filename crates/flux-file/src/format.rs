use toml::Table;

// Turns a file written for one version into the next one's: renames a
// key, moves a value. A setting it does not touch takes its default
// from the reader, as any missing one does.
pub type Migration = fn(&mut Table);

// What a kind of file (the settings, a theme) says of itself. Its
// current version is not written here: it is one more than there are
// migrations, so the two cannot disagree.
#[derive(Clone, Copy, Debug)]
pub struct Format {
    // In order: the first turns version 1 into 2.
    pub migrations: &'static [Migration],
    pub max_bytes: u64,
}

impl Format {
    #[must_use]
    pub const fn current(&self) -> usize {
        self.migrations.len().saturating_add(1)
    }
}

#[cfg(test)]
mod tests {
    use toml::Table;

    use super::Format;

    #[test]
    fn a_format_with_no_migrations_is_at_version_1_and_each_adds_one() {
        fn nothing(_: &mut Table) {}
        let first = Format {
            migrations: &[],
            max_bytes: 0,
        };
        let third = Format {
            migrations: &[nothing, nothing],
            max_bytes: 0,
        };
        assert_eq!(first.current(), 1);
        assert_eq!(third.current(), 3);
    }
}
