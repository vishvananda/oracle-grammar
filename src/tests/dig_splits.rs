//! "Look at the top four cards of your library. Put two of them onto the battlefield and the rest
//! into your hand": how many, where they go and where the rest goes are chosen apart.
use crate::model::value::{Value, node, to_value};

fn readings(text: &str) -> Vec<Value> {
    let types = ["Sorcery".to_string()];
    let engine = crate::test_support::engine();
    engine
        .parse_types("Test Dig", text, &types)
        .map(|parsed| {
            parsed
                .readings
                .iter()
                .map(|r| to_value(r).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

const TO: [(&str, &str); 3] = [
    ("into your hand", "OwnersHand"),
    ("onto the battlefield", "Battlefield"),
    ("onto the battlefield tapped", "Battlefield"),
];

const REST: [(&str, &str); 3] = [
    ("into your hand", "OwnersHand"),
    ("into your graveyard", "OwnersGraveyard"),
    ("on the bottom of your library in a random order", "Library"),
];

/// The destinations of an ability's moves, in the order they happen.
fn destinations(value: &Value, found: &mut Vec<Value>) {
    if value["kind"] == "Move" {
        found.push(value["args"]["destination"].clone());
    }
    // Cards that stay in the library are put in order there rather than moved.
    if value["kind"] == "ReorderLibrary" {
        found.push(node!({"Library": null}));
    }
    match value {
        Value::Object(object) => object.values().for_each(|v| destinations(v, found)),
        Value::Array(items) => items.iter().for_each(|v| destinations(v, found)),
        _ => {}
    }
}

#[test]
fn some_go_one_way_and_the_rest_another() {
    for (to, first) in TO {
        for (rest, second) in REST {
            if first == second {
                continue;
            }
            for (some, join) in [
                ("Put two of them", " and the rest"),
                ("Put up to two of them", " and the rest"),
                (
                    "Put up to two creature cards from among them",
                    " and the rest",
                ),
                (
                    "Put any number of land cards from among them",
                    ". Put the rest",
                ),
            ] {
                let text = format!(
                    "Look at the top four cards of your library. {some} {to}{join} {rest}."
                );
                let read = readings(&text);
                assert_eq!(read.len(), 1, "{text}");
                let mut found = Vec::new();
                destinations(&read[0], &mut found);
                assert_eq!(found.len(), 2, "{text}");
                assert!(found[0].get(first).is_some(), "{text}");
                assert!(found[1].get(second).is_some(), "{text}");
            }
        }
    }
}
