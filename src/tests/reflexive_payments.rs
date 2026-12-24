//! "When you do" follows tapping one permanent or exiling cards from your graveyard, and each
//! such sentence is read once.
use crate::model::value::{Value, to_value};

fn readings(text: &str) -> Vec<Value> {
    let types = ["Creature".to_string()];
    crate::test_support::engine()
        .parse_types("Test Choice", text, &types)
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

#[test]
fn when_you_do_follows_tapping_one_permanent() {
    for permanent in ["creature", "artifact"] {
        let text = format!(
            "Whenever this creature attacks, you may tap an untapped {permanent} you control. When you do, draw a card."
        );
        assert!(only(&text).contains("ChangeTapState"), "{text}");
    }
}

#[test]
fn exiling_cards_from_your_graveyard_is_read_once() {
    for cards in ["a card", "one card", "two cards", "a creature card"] {
        only(&format!(
            "When this creature enters, you may exile {cards} from your graveyard. When you do, draw two cards."
        ));
    }
}
