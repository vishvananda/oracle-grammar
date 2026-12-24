//! "Return target creature card from your graveyard to the battlefield tapped with two +1/+1
//! counters on it" is read from its choices: tapped or attacking, under whose control, and with
//! which counters, whatever sentence the arrival closes. Most sentences here are on no card.
use crate::model::value::{Value, to_value};

fn readings(text: &str) -> Vec<Value> {
    let types = ["Creature".to_string()];
    let engine = crate::test_support::engine();
    engine
        .parse_types("Test Return", text, &types)
        .map(|parsed| {
            parsed
                .readings
                .iter()
                .map(|r| to_value(r).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

/// Every place a card is put onto the battlefield, in document order.
fn arrivals(value: &Value, found: &mut Vec<Value>) {
    if let Some(arrival) = value.get("Battlefield") {
        found.push(arrival.clone());
    }
    match value {
        Value::Object(object) => object.values().for_each(|value| arrivals(value, found)),
        Value::Array(items) => items.iter().for_each(|value| arrivals(value, found)),
        _ => {}
    }
}

/// The sentence up to its arrival, what ends it, and whether "under your control" fits there.
const CARRIERS: [(&str, &str, bool); 5] = [
    (
        "{T}: Return target creature card from your graveyard to the battlefield",
        ".",
        false,
    ),
    (
        "{T}: Put target creature card from a graveyard onto the battlefield",
        ".",
        true,
    ),
    (
        "{T}: Return this card from your graveyard to the battlefield",
        ".",
        false,
    ),
    (
        "{T}: Search your library for a creature card, put it onto the battlefield",
        ", then shuffle.",
        false,
    ),
    (
        "{T}: Put a creature card from your hand onto the battlefield",
        ".",
        false,
    ),
];

const STATES: [(&str, bool, usize); 3] = [
    ("", false, 0),
    (" tapped", true, 0),
    (" tapped and attacking", true, 1),
];

const COUNTERS: [(&str, usize); 4] = [
    ("", 0),
    (" with a flying counter on it", 1),
    (" with two +1/+1 counters on it", 1),
    (" with X additional +1/+1 counters on it", 1),
];

#[test]
fn an_arrival_is_tapped_controlled_and_countered_apart() {
    for (start, end, yours) in CARRIERS {
        for (state, tapped, attacking) in STATES {
            for (counters, kinds) in COUNTERS {
                let under = if yours { " under your control" } else { "" };
                let text = format!("{start}{state}{under}{counters}{end}");
                let read = readings(&text);
                assert_eq!(read.len(), 1, "{text}");
                let mut found = Vec::new();
                arrivals(&read[0], &mut found);
                assert_eq!(found.len(), 1, "{text}");
                let arrival = &found[0]["arrival"];
                assert_eq!(arrival["tapped"], tapped, "{text}");
                let size = |list: &Value| list.as_array().map_or(0, Vec::len);
                assert_eq!(size(&arrival["states"]), attacking, "{text}");
                assert_eq!(size(&arrival["counters"]), kinds, "{text}");
            }
        }
    }
}

#[test]
fn its_owner_can_control_what_returns() {
    for (state, ..) in STATES {
        let text = format!(
            "{{T}}: Exile target creature. Return it to the battlefield{state} under its owner's \
             control with three stun counters on it."
        );
        let read = readings(&text);
        assert_eq!(read.len(), 1, "{text}");
        let mut found = Vec::new();
        arrivals(&read[0], &mut found);
        assert_eq!(found[0]["controller"], "Owner", "{text}");
    }
}

#[test]
fn a_verb_keeps_its_own_preposition() {
    for text in [
        "{T}: Put target creature card from your graveyard to the battlefield tapped.",
        "{T}: Return target creature card from your graveyard onto the battlefield tapped.",
        "{T}: Put a creature card from your hand to the battlefield.",
        "{T}: Return a creature card from your graveyard onto the battlefield.",
        "{T}: Put target creature to its owner's hand.",
        "{T}: Return target creature into its owner's hand.",
    ] {
        assert!(readings(text).is_empty(), "{text}");
    }
}

#[test]
fn arrivals_print_and_read_back() {
    let types = ["Creature".to_string()];
    let engine = crate::test_support::engine();
    for (start, end, _) in CARRIERS {
        for (state, ..) in STATES {
            let text = format!("{start}{state} with two +1/+1 counters on it{end}");
            let read = engine.parse_types("Test Return", &text, &types).unwrap();
            let printed = engine
                .render("Test Return", &read.readings[0], &types, 8)
                .unwrap();
            assert!(!printed.is_empty(), "{text}");
        }
    }
}
