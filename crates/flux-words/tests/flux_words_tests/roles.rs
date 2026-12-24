use flux_words::Role::{
    Argument, Assignment, Command, EndsHereText, Keyword, OfARunner, Runner, Target, Value,
};

use crate::helpers::roles;

#[test]
fn a_command_is_the_first_word_after_a_sign_and_the_rest_are_its_own() {
    assert_eq!(
        roles("cat x | grep -i y && echo ok; ls\npwd"),
        [
            ("cat", Command),
            ("x", Argument),
            ("grep", Command),
            ("-i", Argument),
            ("y", Argument),
            ("echo", Command),
            ("ok", Argument),
            ("ls", Command),
            ("pwd", Command),
        ]
    );
    assert_eq!(
        roles("(cd x) && (make)"),
        [("cd", Command), ("x", Argument), ("make", Command)]
    );
}

#[test]
fn what_a_redirection_names_is_no_argument_and_may_come_before_the_command() {
    assert_eq!(
        roles(">log cd 2>&1 x <<E"),
        [
            ("log", Target),
            ("cd", Command),
            ("1", Target),
            ("x", Argument),
            ("E", EndsHereText),
        ]
    );
    assert_eq!(roles("ls >;cd"), [("ls", Command), ("cd", Command)]);
}

// The old Flux's two readers did not agree on the second and the third.
#[test]
fn an_assignment_needs_a_name_before_its_sign() {
    for assignment in ["a_b=1", "x+=1", "arr[2]=y", "_x9=", "a='b c'", "a[$i]=1"] {
        let line = format!("{assignment} ls");
        let read = roles(&line);
        assert_eq!(read[0], (assignment, Assignment));
        assert_eq!(read[1], ("ls", Command));
    }
    for command in [
        "arr[2=y", "a-b=1", "1a=2", "=a", "a.b=1", "./a=b", "'a'=1", "\\a=1", "a\\=1", "+=1", "é=1",
    ] {
        let line = format!("{command} ls");
        assert_eq!(roles(&line), [(command, Command), ("ls", Argument)]);
    }
    assert_eq!(
        roles("env a=1 ls a=2"),
        [
            ("env", Runner),
            ("a=1", Assignment),
            ("ls", Command),
            ("a=2", Argument)
        ]
    );
}

#[test]
fn values_in_brackets_are_no_commands_and_may_be_on_several_lines() {
    assert_eq!(
        roles("a=(1 2\n3) ls"),
        [
            ("a=", Assignment),
            ("1", Value),
            ("2", Value),
            ("3", Value),
            ("ls", Command),
        ]
    );
}

#[test]
fn a_keyword_has_a_command_after_it() {
    assert_eq!(
        roles("if ! true; then ls; fi"),
        [
            ("if", Keyword),
            ("!", Keyword),
            ("true", Command),
            ("then", Keyword),
            ("ls", Command),
            ("fi", Command),
        ]
    );
}

#[test]
fn what_runs_a_command_is_passed_over_with_its_options_and_their_values() {
    // What is typed, and the command in it.
    for (line, command) in [
        ("sudo ls", Some("ls")),
        ("sudo -n env X=1 nohup cat", Some("cat")),
        ("exec command builtin noglob cd", Some("cd")),
        ("time -p ls", Some("ls")),
        ("sudo -u root ls", Some("ls")),
        ("sudo -n -g wheel -u root ls", Some("ls")),
        ("env -u HOME -C /tmp cat", Some("cat")),
        ("time -o out -f %e ls", Some("ls")),
        ("xargs -n 1 -0 rm", Some("rm")),
        ("exec -a name ls", Some("ls")),
        // A value joined on, letters together, and long names.
        ("sudo -uroot ls", Some("ls")),
        ("sudo -nu root ls", Some("ls")),
        ("sudo --user root ls", Some("ls")),
        ("sudo --user=root ls", Some("ls")),
        // One's options are not another's.
        ("time -u ls", Some("ls")),
        ("sudo -o ls", Some("ls")),
        ("nohup -u ls", Some("ls")),
        ("sudo -u ls", None),
        ("sudo -u", None),
        ("X=1", None),
    ] {
        let read = roles(line);
        let found = read.iter().find(|(_, role)| *role == Command);
        assert_eq!(found.map(|(word, _)| *word), command, "{line:?}");
    }
    assert_eq!(
        roles("sudo -u root")[1..],
        [("-u", OfARunner), ("root", OfARunner)]
    );
}

#[test]
fn a_sum_is_no_command_line() {
    assert_eq!(roles("((x<<2)) && ls").last(), Some(&("ls", Command)));
    assert_eq!(roles("echo $((1<<2)) a").len(), 3);
}
