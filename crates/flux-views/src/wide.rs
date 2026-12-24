use flux_cells::{Cell as Written, CellKind, Row, is_whole};

// As much of a row as is drawn: a cell past the frame's last column
// is nobody's second half.
pub(crate) fn in_view(row: &Row, columns: u16) -> &[Written] {
    let cells = row.cells();
    cells.get(..usize::from(columns)).unwrap_or(cells)
}

// How many columns the glyph of a wide character, two wide by its
// font, is to show in: one where the character is cut. None for any
// other character.
pub(crate) fn shows_within(row: &[Written], column: u16) -> Option<u16> {
    let from = row.get(usize::from(column)..)?;
    match from.first()?.kind() {
        CellKind::Wide if is_whole(from) => Some(2),
        CellKind::Wide => Some(1),
        CellKind::Ordinary | CellKind::WideSpacer | CellKind::EdgeSpacer => None,
    }
}

#[cfg(test)]
mod tests {
    use flux_cells::{Cell as Written, CellKind, Row, columns_of};

    use super::{in_view, shows_within};

    // `日` whole at 1 and 2; `本` at 3, its second cell erased; an
    // `x` at 5 with a spacer after it that is no wide character's;
    // `語` in the last column.
    fn row() -> [Written; 8] {
        let wide = |character| Written::new(character).of_kind(CellKind::Wide);
        let spacer = Written::BLANK.of_kind(CellKind::WideSpacer);
        [
            Written::BLANK,
            wide('日'),
            spacer,
            wide('本'),
            Written::BLANK,
            Written::new('x'),
            spacer,
            wide('語'),
        ]
    }

    #[test]
    fn only_a_wide_character_is_kept_to_columns_and_a_cut_one_to_its_first() {
        let row = row();
        let within: Vec<_> = (0..9)
            .filter_map(|column| Some((column, shows_within(&row, column)?)))
            .collect();
        assert_eq!(within, [(1, 2), (3, 1), (7, 1)]);
    }

    #[test]
    fn a_wide_character_whose_second_cell_is_not_drawn_is_cut() {
        let row = Row::new(row().to_vec());
        assert_eq!(in_view(&row, 80).len(), 8);
        let drawn = in_view(&row, 2);
        assert_eq!(drawn.len(), 2);
        assert_eq!(shows_within(drawn, 1), Some(1));
        assert_eq!(columns_of(drawn, 1), 1..2);
    }
}
