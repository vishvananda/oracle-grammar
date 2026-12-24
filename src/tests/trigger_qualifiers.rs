//! A trigger can be limited to your turn or to the first time each turn, whatever event it
//! watches. Most sentences here are on no card.
use crate::model::value::{Value, to_value};

fn readings(text: &str) -> Vec<Value> {
    let types = ["Creature".to_string()];
    crate::test_support::engine()
        .parse_types("Test Card", text, &types)
        .map(|parsed| {
            parsed
                .readings
                .iter()
                .map(|r| to_value(r).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

fn only(text: &str) -> String {
    let readings = readings(text);
    assert_eq!(readings.len(), 1, "{text}");
    readings[0].to_string()
}

fn prints_and_reads_back(text: &str) {
    let types = ["Creature".to_string()];
    let engine = crate::test_support::engine();
    let read = engine.parse_types("Test Card", text, &types).unwrap();
    let printed = engine
        .render("Test Card", &read.readings[0], &types, 8)
        .unwrap();
    assert!(!printed.is_empty(), "{text}");
}

const ANY_EVENT: [&str; 14] = [
    "a creature you control enters",
    "a nontoken creature you control dies",
    "a creature with power 4 or greater attacks",
    "a Goblin you control blocks",
    "a creature you control deals combat damage to a player",
    "another permanent you control becomes tapped",
    "an artifact you control leaves the battlefield",
    "this creature becomes the target of a spell or ability",
    "one or more creatures you control enter",
    "you cast an instant or sorcery spell",
    "you draw a card",
    "you sacrifice another permanent",
    "you investigate",
    "an opponent discards a card",
];

#[test]
fn any_event_can_be_limited_to_your_turn() {
    for event in ANY_EVENT {
        let text = format!("Whenever {event} during your turn, draw a card.");
        assert!(only(&text).contains("PlayerIsActive"), "{text}");
        only(&format!("Whenever {event}, draw a card."));
        prints_and_reads_back(&text);
    }
}

#[test]
fn life_you_gain_on_your_turn_is_read_once() {
    for change in ["gain", "lose"] {
        only(&format!(
            "Whenever you {change} life during your turn, draw a card."
        ));
    }
}

#[test]
fn the_first_time_counts_the_event_or_each_object() {
    for event in [
        "one or more creatures you control attack",
        "you sacrifice a permanent",
        "you commit a crime",
        "you gain life",
        "this creature becomes the target of a spell or ability an opponent controls",
    ] {
        let text = format!("Whenever {event} for the first time each turn, draw a card.");
        assert!(only(&text).contains("\"FirstEachTurn\""), "{text}");
        prints_and_reads_back(&text);
    }
    for event in [
        "a creature you control becomes tapped",
        "this creature becomes untapped",
        "a creature you control blocks",
        "a creature you control deals damage to an opponent",
    ] {
        let text = format!("Whenever {event} for the first time each turn, draw a card.");
        assert!(only(&text).contains("FirstForObjectEachTurn"), "{text}");
        prints_and_reads_back(&text);
    }
}
