// One line of a column of the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line<'a> {
    Heading(&'a str),
    // What a key does, and the key.
    Row(&'a str, &'a str),
    Blank,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Section {
    pub(super) heading: &'static str,
    pub(super) rows: Vec<(&'static str, String)>,
}

impl Section {
    const fn lines(&self) -> usize {
        self.rows.len() + 1
    }
}

// The sections in so many columns, about as long as each other. A section is
// never in two, and has a blank line before it where it is not a column's
// first. The old Flux's rule: a section goes where its middle falls, and may
// run past the others before it leaves a column half empty.
pub(super) fn flow(sections: &[Section], columns: usize) -> Vec<Vec<Line<'_>>> {
    let all: usize = sections.iter().map(Section::lines).sum();
    let between = sections.len().saturating_sub(1);
    let aim = (all + between).div_ceil(columns.max(1)).max(1);
    let mut full: Vec<Vec<Line<'_>>> = Vec::new();
    let mut column: Vec<Line<'_>> = Vec::new();
    for section in sections {
        let so_far = column.len();
        let more = section.lines() + usize::from(so_far > 0);
        if so_far > 0 && so_far + more.div_ceil(2) > aim && full.len() + 1 < columns {
            full.push(std::mem::take(&mut column));
        }
        if !column.is_empty() {
            column.push(Line::Blank);
        }
        column.push(Line::Heading(section.heading));
        let rows = section.rows.iter();
        column.extend(rows.map(|(does, keys)| Line::Row(does, keys)));
    }
    full.push(column);
    full
}

#[cfg(test)]
mod tests {
    use super::{Line, Section, flow};

    fn section(heading: &'static str, rows: usize) -> Section {
        Section {
            heading,
            rows: vec![("does", "key".to_owned()); rows],
        }
    }

    fn lengths(sections: &[Section], columns: usize) -> Vec<usize> {
        flow(sections, columns).iter().map(Vec::len).collect()
    }

    #[test]
    fn sections_share_the_columns_about_evenly_and_none_is_split() {
        let sections = [
            section("a", 4),
            section("b", 7),
            section("c", 5),
            section("d", 6),
        ];
        assert_eq!(lengths(&sections, 1), [4 + 7 + 5 + 6 + 4 + 3]);
        assert_eq!(lengths(&sections, 2), [14, 14]);
        // A section goes where its middle falls, so three may come to two.
        let three = flow(&sections, 3);
        assert!(three.len() <= 3);
        for column in &three {
            assert!(matches!(column.first(), Some(Line::Heading(_))));
        }
    }

    #[test]
    fn a_blank_line_is_between_two_sections_of_a_column_and_before_none() {
        let sections = [section("a", 1), section("b", 1)];
        let one = flow(&sections, 1);
        assert_eq!(
            one,
            [vec![
                Line::Heading("a"),
                Line::Row("does", "key"),
                Line::Blank,
                Line::Heading("b"),
                Line::Row("does", "key"),
            ]]
        );
    }

    #[test]
    fn no_more_columns_are_made_than_asked_for_or_than_there_are_sections() {
        let sections = [section("a", 2), section("b", 2)];
        assert_eq!(flow(&sections, 4).len(), 2);
        assert_eq!(flow(&[], 2), [Vec::new()]);
    }
}
