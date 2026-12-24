//! "If one or more +1/+1 counters would be put on a creature you control, twice that many +1/+1
//! counters are put on it instead" is read from its choices: which counters, on what, put by
//! whom, and how many instead. Most sentences here are on no card.
use crate::model::value::{Value, to_value};

fn readings(text: &str) -> Vec<Value> {
    let types = ["Creature".to_string()];
    let engine = crate::test_support::engine();
    engine
        .parse_types("Test Keeper", text, &types)
        .map(|parsed| {
            parsed
                .readings
                .iter()
                .map(|r| to_value(r).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

/// The one reading's event and the number of counters put instead.
fn changed(text: &str) -> (Value, Value) {
    let read = readings(text);
    assert_eq!(read.len(), 1, "{text}");
    let made = &read[0][0]["args"];
    let change = &made["body"]["instructions"][0]["args"]["operation"]["args"]["change"];
    (
        made["event"]["Counters"].clone(),
        change["SetAmount"].clone(),
    )
}

const ACTORS: [(&str, &str, &str); 3] = [
    ("", "One or more {} would be put on {}", "{} are put on {}"),
    ("One", "You would put one or more {} on {}", "put {} on {}"),
    (
        "OpponentsOf",
        "An opponent would put one or more {} on {}",
        "they put {} on {}",
    ),
];

fn sentence(event: &str, change: &str, words: [&str; 4]) -> String {
    let fill =
        |form: &str, first: &str, then: &str| form.replacen("{}", first, 1).replacen("{}", then, 1);
    let [counters, on, number, back] = words;
    let event = fill(event, counters, on);
    let (first, rest) = event.split_at(1);
    let change = fill(change, number, back);
    format!("If {}{rest}, {change} instead.", first.to_lowercase())
}

#[test]
fn counters_recipient_player_and_number_are_chosen_apart() {
    for (actor, event, change) in ACTORS {
        for (kind, again) in [
            ("counters", "of each of those kinds of counters"),
            ("+1/+1 counters", "+1/+1 counters"),
            ("charge counters", "charge counters"),
        ] {
            for (on, back) in [
                ("a permanent you control", "it"),
                ("another creature you control", "that creature"),
                ("a permanent or player", "that permanent or player"),
            ] {
                for (number, operation) in [
                    ("twice that many", "Multiply"),
                    ("that many plus two", "Add"),
                ] {
                    let number = format!("{number} {again}");
                    let text = sentence(event, change, [kind, on, &number, back]);
                    let (event, amount) = changed(&text);
                    assert_eq!(event["kind"] == Value::Null, kind == "counters", "{text}");
                    assert_eq!(
                        event["players"] != Value::Null,
                        on.ends_with("player"),
                        "{text}"
                    );
                    assert_eq!(event["by"]["kind"].as_str().unwrap_or(""), actor, "{text}");
                    assert_eq!(amount["kind"], operation, "{text}");
                }
            }
        }
    }
}

/// The change says the same counters, recipient and player as the event, or it is another
/// event altogether.
#[test]
fn a_change_to_other_counters_is_not_read() {
    let twice = "twice that many +1/+1 counters";
    for (actor, event, _) in ACTORS {
        for (other, _, change) in ACTORS {
            let words = ["+1/+1 counters", "a creature you control", twice, "it"];
            // "Are put" says nothing of who puts them.
            let fits = other == actor || other.is_empty();
            let text = sentence(event, change, words);
            assert_eq!(readings(&text).len(), usize::from(fits), "{text}");
        }
    }
    let (_, event, change) = ACTORS[0];
    for (on, number, back) in [
        (
            "a creature you control",
            "twice that many -1/-1 counters",
            "it",
        ),
        (
            "a creature you control",
            "twice that many of each of those kinds of counters",
            "it",
        ),
        ("a creature you control", twice, "that artifact"),
        ("a creature you control", twice, "that permanent or player"),
        ("a permanent or player", twice, "it"),
    ] {
        let text = sentence(event, change, ["+1/+1 counters", on, number, back]);
        assert!(readings(&text).is_empty(), "{text}");
    }
}

#[test]
fn or_on_yourself_leaves_other_players_alone() {
    let text = "If you would put one or more counters on a creature you control or on yourself, put that many plus one of each of those kinds of counters on that permanent or player instead.";
    let (event, _) = changed(text);
    assert_eq!(event["players"]["kind"], "One");
    assert_eq!(event["players"]["args"]["kind"], "AbilityController");
}

/// An event is changed only in ways it can be.
#[test]
fn an_outcome_belongs_to_its_event() {
    for text in [
        "If you would draw a card, instead flip two coins and ignore one.",
        "If a creature an opponent controls would die, instead roll that many dice plus one and ignore the lowest roll.",
        "If you would roll one or more dice, exile it instead.",
        "If you would flip a coin, that player skips that draw instead.",
        "If a creature an opponent controls would die, you may skip that step instead. If you do, you gain 2 life.",
    ] {
        assert!(readings(text).is_empty(), "{text}");
    }
    for text in [
        "If you would flip a coin, instead flip two coins and ignore one.",
        "If you would roll one or more dice, instead roll that many dice plus one and ignore the lowest roll.",
        "If a creature an opponent controls would die, exile it instead.",
        "If a player would draw a card, that player skips that draw instead.",
        "If you would begin your draw step, you may skip that step instead. If you do, you gain 2 life.",
    ] {
        assert_eq!(readings(text).len(), 1, "{text}");
    }
}
