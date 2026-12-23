use cosmic_text::fontdb::Database;

use crate::constants::KNOWN_MONOSPACE;

// One installed font: every name its family goes by, the first its
// own.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Installed {
    families: Vec<String>,
    monospaced: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Found {
    Asked,
    StandIn(String),
    Nothing,
}

// The old Flux's: left to itself the shaper takes some other font for
// a name it does not know, not a monospace one, and its widths with
// it. So a family that is not installed gives way here, by name.
pub(crate) fn family(fonts: &Database, asked: &str) -> String {
    let installed: Vec<Installed> = fonts
        .faces()
        .map(|face| Installed {
            families: face.families.iter().map(|(name, _)| name.clone()).collect(),
            monospaced: face.monospaced,
        })
        .collect();
    family_among(&installed, asked)
}

fn family_among(installed: &[Installed], asked: &str) -> String {
    match find(installed, asked) {
        Found::Asked => asked.to_owned(),
        Found::StandIn(used) => {
            log::warn!(
                "no font named {asked:?} is installed: the terminal's text is drawn in {used:?}"
            );
            used
        }
        Found::Nothing => {
            log::error!(
                "no font named {asked:?} is installed, and no monospace font was found to use in \
                 its place: the terminal's text is drawn in whatever font the system gives"
            );
            asked.to_owned()
        }
    }
}

// Names are compared without regard to case, as fonts are looked up.
fn find(installed: &[Installed], asked: &str) -> Found {
    let has = |family: &str| {
        installed.iter().any(|font| {
            font.families
                .iter()
                .any(|name| name.eq_ignore_ascii_case(family))
        })
    };
    if has(asked) {
        return Found::Asked;
    }
    let known = KNOWN_MONOSPACE
        .into_iter()
        .find(|family| has(family))
        .map(str::to_owned);
    let first_by_name = || {
        installed
            .iter()
            .filter(|font| font.monospaced)
            .filter_map(|font| font.families.first().cloned())
            .min()
    };
    known
        .or_else(first_by_name)
        .map_or(Found::Nothing, Found::StandIn)
}

#[cfg(test)]
mod tests {
    use flux_testlog::logged;
    use log::Level;

    use super::{Found, Installed, family_among, find};

    fn font(family: &str, monospaced: bool) -> Installed {
        Installed {
            families: vec![family.to_owned()],
            monospaced,
        }
    }

    #[test]
    fn a_family_that_is_installed_is_used_whatever_its_capitals_and_nothing_is_said() {
        let installed = [font("Menlo", true), font("JetBrains Mono", true)];
        assert_eq!(find(&installed, "JetBrains Mono"), Found::Asked);
        let (used, lines) = logged(|| family_among(&installed, "jetbrains mono"));
        assert_eq!(used, "jetbrains mono");
        assert_eq!(lines, []);
    }

    #[test]
    fn a_family_is_found_by_any_of_its_names() {
        let installed = [Installed {
            families: vec!["Osaka".to_owned(), "Osaka-Mono".to_owned()],
            monospaced: true,
        }];
        assert_eq!(find(&installed, "Osaka-Mono"), Found::Asked);
    }

    #[test]
    fn the_first_known_family_installed_stands_in_and_the_log_names_both() {
        let installed = [
            font("Courier New", true),
            font("Helvetica", false),
            font("Noto Sans Mono", true),
            font("Aardvark Mono", true),
        ];
        let (used, lines) = logged(|| family_among(&installed, "Nonesuch Mono"));
        assert_eq!(used, "Noto Sans Mono");
        assert_eq!(
            lines,
            [(
                Level::Warn,
                "no font named \"Nonesuch Mono\" is installed: the terminal's text is drawn in \
                 \"Noto Sans Mono\""
                    .to_owned()
            )]
        );
        let with_menlo = [font("Monaco", true), font("Menlo", true)];
        assert_eq!(
            find(&with_menlo, "Nonesuch Mono"),
            Found::StandIn("Menlo".to_owned())
        );
    }

    #[test]
    fn with_no_known_family_the_first_monospace_one_by_name_stands_in() {
        let installed = [
            font("Aardvark Sans", false),
            font("Zed Mono", true),
            font("Iosevka", true),
        ];
        assert_eq!(
            find(&installed, "Nonesuch Mono"),
            Found::StandIn("Iosevka".to_owned())
        );
    }

    #[test]
    fn with_no_monospace_font_at_all_the_family_asked_for_is_kept_and_the_log_says_so() {
        let installed = [font("Helvetica", false)];
        let (used, lines) = logged(|| family_among(&installed, "Nonesuch Mono"));
        assert_eq!(used, "Nonesuch Mono");
        assert_eq!(
            lines,
            [(
                Level::Error,
                "no font named \"Nonesuch Mono\" is installed, and no monospace font was found \
                 to use in its place: the terminal's text is drawn in whatever font the system \
                 gives"
                    .to_owned()
            )]
        );
    }
}
