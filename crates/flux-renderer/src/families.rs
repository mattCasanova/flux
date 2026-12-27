use std::collections::BTreeMap;

use cosmic_text::fontdb::Database;
use flux_font::Families;

use crate::constants::HIDDEN_FAMILY;

// One face installed: its family's own name, and whether its letters are
// all one width.
type Face<'a> = (&'a str, bool);

pub(crate) fn installed(fonts: &Database) -> Families {
    let faces = fonts.faces().filter_map(|face| {
        let (family, _) = face.families.first()?;
        Some((family.as_str(), face.monospaced))
    });
    listed(faces)
}

// A family is named once, whatever its faces, and is monospace where any
// face of it is. One the system keeps for itself, named with a dot, is
// not offered. In the order of the alphabet, whatever the capitals.
fn listed<'a>(faces: impl Iterator<Item = Face<'a>>) -> Families {
    let mut by_name: BTreeMap<(String, &str), bool> = BTreeMap::new();
    for (family, monospaced) in faces {
        if family.is_empty() || family.starts_with(HIDDEN_FAMILY) {
            continue;
        }
        let is_mono = by_name.entry((family.to_lowercase(), family)).or_default();
        *is_mono = *is_mono || monospaced;
    }
    let mut families = Families::default();
    for ((_, family), is_mono) in by_name {
        families.every.push(family.to_owned());
        if is_mono {
            families.monospace.push(family.to_owned());
        }
    }
    families
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn each_family_is_named_once_in_the_order_of_the_alphabet_and_the_systems_own_are_left_out() {
        let faces = [
            ("Menlo", true),
            ("Helvetica", false),
            ("Menlo", true),
            (".SF NS", false),
            ("courier", true),
            ("", false),
            ("Avenir", false),
        ];
        let families = listed(faces.into_iter());
        assert_eq!(families.every, ["Avenir", "courier", "Helvetica", "Menlo"]);
        assert_eq!(families.monospace, ["courier", "Menlo"]);
    }

    #[test]
    fn a_family_is_monospace_where_any_face_of_it_is() {
        let faces = [("Odd Mono", false), ("Odd Mono", true), ("Sans", false)];
        assert_eq!(listed(faces.into_iter()).monospace, ["Odd Mono"]);
    }
}
