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

#[test]
fn an_entry_condition_belongs_to_the_modification() {
    let suffix = "tapped unless you control a Goblin.";
    let source = super::compositional(&format!("This creature enters {suffix}"));
    let each = super::compositional(&format!("Each creature you control enters {suffix}"));
    let many = super::compositional(&format!("Creatures you control enter {suffix}"));
    assert_eq!(each, many);
    let group = &many[0]["args"];
    assert_eq!(group["active"], "Battlefield");
    assert_eq!(group["event"]["Enter"]["objects"]["kind"], "AllOf");
    assert_eq!(source[0]["args"]["active"], "SourceEntering");
    assert_eq!(
        source[0]["args"]["event"]["Enter"]["objects"]["args"]["kind"],
        "Source"
    );
    assert_eq!(source[0]["args"]["body"], group["body"]);
    let step = &group["body"]["instructions"][0];
    assert_eq!(step["kind"], "If");
    assert_eq!(step["args"]["condition"]["kind"], "Not");
    let tap = &step["args"]["then"]["instructions"][0]["args"]["operation"];
    assert_eq!(tap["args"]["change"]["SetTapped"], true);
}

#[test]
fn editing_the_number_of_counters_preserves_the_group_and_tap() {
    let mut frame =
        super::compositional("Creatures you control enter tapped with two +1/+1 counters on them.");
    let program = &mut frame[0]["args"]["body"]["instructions"];
    let change = &mut program[1]["args"]["operation"]["args"]["change"];
    change["AddCounters"]["amount"]["args"] = super::node!(1);
    let text = super::printed(&frame);
    assert!(text.contains("counter on "), "{text}");
    assert_eq!(
        super::compositional(&text),
        super::compositional("Each creature you control enters tapped with a +1/+1 counter on it.")
    );
}

#[test]
fn counted_amounts_agree_independently_of_the_subject() {
    for text in [
        "This creature enters with two +1/+1 counter on it for each artifact you control.",
        "Creatures you control enter with a +1/+1 counters on them.",
        "Each creature you control enters tapped with two shield counters on them.",
        "Creatures you control enters tapped unless you control a Goblin.",
    ] {
        assert!(readings(text).is_empty(), "{text}");
    }
}
