//! Any replacement can wait for a condition or for a turn.
use super::*;
use crate::model::{ir::Characteristics, mtg_types::CardType};

const REPLACEMENTS: [&str; 4] = [
    "if you would draw a card, draw two cards instead.",
    "if a source would deal damage to you, prevent 1 of that damage.",
    "if one or more tokens would be created under your control, twice that many of those tokens \
     are created instead.",
    "if one or more +1/+1 counters would be put on a creature you control, twice that many +1/+1 \
     counters are put on it instead.",
];

fn only(text: &str) -> serde_json::Value {
    let context = Characteristics {
        card_types: vec![CardType::Enchantment],
        supertypes: Vec::new(),
        subtypes: Vec::new(),
        mana_cost: None,
        color_indicator: Vec::new(),
        power_toughness: None,
        loyalty: None,
        defense: None,
    };
    let readings = engine()
        .parse_card("Example", text, &context)
        .unwrap_or_else(|error| panic!("{text}: {error:?}"))
        .readings;
    assert_eq!(readings.len(), 1, "{text}");
    serde_json::to_value(&readings[0].abilities[0]).unwrap()
}

#[test]
fn any_replacement_can_wait_for_a_condition() {
    for replacement in REPLACEMENTS {
        let mut capital = replacement.to_owned();
        capital[..1].make_ascii_uppercase();
        let plain = only(&capital);
        assert_eq!(plain["kind"], "Replacement", "{capital}");
        for lead in ["As long as you control a Goblin", "During your turn"] {
            let gated = only(&format!("{lead}, {replacement}"));
            assert_eq!(gated["kind"], "Conditional", "{lead}, {replacement}");
            assert_eq!(gated["args"]["then"][0], plain, "{lead}, {replacement}");
        }
    }
}
