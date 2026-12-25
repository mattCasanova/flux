use flux_history::{Entry, History, ago, holding};

use crate::helpers::entries;

fn numbered(commands: &[&str]) -> Vec<(usize, Entry)> {
    let ran: Vec<_> = commands.iter().map(|command| (*command, None)).collect();
    let mut history = History::new();
    history.put_after(entries(&ran));
    history.all(|command| command != "not this")
}

#[test]
fn each_word_is_found_in_any_order_and_any_case_and_a_command_once_where_it_ran_last() {
    let those = numbered(&[
        "git Push", "ls", "not this", "push x", "git push", "git Push",
    ]);
    for (looked_for, found) in [
        ("push GIT", &[3, 4][..]),
        ("", &[1, 2, 3, 4]),
        (" us ", &[2, 3, 4]),
        ("git ls", &[]),
    ] {
        assert_eq!(holding(&those, looked_for), found, "{looked_for:?}");
    }
    let places: Vec<usize> = those.iter().map(|(place, _)| place - those[0].0).collect();
    assert_eq!(places, [0, 1, 3, 4, 5], "each has the history's own place");
}

#[test]
fn how_long_ago_is_said_in_the_largest_unit_there_is_one_of() {
    for (since, said) in [
        (0, "just now"),
        (59, "just now"),
        (60, "1 minute ago"),
        (7_199, "1 hour ago"),
        (7_200, "2 hours ago"),
        (86_400, "1 day ago"),
        (604_800, "1 week ago"),
        (2_592_000, "1 month ago"),
        (31_536_000 * 3, "3 years ago"),
    ] {
        assert_eq!(ago(1_000, 1_000 + since), said, "{since}");
    }
    assert_eq!(ago(2_000, 1_000), "just now", "the clock was set back");
}
