use std::path::PathBuf;

use flux_complete::{Around, Look, Unoffered, asked};

use crate::helpers::{around, ask, at};

fn folder(path: &str) -> Look {
    Look::Folder(PathBuf::from(path))
}

#[test]
fn a_paths_folder_is_all_before_its_last_slash_and_from_where_it_is_said() {
    for (line, path) in [
        ("ls ", "/pane/"),
        ("ls sr", "/pane/"),
        ("ls src/", "/pane/src/"),
        ("ls ../a/b", "/pane/../a/"),
        ("ls /", "/"),
        ("ls /us", "/"),
        ("ls /usr/lo", "/usr/"),
        ("ls ~/", "/home/me/"),
        ("ls ~//a/b", "/home/me/a/"),
        ("ls ~/~x/", "/home/me/~x/"),
        // Quoted or escaped it is a name.
        ("ls \\~/", "/pane/~/"),
        ("ls '~'/x", "/pane/~/"),
        ("ls \"~/", "/pane/~/"),
        ("ls a~/", "/pane/a~/"),
        // With its quoting off.
        ("ls My\\ D\"o c\"'s/$x'/y", "/pane/My Do cs/$x/"),
        ("ls a\\/b", "/pane/a/"),
    ] {
        assert_eq!(at(line).look(), &folder(path), "{line:?}");
    }
}

#[test]
fn what_only_the_shell_can_say_is_left_alone_and_said_to_be_so() {
    for line in [
        "ls $HOME/",
        "ls $HOME",
        "ls ${A}/b",
        "ls \"$A\"/b",
        "ls a/$B",
        "ls $1/",
        "ls $(pwd)/x",
        "ls `pwd`/",
        "git switch $B",
        "$X/bin/l",
    ] {
        assert_eq!(ask(line), Err(Unoffered::HoldsAnExpansion), "{line:?}");
    }
    for line in ["ls ~flux", "ls ~flux/in", "ls ~$X/"] {
        assert_eq!(ask(line), Err(Unoffered::AnotherUsersHome), "{line:?}");
    }
    assert!(ask("echo $(date) sr").is_ok(), "it is in another word");
}

#[test]
fn a_commands_own_name_is_offered_the_shells_names_and_a_path_where_it_is_one() {
    for line in ["c", "  cd", "a; l", "sudo", "sudo l", "if", "$(l"] {
        assert_eq!(at(line).look(), &Look::Names, "{line:?}");
    }
    for line in ["", "sudo ", "X=1 ", "a; "] {
        assert_eq!(ask(line), Err(Unoffered::CommandsName), "{line:?}");
    }
    for line in ["l|s", "sud|o ls", "a; l|=x"] {
        assert_eq!(ask(line), Err(Unoffered::NotSure), "{line:?}");
    }
    assert_eq!(ask("$X"), Err(Unoffered::HoldsAnExpansion));
    for (line, path) in [("./ru", "/pane/"), ("sudo bin/", "/pane/bin/")] {
        assert_eq!(at(line).look(), &folder(path));
    }
}

#[test]
fn where_no_path_is_typed_nothing_is_offered() {
    for line in ["X=a", "sudo -u ro", "sudo -", "cat <<E"] {
        assert_eq!(ask(line), Err(Unoffered::NoPathGoesThere), "{line:?}");
    }
    for line in ["ls >o", "make 2>", "a=(b"] {
        assert_eq!(at(line).look(), &folder("/pane/"), "{line:?}");
    }
}

#[test]
fn branches_are_for_the_first_word_after_git_checkout_or_switch() {
    for line in [
        "git checkout ",
        "git switch fe",
        "git switch feat/x",
        "sudo git checkout ",
        "ls; git checkout >log ",
        "X=1 'git' \"checkout\" f",
        "git add a; git switch ",
    ] {
        assert_eq!(
            at(line).look(),
            &Look::Branches(PathBuf::from("/pane")),
            "{line:?}"
        );
    }
    for line in [
        "git checkout -b ",
        "git checkout main -- ",
        "git add ",
        "git ",
        "git checkout >",
        "git checkout a; ls ",
        "echo git checkout ",
    ] {
        assert_eq!(at(line).look(), &folder("/pane/"), "{line:?}");
    }
}

#[test]
fn a_reason_says_nothing_of_the_line_and_nor_does_what_is_asked() {
    let asked = at("cat secret/secret");
    assert!(!format!("{asked:?}").contains("secret"), "{asked:?}");
}

#[test]
fn where_a_name_might_run_nothing_is_offered() {
    for line in [
        "echo `cat fo|`",
        "ls fo\\|;cmd",
        "ls # it's\nls |",
        "ls 'fo| ;x",
    ] {
        assert_eq!(ask(line), Err(Unoffered::NotSure), "{line:?}");
    }
}

#[test]
fn a_path_is_looked_for_from_no_folder_but_those_that_are_known() {
    let of = |line: &str, around: &Around| asked(line, line.len(), around);
    let nowhere = Around::default();
    for line in ["ls ", "ls src/", "git switch "] {
        let refused = Err(Unoffered::PanesFolderUnknown);
        assert_eq!(of(line, &nowhere), refused, "{line:?}");
        // Flux's own folder is what this would be named from.
        let named_from_flux = Around {
            home: None,
            panes: Some(PathBuf::from("src")),
            hidden_too: false,
        };
        assert_eq!(of(line, &named_from_flux), refused, "{line:?}");
    }
    assert_eq!(of("ls ~/", &nowhere), Err(Unoffered::HomeUnknown));
    let look = |line| of(line, &nowhere).map(|asked| asked.look().clone());
    assert_eq!(look("ls /usr/"), Ok(folder("/usr")));
    assert_eq!(look("ls .."), Ok(Look::Nowhere));
}

#[test]
fn a_question_asked_in_another_folder_is_another() {
    let elsewhere = Around {
        panes: Some(PathBuf::from("/other")),
        ..around()
    };
    for (line, is_the_same) in [
        ("ls ", false),
        ("ls src/", false),
        ("git switch ", false),
        ("ls ~/", true),
        ("ls /usr/", true),
    ] {
        let there = asked(line, line.len(), &elsewhere).expect("it is asked");
        assert_eq!(at(line).look() == there.look(), is_the_same, "{line:?}");
    }
}
