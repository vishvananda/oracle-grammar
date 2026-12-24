//! Preventing damage is read from its choices: how much, what damage, who deals it, who takes
//! it, how long and what follows. Most sentences here are on no card.
use crate::model::value::{Value, to_value};

fn reading(types: &[&str], text: &str) -> (Value, String) {
    let types: Vec<String> = types.iter().map(ToString::to_string).collect();
    let engine = crate::test_support::engine();
    let parsed = engine.parse_types("Test Ward", text, &types).unwrap();
    assert_eq!(parsed.readings.len(), 1, "{text}");
    let printed = engine
        .render("Test Ward", &parsed.readings[0], &types, 8)
        .unwrap();
    (to_value(&parsed.readings[0]).unwrap(), printed[0].clone())
}

/// The first replacement in a reading: its event, limit, duration and body.
fn shield(value: &Value) -> Value {
    fn find(value: &Value) -> Option<&Value> {
        if value["event"] != Value::Null && value["body"] != Value::Null {
            return Some(value);
        }
        match value {
            Value::Array(items) => items.iter().find_map(find),
            Value::Object(fields) => fields.values().find_map(find),
            _ => None,
        }
    }
    find(value).expect("a shield").clone()
}

#[test]
fn amount_damage_source_recipient_and_duration_are_chosen_apart() {
    for (limit, all) in [("all", true), ("the next 3", false)] {
        for (kind, damage) in [
            ("", "Any"),
            ("combat ", "Combat"),
            ("noncombat ", "Noncombat"),
        ] {
            for (duration, until) in [("this turn", "EndOfTurn"), ("this combat", "EndOfCombat")] {
                for (event, sourced, aimed) in [
                    ("", false, false),
                    (" to you", false, true),
                    (" by creatures you control", true, false),
                    (" to you by red sources", true, true),
                ] {
                    let text = format!(
                        "Prevent {limit} {kind}damage that would be dealt{event} {duration}."
                    );
                    let made = shield(&reading(&["Instant"], &text).0);
                    let event = &made["event"]["Damage"];
                    assert_eq!(made["limit"] == "UntilExpired", all, "{text}");
                    assert_eq!(made["duration"], until, "{text}");
                    assert_eq!(event["kind"], damage, "{text}");
                    assert_eq!(event["sources"]["kind"] != "Any", sourced, "{text}");
                    assert_eq!(event["recipients"] != "Any", aimed, "{text}");
                }
            }
        }
    }
}

#[test]
fn new_combinations_print_as_they_read() {
    for text in [
        "Prevent all noncombat damage that would be dealt to you this turn by a red source of your choice.",
        "Prevent the next 3 combat damage that would be dealt to any target this turn.",
        "Prevent the next 2 damage that would be dealt to target creature this turn. You gain life equal to the damage prevented this way.",
    ] {
        assert_eq!(reading(&["Instant"], text).1, text);
    }
}

/// What the damage would be dealt to is not the ability's own card.
#[test]
fn a_follow_up_on_the_damaged_creature_keeps_its_own_rule() {
    for (types, text) in [
        (
            &["Creature"][..],
            "If damage would be dealt to another creature you control, prevent that damage. Put a +1/+1 counter on that creature for each 1 damage prevented this way.",
        ),
        (
            &["Artifact"][..],
            "If equipped creature would be dealt damage, prevent that damage and put that many +1/+1 counters on it.",
        ),
    ] {
        let body = shield(&reading(types, text).0)["body"].to_string();
        assert!(body.contains("EventSubject"), "{body}");
        assert!(!body.contains("\"Source\""), "{body}");
    }
}

/// General clauses must not take over how cards of another shape print.
#[test]
fn general_shields_leave_other_wordings_as_the_default() {
    for (types, text) in [
        (
            &["Instant"][..],
            "Prevent all damage that would be dealt to target creature this turn.",
        ),
        (
            &["Enchantment"][..],
            "All damage that would be dealt to you is dealt to enchanted creature instead.",
        ),
    ] {
        assert_eq!(reading(types, text).1, text);
    }
}

/// "Damage X would deal" and "damage that would be dealt by X" mean the same.
#[test]
fn both_voices_name_the_same_sources() {
    for who in [
        "creatures",
        "attacking creatures",
        "target creature",
        "up to two target creatures",
        "this creature",
        "creatures you don't control",
    ] {
        let active =
            format!("When this creature enters, prevent all damage {who} would deal this turn.");
        let passive = format!(
            "When this creature enters, prevent all damage that would be dealt by {who} this turn."
        );
        assert_eq!(
            reading(&["Creature"], &active).0,
            reading(&["Creature"], &passive).0,
            "{who}"
        );
    }
}
