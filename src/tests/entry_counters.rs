//! Creatures can enter with additional counters, however the number is counted and whether
//! one creature or many are named. Most sentences here are on no card.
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

const EACH: [&str; 3] = [
    "each other creature you control",
    "each other Goblin you control",
    "each creature you control with flying",
];

const MANY: [&str; 3] = [
    "creatures you control",
    "other creatures you control",
    "nontoken creatures you control",
];

/// How many counters, with the pronoun left out.
const COUNTS: [&str; 5] = [
    "an additional +1/+1 counter on @ for each artifact you control",
    "an additional flying counter on @ for each creature that died under your control this turn",
    "X additional +1/+1 counters on @, where X is the number of cards in your hand",
    "an additional X +1/+1 counters on @, where X is the number of cards in your hand",
    "a number of additional shield counters on @ equal to this creature's power",
];

fn capitalized(text: &str) -> String {
    text[..1].to_uppercase() + &text[1..]
}

#[test]
fn any_count_fits_one_creature_or_many() {
    for count in COUNTS {
        for (subjects, verb, pronoun) in [(EACH, "enters", "it"), (MANY, "enter", "them")] {
            for subject in subjects {
                let subject = capitalized(subject);
                let count = count.replace('@', pronoun);
                let read = only(&format!("{subject} {verb} with {count}."));
                assert!(read.contains("AddCounters"), "{subject}: {count}");
            }
        }
    }
}

#[test]
fn the_pronoun_agrees_with_the_creatures() {
    for text in [
        "Creatures you control enter with an additional +1/+1 counter on it for each artifact \
         you control.",
        "Each other creature you control enters with an additional +1/+1 counter on them for \
         each artifact you control.",
    ] {
        assert!(readings(text).is_empty(), "{text}");
    }
}
