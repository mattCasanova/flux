use flux_config::{Config, Kind, Loaded, Setting, USED, Wanted, read};
use flux_testdir::Scratch;
use toml::{Table, Value};

// The file a person with no settings file is given, as the crate
// compiles it in.
const DEFAULT_FILE: &str = include_str!("../../default-config.toml");

// What `read` makes of a settings file that sets one row to `value`,
// written as TOML.
fn with(scratch: &Scratch, row: &Setting, value: &str) -> Loaded {
    let file = scratch.path().join("config.toml");
    let text = format!("[{}]\n{} = {value}\n", row.section, row.key);
    std::fs::write(&file, text).unwrap_or_else(|error| panic!("{error}"));
    read(&file)
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no file was read"))
}

fn said(loaded: &Loaded) -> Vec<String> {
    loaded.problems.iter().map(ToString::to_string).collect()
}

// A row's least, most and default as a file would have them, and a
// value just past each end; none for a kind with no range.
fn range(row: &Setting) -> Option<([String; 3], [String; 2])> {
    match row.kind {
        Kind::Whole(whole) => Some((
            [whole.least, whole.most, whole.default].map(|whole| whole.to_string()),
            [i64::from(whole.least) - 1, i64::from(whole.most) + 1].map(|past| past.to_string()),
        )),
        Kind::Number(number) => Some((
            [number.least, number.most, number.default].map(|number| number.to_string()),
            [number.least - 1.0, number.most + 1.0].map(|past| past.to_string()),
        )),
        Kind::OnOrOff(_)
        | Kind::Text(_)
        | Kind::Name(_)
        | Kind::OnOffOrAuto(_)
        | Kind::Choice(_) => None,
    }
}

fn quoted(words: &[&str]) -> String {
    let quoted: Vec<String> = words.iter().map(|word| format!("{word:?}")).collect();
    quoted.join(", ")
}

#[test]
fn every_row_s_default_lies_within_what_the_row_says_it_may_be() {
    for row in USED {
        let within = match row.kind {
            Kind::Whole(whole) => whole.least <= whole.default && whole.default <= whole.most,
            Kind::Number(number) => number.least <= number.default && number.default <= number.most,
            Kind::Choice(choice) => choice.all().contains(&choice.default()),
            Kind::OnOrOff(_) | Kind::Text(_) | Kind::Name(_) | Kind::OnOffOrAuto(_) => true,
        };
        assert!(within, "{row:?}");
    }
}

// Words are read whatever their capitals, so two that differ only
// there are one word twice.
#[test]
fn no_choice_lists_a_word_twice() {
    for row in USED {
        let Kind::Choice(choice) = row.kind else {
            continue;
        };
        let words = choice.all();
        for (at, word) in words.iter().enumerate() {
            let again = words
                .iter()
                .skip(at + 1)
                .any(|other| other.eq_ignore_ascii_case(word));
            assert!(!again, "{row:?} lists {word:?} twice");
        }
    }
}

#[test]
fn each_setting_has_one_row() {
    for (at, row) in USED.iter().enumerate() {
        let again = USED
            .iter()
            .skip(at + 1)
            .any(|other| (other.section, other.key) == (row.section, row.key));
        assert!(!again, "[{}] {} has two rows", row.section, row.key);
    }
}

#[test]
fn a_value_at_either_end_of_its_row_s_range_is_taken_and_one_past_it_is_refused() {
    let scratch = Scratch::new("config-table-range");
    let mut ranged: usize = 0;
    for row in USED {
        let Some(([least, most, default], past)) = range(row) else {
            continue;
        };
        ranged += 1;
        for end in [&least, &most] {
            assert_eq!(said(&with(&scratch, row, end)), Vec::<String>::new());
        }
        for value in past {
            let loaded = with(&scratch, row, &value);
            assert_eq!(
                said(&loaded),
                [format!(
                    "[{}] {} = {value} is not between {least} and {most}; keeping {default}",
                    row.section, row.key
                )]
            );
            assert_eq!(loaded.config, Config::default(), "{row:?} = {value}");
        }
    }
    assert!(ranged > 0, "no row with a range was tried");
}

