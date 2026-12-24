//! Readings of a text dropped before binding, as they could add none of their own.
use crate::engine::candidates::distinct;
use crate::model::value::{Value, node};
use std::rc::Rc;

fn it(at: u64) -> Value {
    node!({"$sym": "it", "args": [], "at": at})
}

fn kept(values: &[Value]) -> Vec<Value> {
    distinct(values.iter().cloned().map(Rc::new).collect())
        .iter()
        .map(|value| Value::clone(value))
        .collect()
}

#[test]
fn candidates_that_differ_only_in_where_words_stand_are_one() {
    // The same words in the same order, then in the other order.
    let one = node!({"left": it(2), "right": it(7)});
    let moved = node!({"left": it(3), "right": it(9)});
    let swapped = node!({"left": it(7), "right": it(2)});
    let shared = node!({"left": it(4), "right": it(4)});
    let values = [one.clone(), moved, swapped.clone(), shared.clone()];
    assert_eq!(kept(&values), [one, swapped, shared]);
    // A plain number under `at` is a meaning, not a place.
    let plain = [node!({"at": 1}), node!({"at": 2})];
    assert_eq!(kept(&plain), plain);
}

#[test]
fn a_reference_needs_its_marker_unless_every_candidate_lacks_one() {
    let token = node!([{"$sym": "created_reference_single", "args": [], "at": 5}]);
    let counter = node!([{"$sym": "counter_reference_single", "args": [], "at": 5}]);
    let plain = node!([it(5)]);
    let made = node!([
        {"$sym": "created_result", "args": [], "at": 1},
        {"$sym": "created_reference_single", "args": [], "at": 5},
    ]);
    let values = [token.clone(), made.clone(), counter.clone(), plain.clone()];
    assert_eq!(kept(&values), [made, plain]);
    // Binding then says what is wrong with each.
    let lacking = [token, counter];
    assert_eq!(kept(&lacking), lacking);
}

/// The counter's object, the token and the ability's own "it" stay separate readings
/// where a text supplies them.
#[test]
fn a_supplied_token_keeps_its_reading() {
    let types = vec!["Sorcery".to_string()];
    let text = "Create a 1/1 white Soldier creature token. It gains haste until end of turn.";
    let parsed = crate::test_support::engine()
        .parse_types("Test Muster", text, &types)
        .unwrap();
    assert!(!parsed.readings.is_empty());
    assert!(
        parsed
            .readings
            .iter()
            .any(|reading| reading.to_string().contains("\"Created\"")),
        "{:#?}",
        parsed.readings
    );
}
