//! A delayed action can name its moment first or last, and the moment does not limit the
//! action. Most sentences here are on no card.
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

const ACTIONS: [(&str, &str); 5] = [
    ("Exile target creature.", "return it to its owner's hand"),
    ("Create a 1/1 red Goblin creature token.", "sacrifice it"),
    ("Untap target creature.", "destroy that creature"),
    ("You gain 2 life.", "you lose 4 life"),
    ("You gain 2 life.", "create a Treasure token"),
];

/// The moment, and whether it can also follow its action.
const MOMENTS: [(&str, bool); 6] = [
    ("the beginning of the next end step", true),
    ("the beginning of the next upkeep", true),
    ("the beginning of the next turn's upkeep", true),
    ("the beginning of your next upkeep", true),
    ("the beginning of your next end step", false),
    ("the beginning of your next main phase", false),
];

fn capitalized(text: &str) -> String {
    text[..1].to_uppercase() + &text[1..]
}

#[test]
fn the_moment_comes_before_any_action() {
    for (first, action) in ACTIONS {
        for (moment, _) in MOMENTS {
            let read = only(&format!("{{T}}: {first} At {moment}, {action}."));
            assert!(read.contains("CreateDelayedTrigger"), "{moment}: {action}");
        }
    }
}

#[test]
fn the_moment_means_the_same_after_the_action() {
    for (first, action) in ACTIONS {
        for (moment, _) in MOMENTS.into_iter().filter(|(_, follows)| *follows) {
            let before = only(&format!("{{T}}: {first} At {moment}, {action}."));
            let after = only(&format!(
                "{{T}}: {first} {} at {moment}.",
                capitalized(action)
            ));
            assert_eq!(before, after, "{moment}: {action}");
        }
    }
}

#[test]
fn a_line_that_opens_with_end_of_combat_is_a_trigger() {
    let read = only("At end of combat, destroy all creatures blocked by this creature.");
    assert!(read.contains("CombatEnds"), "{read}");
    assert!(!read.contains("CreateDelayedTrigger"), "{read}");
}

#[test]
fn a_leading_count_makes_one_token_at_a_time() {
    let text = "When this creature enters, for each land you control, create a 1/1 green \
                Saproling creature ";
    only(&format!("{text}token."));
    assert!(readings(&format!("{text}tokens.")).is_empty());
}
