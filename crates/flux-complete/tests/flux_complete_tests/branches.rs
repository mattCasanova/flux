use flux_complete::Kind;

use crate::helpers::{BRANCH, after, answer, at, offered, one, tabbed};

#[test]
fn the_word_whole_filters_them_and_they_stay_in_the_order_they_came() {
    let found = [
        one("main", Kind::Branch { is_current: true }),
        one("fix/y", BRANCH),
        one("feat/x", BRANCH),
    ];
    let names = |line| offered(line, &found);
    assert_eq!(names("git checkout "), ["main", "fix/y", "feat/x"]);
    assert_eq!(names("git checkout f"), ["fix/y", "feat/x"]);
    assert_eq!(names("git checkout feat/"), ["feat/x"]);
    assert_eq!(names("git checkout feat/q"), [""; 0]);
    let asked = at("git checkout ");
    let answer = answer(&asked, &found);
    let fits = asked.fits(&answer).expect("it was found for this");
    let says = fits.those.into_iter().map(|fits| asked.row(fits).says);
    assert_eq!(
        says.collect::<Vec<_>>(),
        ["Checked out", "Branch", "Branch"]
    );
}

#[test]
fn one_taken_is_written_over_the_word_as_the_shell_must_read_it() {
    for (typed, name, line) in [
        ("git checkout feat/", "feat/x", "git checkout feat/x|"),
        ("git checkout 'fe", "feat/x", "git checkout 'feat/x'|"),
        ("git switch ", "a&b", "git switch a\\&b|"),
        // It is no path, so it is not said to be in this folder.
        ("git switch ", "+x", "git switch +x|"),
        ("git switch fe|z", "feat/x", "git switch feat/x|z"),
        ("git switch fe|at/x", "feat/x", "git switch feat/x|"),
    ] {
        let branch = one(name, BRANCH);
        assert_eq!(after(typed, &at(typed).takes(&branch)), line, "{typed:?}");
    }
    let two = [one("feat/x", BRANCH), one("feat/y", BRANCH)];
    let line = tabbed("git switch f", &two);
    assert_eq!(line.as_deref(), Some("git switch feat/|"));
}
