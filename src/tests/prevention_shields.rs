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

/// What a replacement does once the damage is prevented.
fn aftermath(types: &[&str], text: &str) -> String {
    let body = shield(&reading(types, text).0)["body"].to_string();
    body.split_once("PreventDamage")
        .expect("a prevention")
        .1
        .to_string()
}

/// What the damage would be dealt to is not the ability's own card.
#[test]
fn it_and_that_creature_are_what_the_damage_would_be_dealt_to() {
    let holder = r#"{"kind":"Source"}"#;
    for event in [
        "damage would be dealt to a creature you control",
        "damage would be dealt to another creature you control",
        "a source would deal damage to a creature you control",
        "damage would be dealt to equipped creature",
        "equipped creature would be dealt damage",
        "equipped creature would be dealt noncombat damage",
    ] {
        for after in [
            ". Tap that creature.",
            ". Tap it.",
            ". Its controller draws a card.",
            ". Put a +1/+1 counter on that creature for each 1 damage prevented this way.",
            " and put that many +1/+1 counters on it.",
            " and remove a +1/+1 counter from that creature.",
        ] {
            let text = format!("If {event}, prevent that damage{after}");
            let made = aftermath(&["Artifact"], &text);
            assert!(made.contains("EventSubject"), "{text}: {made}");
            assert!(!made.contains(holder), "{text}: {made}");
        }
        let text = format!("If {event}, prevent that damage. Tap this artifact.");
        let made = aftermath(&["Artifact"], &text);
        assert!(made.contains(holder), "{text}: {made}");
        assert!(!made.contains("EventSubject"), "{text}: {made}");
    }
}

/// A noun that contradicts the event's own noun names nothing.
#[test]
fn that_land_is_not_a_creature_the_damage_would_be_dealt_to() {
    for event in [
        "damage would be dealt to a creature you control",
        "damage would be dealt to another creature you control",
        "a source would deal damage to a creature you control",
    ] {
        let text = format!("If {event}, prevent that damage. Tap that land.");
        let types = ["Artifact".to_string()];
        let parsed = crate::test_support::engine().parse_types("Test Ward", &text, &types);
        assert!(
            parsed.map_or(true, |parsed| parsed.readings.is_empty()),
            "{text}"
        );
    }
}

/// Damage to a player leaves the permanent that would deal it, when the event names one.
#[test]
fn that_creature_is_what_would_deal_damage_to_a_player() {
    let made = aftermath(
        &["Enchantment"],
        "If a creature would deal combat damage to you, prevent that damage and put a -1/-1 counter on that creature.",
    );
    assert!(
        made.contains(r#"{"kind":"Damage","args":"Source"}"#),
        "{made}"
    );
}

/// The ability's own card is not what "that creature" names just because nothing else is.
#[test]
fn that_creature_needs_one_creature_to_name() {
    let types = ["Creature".to_string()];
    for event in [
        "damage would be dealt to you",
        "damage would be dealt to you or a permanent you control",
        "a creature would deal combat damage to a creature you control",
    ] {
        for after in [
            "and put a +1/+1 counter on that creature",
            "and put a +1/+1 counter on it",
        ] {
            let text = format!("If {event}, prevent that damage {after}.");
            let parsed = crate::test_support::engine().parse_types("Test Ward", &text, &types);
            assert!(
                parsed
                    .as_ref()
                    .map_or(true, |parsed| parsed.readings.is_empty()),
                "{text}: {parsed:?}"
            );
        }
        let text =
            format!("If {event}, prevent that damage and put a +1/+1 counter on this creature.");
        assert!(
            aftermath(&["Creature"], &text).contains(r#"{"kind":"Source"}"#),
            "{text}"
        );
    }
}

/// Damage to the card itself leaves "it" and "that creature" that same card.
#[test]
fn damage_to_the_card_itself_leaves_its_references_alone() {
    let made = |after: &str| {
        aftermath(
            &["Creature"],
            &format!("If damage would be dealt to this creature, prevent that damage. {after}"),
        )
    };
    assert_eq!(made("Tap it."), made("Tap this creature."));
    assert_eq!(made("Tap that creature."), made("Tap this creature."));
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
