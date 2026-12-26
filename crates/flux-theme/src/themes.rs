use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::constants::{BUILT_IN, FORMAT, NAME_CHARS, THEME_EXTENSION};
use flux_color::Color;

use crate::edit::{self, EditError, Edited};
use crate::error::ThemeError;
use crate::parse::{Loaded, parse, theme_of, tidy};
use crate::slot::Slot;
use crate::theme::Theme;

// Where themes come from: the ones built in, and the person's folder
// when there is one. A built-in name always means the built-in theme,
// so "Tokyo Night" means one thing everywhere: a file of that name in
// the folder is not used, and the log says so.
#[derive(Debug, Default)]
pub struct Themes {
    folder: Option<PathBuf>,
    // The built-in names whose file in the folder the log has named
    // this run, so it names each once. Kept by the built-in's name: on
    // a disk that does not tell letter case apart, `Miami.toml` and
    // `miami.toml` are one file.
    said_hidden: RefCell<BTreeSet<&'static str>>,
}

// One theme of a list to pick from: the name the settings file takes,
// what a person reads, and its colors.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeListed {
    pub name: String,
    pub title: String,
    pub theme: Theme,
}

impl Themes {
    #[must_use]
    pub fn built_in() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_folder(folder: PathBuf) -> Self {
        Self {
            folder: Some(folder),
            said_hidden: RefCell::default(),
        }
    }

    // A color is set in the theme in use (`edit.rs`): in its own file,
    // or in a copy made of one that ships.
    pub fn set_color(
        &self,
        current: Option<&str>,
        slot: Slot,
        color: Color,
    ) -> Result<Edited, EditError> {
        edit::set_color(self.folder.as_deref(), current, slot, color)
    }

    // A copy `set_color` made a moment ago that cannot be used after all
    // is taken away. Called with no other name.
    pub fn discard(&self, name: &str) {
        edit::discard(self.folder.as_deref(), name);
    }

    // A built-in theme, else `<name>.toml` in the folder. The error
    // says what is wrong in a few words; a file's path goes to the
    // log, not into the message.
    pub fn load(&self, name: &str) -> Result<Loaded, ThemeError> {
        if let Some((built_in, text)) = built_in_named(name) {
            return parse(text, built_in).map_err(|source| ThemeError::BuiltIn {
                name: built_in,
                source: Box::new(source),
            });
        }
        if !plain_name(name) {
            return Err(ThemeError::NotAName(tidy(name, NAME_CHARS)));
        }
        let Some(folder) = &self.folder else {
            return Err(self.unknown(name));
        };
        let file = folder.join(format!("{name}.{THEME_EXTENSION}"));
        let table = match flux_file::read(&file, &FORMAT) {
            Ok(Some(table)) => table,
            Ok(None) => return Err(self.unknown(name)),
            Err(error) => return Err(not_used(name, &file, ThemeError::Read(error))),
        };
        theme_of(&table, name).map_err(|error| not_used(name, &file, error))
    }

    // Every name `load` takes: the built-in ones in their own order,
    // then the folder's by name, never a second spelling of a built-in.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = BUILT_IN
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect();
        let Some(folder) = &self.folder else {
            return names;
        };
        let entries = match std::fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(error) => {
                log::warn!("could not list the themes in {}: {error}", folder.display());
                return names;
            }
        };
        let mut own: Vec<String> = entries
            .filter_map(|entry| match entry {
                Ok(entry) => theme_name(&entry.path()),
                Err(error) => {
                    log::warn!("could not list a theme in {}: {error}", folder.display());
                    None
                }
            })
            .filter(|name| plain_name(name) && !self.hidden(folder, name))
            .collect();
        own.sort();
        names.extend(own);
        names
    }

    // Every theme that loads, in the order of `names`. One that does not
    // is left out, and the log says why.
    pub fn listed(&self) -> Vec<ThemeListed> {
        let loaded = self
            .names()
            .into_iter()
            .filter_map(|name| match self.load(&name) {
                Ok(loaded) => Some(ThemeListed {
                    name,
                    title: loaded.title,
                    theme: loaded.theme,
                }),
                Err(error) => {
                    log::warn!("{error}: it is in no list of themes");
                    None
                }
            });
        loaded.collect()
    }

    // The person's file a built-in theme hides (`miami.toml`), if
    // there is one that nothing has named yet: the caller tells them,
    // and neither the folder's listing nor a later pick of the theme
    // says it again in this run.
    pub fn hidden_file(&self, name: &str) -> Option<String> {
        let (built_in, _) = built_in_named(name)?;
        let file = format!("{built_in}.{THEME_EXTENSION}");
        if !self.folder.as_ref()?.join(&file).is_file() {
            return None;
        }
        let is_news = self.said_hidden.borrow_mut().insert(built_in);
        is_news.then_some(file)
    }

    fn unknown(&self, name: &str) -> ThemeError {
        ThemeError::Unknown {
            name: name.to_owned(),
            known: self.names(),
        }
    }

    fn hidden(&self, folder: &Path, name: &str) -> bool {
        let Some((built_in, _)) = built_in_named(name) else {
            return false;
        };
        if self.said_hidden.borrow_mut().insert(built_in) {
            log::warn!(
                "{} is not used: the built-in theme {built_in} has its name. \
                 Rename the file ({built_in}-own.toml, say) and name that in [theme] to use it",
                folder.join(format!("{name}.{THEME_EXTENSION}")).display()
            );
        }
        true
    }
}

