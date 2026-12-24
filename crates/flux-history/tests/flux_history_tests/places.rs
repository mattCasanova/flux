use flux_history::History;

use crate::helpers::{entries, entry, said, untimed};

fn any(_: &str) -> bool {
    true
}

// From the newest back.
fn walked(history: &History) -> Vec<String> {
    let mut place = history.end();
    let mut commands = Vec::new();
    while let Some((older, command)) = history.before(place, any) {
        assert!(older < place);
        place = older;
        commands.push(command.to_owned());
    }
    commands
}

fn holding(commands: &str) -> History {
    let mut history = History::new();
    history.put_after(untimed(commands));
    history
}

#[test]
fn a_walk_goes_back_to_the_oldest_and_forward_past_the_newest() {
    let history = holding("a b c");
    assert_eq!(walked(&history), ["c", "b", "a"]);
    let (oldest, _) = history.before(history.end() - 2, any).expect("the first");
    assert_eq!(history.before(oldest, any), None);
    assert_eq!(history.after(oldest, any), Some((oldest + 1, "b")));
    assert_eq!(history.after(oldest + 2, any), None);
    let none = History::default();
    assert_eq!(none.before(none.end(), any), None);
    assert_eq!(none.after(none.end(), any), None);
}

#[test]
fn what_whoever_walks_cannot_take_is_passed_over_both_ways() {
    let history = holding("a long1 b long2");
    let short = |command: &str| command.len() == 1;
    let (b, newer) = history.before(history.end(), short).expect("one");
    let (a, older) = history.before(b, short).expect("another");
    assert_eq!((newer, older), ("b", "a"));
    assert_eq!(history.before(a, short), None);
    assert_eq!(history.after(a, short), Some((b, "b")));
    assert_eq!(history.after(b, short), None);
}

#[test]
fn a_command_keeps_its_place_whatever_comes_before_it_or_after() {
    let mut history = holding("typed");
    let (place, _) = history.before(history.end(), any).expect("it");
    history.put_before(untimed("old older"));
    history.put_after(untimed("new"));
    assert_eq!(history.before(place + 1, any), Some((place, "typed")));
    assert_eq!(walked(&history), ["new", "typed", "older", "old"]);
}

#[test]
fn past_the_most_the_oldest_go_and_the_places_of_the_rest_stay() {
    let mut history = holding("first");
    let (first, _) = history.before(history.end(), any).expect("it");
    let many: Vec<String> = (0..10_000_u32).map(|nth| format!("c{nth}")).collect();
    for (nth, name) in many.iter().enumerate() {
        history.put_after(vec![entry((name, None))]);
        assert_eq!(history.end(), first + 2 + nth);
    }
    assert_eq!(walked(&history).len(), 10_000);
    // One who stands on what has gone goes on to the oldest there is.
    assert_eq!(history.before(first, any), None);
    assert_eq!(history.after(first, any), Some((first + 1, "c0")));
    history.put_before(untimed("no room"));
    assert_eq!(walked(&history).len(), 10_000);
}

#[test]
fn of_a_full_file_that_comes_late_as_many_of_the_newest_are_put_before_as_have_room() {
    let mut history = holding("typed since");
    let many: Vec<String> = (0..10_000_u32).map(|nth| format!("c{nth}")).collect();
    history.put_before(many.iter().map(|name| entry((name, None))).collect());
    let walk = walked(&history);
    assert_eq!(walk.len(), 10_000);
    assert_eq!(walk[..3], ["since", "typed", "c9999"]);
    assert_eq!(walk.last().map(String::as_str), Some("c2"));
}

// As they were noted here, and a moment before by the shell, whose file has
// them by the time it is read.
#[test]
fn two_or_three_that_ran_while_the_files_were_read_are_there_once() {
    let ran = [
        ("make", Some(100)),
        ("ls  -l", Some(102)),
        ("pwd", Some(109)),
    ];
    let shells = [("make", Some(99)), ("ls -l", Some(101)), ("pwd", Some(108))];
    for count in [2, 3] {
        for times in [true, false] {
            let mut history = History::new();
            history.put_after(entries(&ran));
            let was = history.end();
            let mut file = vec![("old", None)];
            file.extend(
                shells[..count]
                    .iter()
                    .map(|(name, at)| (*name, at.filter(|_| times))),
            );
            history.put_before(entries(&file));
            assert_eq!(walked(&history), ["pwd", "ls  -l", "make", "old"]);
            assert_eq!(history.end(), was, "and nobody is moved");
        }
    }
}

#[test]
fn the_same_two_run_an_hour_before_are_two_more() {
    let mut history = History::new();
    history.put_after(entries(&[("make", Some(5_000)), ("ls", Some(5_009))]));
    history.put_before(entries(&[("make", Some(100)), ("ls", Some(109))]));
    assert_eq!(walked(&history), ["ls", "make", "ls", "make"]);
}

#[test]
fn the_same_again_straight_after_is_one_wherever_it_comes_in() {
    let mut history = holding("ls ls");
    history.put_after(untimed("ls ls pwd"));
    history.put_before(untimed("pwd ls ls"));
    assert_eq!(walked(&history), ["pwd", "ls", "pwd"]);
    history.put_after(entries(&[("ls", None)]));
    assert_eq!(walked(&history), ["ls", "pwd", "ls", "pwd"]);
    assert_eq!(said(&untimed("ls")), [("ls", None)]);
}
