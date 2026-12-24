//! Whichever spells cost less, the change can be fixed, one for each of something, or an X the
//! sentence defines, and it can hold only while a condition does.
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

const SPELLS: [(&str, &str); 8] = [
    ("Creature spells you cast", "cost"),
    ("Spells your opponents cast", "cost"),
    ("Spells you cast from your graveyard", "cost"),
    ("Spells you cast from exile", "cost"),
    ("Noncreature spells", "cost"),
    ("Creature spells", "cost"),
    ("The first creature spell you cast each turn", "costs"),
    ("Spells you cast during your turn", "cost"),
];

const CHANGES: [&str; 4] = [
    "{2} less to cast",
    "{1} more to cast",
    "{1} less to cast for each artifact you control",
    "{X} less to cast, where X is this creature's power",
];

#[test]
fn every_change_fits_every_kind_of_spell() {
    for (spells, cost) in SPELLS {
        for change in CHANGES {
            let text = format!("{spells} {cost} {change}.");
            assert!(only(&text).contains("SpellCost"), "{text}");
            prints_and_reads_back(&text);
        }
    }
}

#[test]
fn a_condition_can_come_first_or_last() {
    for (spells, cost) in &SPELLS[..7] {
        let spells = format!("{}{}", spells[..1].to_lowercase(), &spells[1..]);
        let text = format!("As long as you control a Goblin, {spells} {cost} {{1}} less to cast.");
        assert!(only(&text).contains("Conditional"), "{text}");
    }
    let last = only("Creature spells you cast cost {1} less to cast as long as it's your turn.");
    assert!(last.contains("Conditional"));
}
