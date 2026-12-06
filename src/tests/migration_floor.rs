use crate::model::ir::SCHEMA_VERSION;
use crate::model::migrate::{mapped_read_json, read_json};
use crate::model::value::{node, to_value};

#[test]
fn saved_ast_migration_keeps_the_reference_epoch() {
    let mut input = node!({
        "schema_version": 190,
        "layout": "Card",
        "faces": [{
            "schema_version": 190,
            "name": "Aegis Turtle",
            "characteristics": {
                "supertypes": [],
                "card_types": ["Creature"],
                "subtypes": ["Turtle"],
                "mana_cost": [{"Color": "Blue"}],
                "color_indicator": [],
                "power_toughness": [0, 5],
                "loyalty": null,
                "defense": null,
            },
            "abilities": [],
        }],
        "data": [],
    });
    let card = read_json(&input.to_string()).unwrap();
    let mapped = mapped_read_json(&input.to_string()).unwrap();
    assert_eq!(mapped.source_version, 190);
    let mut expected = input.clone();
    expected["schema_version"] = node!(SCHEMA_VERSION);
    expected["faces"][0]["schema_version"] = node!(SCHEMA_VERSION);
    assert_eq!(to_value(card).unwrap(), expected);
    assert_eq!(to_value(mapped.card).unwrap(), expected);

    input["schema_version"] = node!(189);
    input["faces"][0]["schema_version"] = node!(189);
    let saved = input.to_string();
    assert!(read_json(&saved).unwrap_err().contains("schema 190"));
    assert!(mapped_read_json(&saved).unwrap_err().contains("schema 190"));
}
