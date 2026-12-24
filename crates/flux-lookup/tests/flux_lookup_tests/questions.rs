use std::sync::Arc;
use std::thread;

use flux_lookup::Questions;

#[test]
fn they_are_taken_in_order_and_whoever_asks_says_where_a_new_one_goes() {
    let questions = Questions::default();
    for number in [1_u8, 2, 3] {
        questions.change(|waiting| waiting.push_back(number));
    }
    questions.change(|waiting| waiting[1] = 9);
    let taken: Vec<Option<u8>> = (0..3_u8).map(|_| questions.next()).collect();
    assert_eq!(taken, [Some(1), Some(9), Some(3)]);
}

#[test]
fn one_who_waits_is_given_what_comes_and_none_once_it_is_closed() {
    let questions = Arc::new(Questions::default());
    let of_the_thread = Arc::clone(&questions);
    let waits = thread::spawn(move || {
        let mut taken = Vec::new();
        while let Some(asked) = of_the_thread.next() {
            taken.push(asked);
        }
        taken
    });
    questions.change(|waiting| waiting.push_back("one"));
    questions.close(|_| true);
    assert_eq!(waits.join().expect("it ends"), ["one"]);
}

#[test]
fn once_closed_only_what_is_still_to_be_done_is_given() {
    let questions = Questions::default();
    questions.change(|waiting| waiting.extend([1_u8, 2, 3, 4]));
    questions.close(|number| number % 2 == 0);
    let taken: Vec<Option<u8>> = (0..3_u8).map(|_| questions.next()).collect();
    assert_eq!(taken, [Some(2), Some(4), None]);
}
