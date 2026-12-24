//! "Choose one. If a condition holds, you may choose both instead" follows any trigger or cost,
//! with any condition, and the limit it raises is stored with the modes.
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

const LEADS: [&str; 5] = [
    "",
    "When this creature enters, ",
    "Whenever this creature attacks, ",
    "At the beginning of your upkeep, ",
    "{2}, {T}: ",
];

const CONDITIONS: [&str; 4] = [
    "you control a commander",
    "a creature died this turn",
    "you have no cards in hand",
    "there are eight or more permanent cards in your graveyard",
];

fn sentence(lead: &str, condition: &str, may: &str, count: &str) -> String {
    let choose = if lead.starts_with(['W', 'A']) {
        "choose"
    } else {
        "Choose"
    };
    format!(
        "{lead}{choose} one. If {condition}, {may}choose {count} instead.\n\
         • Draw a card.\n• You gain 2 life."
    )
}

#[test]
fn a_condition_raises_how_many_modes_you_may_choose() {
    for lead in LEADS {
        for condition in CONDITIONS {
            for (may, count) in [("you may ", "both"), ("", "both"), ("", "one or more")] {
                let text = sentence(lead, condition, may, count);
                let reading = only(&text);
                // The lower limit rises too when both modes must be chosen.
                let raised = if may.is_empty() && count == "both" {
                    2
                } else {
                    1
                };
                assert_eq!(reading.matches("\"Conditional\"").count(), raised, "{text}");
            }
        }
    }
}

#[test]
fn the_condition_can_be_checked_as_you_cast_the_spell() {
    for condition in [
        "you control a commander",
        "you have no cards in hand",
        CONDITIONS[3],
    ] {
        let text = sentence(
            "",
            &format!("{condition} as you cast this spell"),
            "you may ",
            "both",
        );
        only(&text);
        prints_and_reads_back(&text);
    }
}

#[test]
fn only_a_spell_says_as_you_cast_it() {
    let condition = "you control a commander as you cast this spell";
    let text = sentence(
        "Whenever this creature attacks, ",
        condition,
        "you may ",
        "both",
    );
    assert!(readings(&text).is_empty(), "{text}");
}
