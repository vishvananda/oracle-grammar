//! "If a source would deal damage to a player, it deals double that damage instead" is read
//! from its choices: who deals what damage to whom, how much is dealt instead, for how long,
//! and whether the recipient is named again. Most sentences here are on no card.
use crate::model::value::{Value, to_value};

const DOUBLE: &str = "it deals double that damage";

fn readings(types: &[&str], text: &str) -> Vec<Value> {
    let types: Vec<String> = types.iter().map(ToString::to_string).collect();
    let engine = crate::test_support::engine();
    engine
        .parse_types("Test Forge", text, &types)
        .map(|parsed| {
            parsed
                .readings
                .iter()
                .map(|r| to_value(r).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

fn found<'v>(value: &'v Value, name: &str) -> Option<&'v Value> {
    match value {
        Value::Array(items) => items.iter().find_map(|item| found(item, name)),
        Value::Object(fields) => fields
            .get(name)
            .or_else(|| fields.values().find_map(|field| found(field, name))),
        _ => None,
    }
}

/// The one reading's event and the amount dealt instead.
fn changed(types: &[&str], text: &str) -> (Value, Value) {
    let read = readings(types, text);
    assert_eq!(read.len(), 1, "{text}");
    let part = |name| found(&read[0], name).expect(text).clone();
    (part("Damage"), part("SetAmount"))
}

#[test]
fn dealer_damage_recipient_and_amount_are_chosen_apart() {
    for (dealer, source_kind) in [
        ("a source", "Any"),
        ("a red source you control", "Any"),
        ("a Dragon source you control", "Any"),
        ("a spell", "Spell"),
        ("a red spell", "Spell"),
        ("an artifact creature you control", "Permanent"),
        ("equipped creature", "Permanent"),
    ] {
        for (damage, kind) in [
            ("damage", "Any"),
            ("combat damage", "Combat"),
            ("noncombat damage", "Noncombat"),
        ] {
            for (to, recipients) in [
                ("", None),
                (" to an opponent", Some("Players")),
                (" to a creature an opponent controls", Some("Objects")),
                (" to a player or battle", Some("ObjectsAndPlayers")),
            ] {
                for (amount, operation) in [
                    ("triple that damage", "Multiply"),
                    ("twice that much damage", "Multiply"),
                    ("that much damage plus 2", "Add"),
                    ("that much damage minus 1", "Subtract"),
                    ("half that damage, rounded down,", "Divide"),
                    ("3 damage", "Constant"),
                ] {
                    let text =
                        format!("If {dealer} would deal {damage}{to}, it deals {amount} instead.");
                    let (event, dealt) = changed(&["Artifact"], &text);
                    assert_eq!(event["source_kind"], source_kind, "{text}");
                    assert_eq!(event["kind"], kind, "{text}");
                    match recipients {
                        Some(shape) => {
                            assert_ne!(event["recipients"][shape], Value::Null, "{text}")
                        }
                        None => assert_eq!(event["recipients"], "Any", "{text}"),
                    }
                    assert_eq!(dealt["kind"], operation, "{text}");
                }
            }
        }
    }
}

/// Naming the recipient again adds nothing to the reading.
#[test]
fn the_recipient_may_be_named_again() {
    for (to, again) in [
        ("a permanent or player", "that permanent or player"),
        ("a player", "that player"),
        ("an opponent", "that player"),
        ("you", "you"),
        ("a creature", "that creature"),
        ("a creature an opponent controls", "that creature"),
        ("a creature an opponent controls", "that permanent"),
        ("a creature or player", "that permanent or player"),
        ("a creature or player", "that creature or player"),
        ("this creature", "this creature"),
        ("equipped creature", "equipped creature"),
        (
            "an opponent or a permanent an opponent controls",
            "that player or permanent",
        ),
    ] {
        for (before, when) in [
            ("If", ""),
            ("Until your next turn, if", ""),
            ("If", " this turn"),
        ] {
            let types: &[&str] = match (before, when, to) {
                ("If", "", _) | (_, _, "this creature" | "equipped creature") => &["Creature"],
                _ => &["Instant"],
            };
            if types == ["Creature"] && (before, when) != ("If", "") {
                continue;
            }
            let start = format!("{before} a source would deal damage to {to}{when}, {DOUBLE}");
            let short = readings(types, &format!("{start} instead."));
            let long = readings(types, &format!("{start} to {again} instead."));
            assert_eq!(short.len(), 1, "{start}");
            assert_eq!(short, long, "{start} to {again}");
        }
    }
}

/// "To a creature an opponent controls ... to that player" would deal it to someone else.
#[test]
fn a_different_recipient_is_not_the_same_damage() {
    for (to, other) in [
        ("a creature an opponent controls", "that player"),
        ("a creature", "that land"),
        ("an opponent", "that creature"),
        ("an opponent", "you"),
        ("you", "that player"),
        ("a creature or player", "that player"),
        ("a permanent or player", "that creature"),
        ("this creature", "that player"),
        ("equipped creature", "enchanted creature"),
    ] {
        let text = format!("If a source would deal damage to {to}, {DOUBLE} to {other} instead.");
        assert!(readings(&["Creature"], &text).is_empty(), "{text}");
    }
}

/// Damage, mana and counters are each scaled in their own words.
#[test]
fn mana_is_scaled_as_mana() {
    let mana = "If you tap a permanent for mana, it produces twice as much of that mana instead.";
    let types = ["Enchantment".to_string()];
    let engine = crate::test_support::engine();
    let parsed = engine.parse_types("Test Forge", mana, &types).unwrap();
    let printed = engine.render("Test Forge", &parsed.readings[0], &types, 8);
    assert_eq!(printed.unwrap()[0], mana);
    let mixed = format!("If you tap a permanent for mana, {DOUBLE} instead.");
    assert!(readings(&["Enchantment"], &mixed).is_empty(), "{mixed}");
}