fn not_used(name: &str, file: &Path, source: ThemeError) -> ThemeError {
    log::warn!("{} was not used", file.display());
    ThemeError::File {
        name: name.to_owned(),
        source: Box::new(source),
    }
}

// Letter case is not told apart: on a disk that does not tell it apart
// either, `Tokyo-Night.toml` would otherwise stand in for the built-in
// theme.
pub(crate) fn built_in_named(name: &str) -> Option<&'static (&'static str, &'static str)> {
    BUILT_IN
        .iter()
        .find(|(built_in, _)| built_in.eq_ignore_ascii_case(name))
}

// Never a path, so a name cannot lead out of the folder.
pub(crate) fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn theme_name(path: &Path) -> Option<String> {
    if path.extension()? != THEME_EXTENSION || !path.is_file() {
        return None;
    }
    Some(path.file_stem()?.to_str()?.to_owned())
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::path::{Path, PathBuf};

    use flux_color::Color;
    use flux_testdir::Scratch;
    use log::Level;

    use super::Themes;
    use crate::constants::{BUILT_IN, FORMAT};
    use crate::parse::Loaded;

    const PAPER: &str = "background = \"#fafafa\"\nforeground = \"#111111\"\n";

    fn load(themes: &Themes, name: &str) -> Loaded {
        themes
            .load(name)
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    fn built_in_names() -> Vec<String> {
        BUILT_IN
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect()
    }

    fn said(themes: &Themes, name: &str) -> String {
        let error = themes.load(name).map(|_| ()).unwrap_err();
        match error.source() {
            Some(cause) => format!("{error}: {cause}"),
            None => error.to_string(),
        }
    }

    #[test]
    fn with_no_folder_an_unknown_theme_names_the_built_in_ones() {
        assert_eq!(
            said(&Themes::built_in(), "tokio-night"),
            format!(
                "no theme called \"tokio-night\" (there are: {})",
                built_in_names().join(", ")
            )
        );
    }

    #[test]
    fn a_persons_themes_load_by_file_name_and_cannot_replace_a_built_in_one() {
        let huge = "#".repeat(usize::try_from(FORMAT.max_bytes).unwrap_or(usize::MAX) + 1);
        let scratch = Scratch::with_files(
            "themes-own",
            &[
                ("paper.toml", PAPER),
                ("tokyo-night.toml", PAPER),
                ("notes.txt", "not a theme"),
                ("my theme.toml", PAPER),
                ("dot.ted.toml", PAPER),
                ("Catppuccin-Mocha.toml", PAPER),
                ("huge.toml", &huge),
                (
                    "broken.toml",
                    "background = \"black\"\nforeground = \"#000000\"\n",
                ),
            ],
        );
        let folder = scratch.path();
        std::fs::create_dir_all(folder.join("folder.toml"))
            .unwrap_or_else(|error| panic!("{error}"));
        let themes = Themes::with_folder(folder.to_path_buf());

        let mut names = built_in_names();
        names.extend(["broken", "huge", "paper"].map(String::from));
        assert_eq!(themes.names(), names, "only names `load` takes");
        assert_eq!(
            load(&themes, "paper").theme.background,
            Color::hex(0xfa_fa_fa)
        );
        assert_eq!(
            load(&themes, "tokyo-night").theme.background,
            Color::hex(0x1a_1b_26),
            "the built-in one, not the file of the same name"
        );

        let missing = format!(
            "no theme called \"missing\" (there are: {})",
            names.join(", ")
        );
        for (name, message) in [
            ("missing", missing.as_str()),
            (
                "../paper",
                "\"../paper\" is not a theme name: use letters, digits, - and _",
            ),
            ("", "\"\" is not a theme name: use letters, digits, - and _"),
            (
                "broken",
                "theme broken: `background`: \"black\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\"",
            ),
            (
                "huge",
                "theme huge: 262145 bytes, far too big: the most is 262144",
            ),
            ("folder", "theme folder: not a plain file"),
        ] {
            assert_eq!(said(&themes, name), message);
        }
    }

    fn warnings<T, W: FnOnce() -> T>(work: W) -> (T, Vec<String>) {
        let (out, lines) = flux_testlog::logged(work);
        let warned = flux_testlog::at(&lines, Level::Warn);
        (out, warned.into_iter().map(String::from).collect())
    }

    fn hides_miami(folder: &Path) -> String {
        format!(
            "{} is not used: the built-in theme miami has its name. \
             Rename the file (miami-own.toml, say) and name that in [theme] to use it",
            folder.join("miami.toml").display()
        )
    }

    fn is_paper(loaded: &Loaded) -> bool {
        loaded.theme.background == Color::hex(0xfa_fa_fa)
    }

    // Once in a run, however often the folder is listed, and not again
    // when the name is loaded.
    #[test]
    fn a_persons_file_a_built_in_name_hides_is_named_once_in_the_log() {
        let scratch = Scratch::with_files(
            "themes-listed",
            &[("miami.toml", PAPER), ("mine.toml", PAPER)],
        );
        let folder = scratch.path();
        let themes = Themes::with_folder(folder.to_path_buf());
        let mut names = built_in_names();
        names.push("mine".to_owned());

        let (listed, listing_said) = warnings(|| themes.names());
        assert_eq!(
            listed, names,
            "mine is listed, and miami once: the built-in"
        );
        assert_eq!(listing_said, [hides_miami(folder)]);
        let (miami, loading_said) = warnings(|| load(&themes, "miami"));
        assert!(!is_paper(&miami), "the built-in miami");
        assert_eq!(loading_said, Vec::<String>::new(), "said already");
        assert!(is_paper(&load(&themes, "mine")));
        let (again, again_said) = warnings(|| themes.names());
        assert_eq!(again, names);
        assert_eq!(again_said, Vec::<String>::new());
        assert_eq!(themes.hidden_file("miami"), None, "nor at a pick of it");
    }

    // The caller says it, once in a run; then the listing does not.
    #[test]
    fn a_file_a_built_in_name_hides_is_found_without_a_word_in_the_log() {
        let scratch = Scratch::with_files(
            "themes-found",
            &[("miami.toml", PAPER), ("mine.toml", PAPER)],
        );
        let folder = scratch.path();
        let themes = Themes::with_folder(folder.to_path_buf());
        let (miami, loading_said) = warnings(|| load(&themes, "miami"));
        assert!(!is_paper(&miami));
        assert_eq!(loading_said, Vec::<String>::new(), "loading says nothing");
        let (hidden, finding_said) = warnings(|| themes.hidden_file("miami"));
        assert_eq!(hidden.as_deref(), Some("miami.toml"));
        assert_eq!(finding_said, Vec::<String>::new(), "the caller says it");
        assert_eq!(themes.hidden_file("Miami"), None, "said already");
        assert_eq!(themes.hidden_file("mine"), None, "no built-in has its name");
        let (listed, listing_said) = warnings(|| themes.names());
        assert_eq!(listed.len(), BUILT_IN.len() + 1, "miami.toml is not listed");
        assert_eq!(listing_said, Vec::<String>::new(), "said already");
    }

    #[test]
    fn the_themes_listed_are_those_that_load_each_with_its_title_and_colors() {
        let scratch = Scratch::with_files(
            "themes-listed-whole",
            &[
                (
                    "paper.toml",
                    "name = \"Paper White\"\nbackground = \"#fafafa\"\nforeground = \"#111111\"\n",
                ),
                ("plain.toml", PAPER),
                (
                    "broken.toml",
                    "background = \"black\"\nforeground = \"#000000\"\n",
                ),
            ],
        );
        let themes = Themes::with_folder(scratch.path().to_path_buf());
        let (listed, said) = warnings(|| themes.listed());
        let names: Vec<&str> = listed.iter().map(|theme| theme.name.as_str()).collect();
        let mut wanted = built_in_names();
        wanted.extend(["paper", "plain"].map(String::from));
        assert_eq!(names, wanted, "broken is left out");
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[1].ends_with("it is in no list of themes"), "{said:?}");
        let titled = |name: &str| {
            let found = listed.iter().find(|theme| theme.name == name);
            found.map(|theme| (theme.title.as_str(), theme.theme.background))
        };
        let paper = Color::hex(0xfa_fa_fa);
        assert_eq!(titled("paper"), Some(("Paper White", paper)));
        assert_eq!(titled("plain"), Some(("plain", paper)), "its file's name");
        assert_eq!(
            titled("tokyo-night").map(|(title, _)| title),
            Some("Tokyo Night")
        );
    }

    #[test]
    fn a_folder_that_is_not_there_holds_no_themes() {
        let themes = Themes::with_folder(PathBuf::from("/no/such/folder"));
        assert_eq!(themes.names(), built_in_names());
        assert!(said(&themes, "paper").starts_with("no theme called \"paper\""));
    }
}