// A word other than the default must read as something else: a build
// that read every word as the default would pass the rest.
#[test]
fn each_word_of_a_choice_is_taken_and_one_not_listed_is_named_with_those_that_are() {
    let scratch = Scratch::new("config-table-choice");
    let mut choices: usize = 0;
    for row in USED {
        let Kind::Choice(choice) = row.kind else {
            continue;
        };
        choices += 1;
        let (words, default) = (choice.all(), choice.default());
        for word in &words {
            let loaded = with(&scratch, row, &format!("{word:?}"));
            assert_eq!(said(&loaded), Vec::<String>::new(), "{row:?} = {word}");
            assert_eq!(
                loaded.config == Config::default(),
                *word == default,
                "{row:?} = {word}"
            );
        }
        let loaded = with(&scratch, row, "\"nonesuch\"");
        assert_eq!(
            said(&loaded),
            [format!(
                "[{}] {} = \"nonesuch\" is not one of {}; keeping {default:?}",
                row.section,
                row.key,
                quoted(&words)
            )]
        );
        assert_eq!(loaded.config, Config::default(), "{row:?}");
    }
    assert!(choices > 0, "no row that is a choice was tried");
}

// Of three words or more, two could read as one value and each
// still be unlike the default.
#[test]
fn no_two_words_of_a_choice_read_as_the_same_value() {
    let scratch = Scratch::new("config-table-choice-apart");
    for row in USED {
        let Kind::Choice(choice) = row.kind else {
            continue;
        };
        let read: Vec<(&str, Config)> = choice
            .all()
            .into_iter()
            .map(|word| (word, with(&scratch, row, &format!("{word:?}")).config))
            .collect();
        for (at, (word, config)) in read.iter().enumerate() {
            for (other, same) in read.iter().skip(at + 1) {
                assert_ne!(config, same, "{row:?}: {word:?} and {other:?}");
            }
        }
    }
}

#[test]
fn a_value_of_the_wrong_type_is_named_as_its_row_s_kind_wants_and_the_default_stands() {
    let scratch = Scratch::new("config-table-type");
    for row in USED {
        let wanted = match row.kind {
            Kind::OnOrOff(_) => Wanted::TrueOrFalse,
            Kind::Whole(_) => Wanted::WholeNumber,
            Kind::Number(_) => Wanted::Number,
            Kind::Text(_) | Kind::Name(_) | Kind::Choice(_) => Wanted::Text,
            Kind::OnOffOrAuto(_) => Wanted::OnOffOrAuto,
        };
        let loaded = with(&scratch, row, "[1]");
        assert_eq!(
            said(&loaded),
            [format!("[{}] {} must be {wanted}", row.section, row.key)]
        );
        assert_eq!(loaded.config, Config::default(), "{row:?}");
    }
}

#[test]
fn the_default_file_states_the_table_s_default_for_each_setting_it_sets() {
    let file: Table = DEFAULT_FILE
        .parse()
        .unwrap_or_else(|error| panic!("{error}"));
    let mut stated: usize = 0;
    for row in USED {
        let Some(value) = file
            .get(row.section)
            .and_then(Value::as_table)
            .and_then(|section| section.get(row.key))
        else {
            continue;
        };
        stated += 1;
        let agrees = match (row.kind, value) {
            (Kind::OnOrOff(on_or_off), Value::Boolean(on)) => *on == on_or_off.default,
            (Kind::Whole(whole), Value::Integer(written)) => *written == i64::from(whole.default),
            (Kind::Number(number), Value::Integer(written)) => {
                written.to_string() == number.default.to_string()
            }
            (Kind::Number(number), Value::Float(written)) => {
                written.to_string() == number.default.to_string()
            }
            (Kind::Text(text), Value::String(written)) => written == text.default,
            // A name has no default for the file to agree with.
            (Kind::Name(_), Value::String(_)) => true,
            (Kind::Choice(choice), Value::String(written)) => written == choice.default(),
            // Unset, it is "auto".
            (Kind::OnOffOrAuto(_), Value::String(written)) => written == "auto",
            _ => false,
        };
        assert!(agrees, "{row:?} is {value:?} in the default file");
    }
    assert!(stated > 0, "the default file sets nothing in the table");
}
