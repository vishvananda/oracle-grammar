//! "You may sacrifice a creature. If you do, return that card" names the creature just
//! sacrificed: never the ability's source, nor what was sacrificed to activate it.
use crate::model::value::{Value, to_value};

fn readings(text: &str) -> Vec<Value> {
    let types = ["Artifact".to_string()];
    let engine = crate::test_support::engine();
    engine
        .parse_types("Test Relic", text, &types)
        .map(|parsed| {
            parsed
                .readings
                .iter()
                .map(|r| to_value(r).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn that_card_after_a_payment_is_not_the_source_or_its_cost() {
    for cost in ["{T}", "{2}, {T}, Sacrifice this artifact"] {
        for paid in ["sacrifice a creature", "discard a card"] {
            for done in [
                "return that card to the battlefield tapped",
                "return that card to its owner's hand",
                "exile that card",
            ] {
                let text = format!("{cost}: You may {paid}. If you do, {done}.");
                for reading in readings(&text) {
                    let body = reading[0]["args"]["body"].to_string();
                    assert!(!body.contains("\"Activation\""), "{text}");
                    assert!(!body.contains("\"Source\""), "{text}");
                }
            }
        }
    }
}

#[test]
fn the_card_sacrificed_to_activate_is_still_that_card() {
    let read = readings("{2}, {T}, Sacrifice this artifact: Return that card to the battlefield.");
    assert_eq!(read.len(), 1);
    assert!(read[0].to_string().contains("\"Activation\""));
}

#[test]
fn the_creature_just_sacrificed_returns_with_its_counters() {
    let read = readings(
        "{2}, {T}, Sacrifice this artifact: You may sacrifice a creature. If you do, return that \
         card to the battlefield under its owner's control with three +1/+1 counters on it and you \
         become the monarch.",
    );
    assert_eq!(read.len(), 1);
    assert!(read[0].to_string().contains("\"Resolution\""));
}
