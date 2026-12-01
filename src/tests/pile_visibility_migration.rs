use crate::model::value::{Value, node};
use crate::model::{
    ir::SCHEMA_VERSION,
    migrate::{mapped_read_json, read_json},
};

const PILE_ARGS: &str = "/faces/0/abilities/0/args/body/instructions/1/args/operation/args";

fn riddles_in_the_dark(version: u32) -> Value {
    // Unique face from faces-oracle-20261126100203-s228-g0.7.0-r1.
    let mut card: Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/riddles-in-the-dark-228.json"
    ))
    .unwrap();
    card["schema_version"] = node!(version);
    card["faces"][0]["schema_version"] = node!(version);
    card
}

fn assert_migration(source: &Value, expected: &Value) {
    let input = source.to_string();
    let upgraded = read_json(&input).unwrap();
    assert_eq!(&crate::model::value::to_value(upgraded).unwrap(), expected);

    let mapped = mapped_read_json(&input).unwrap();
    assert_eq!(mapped.source_version, source["schema_version"]);
    assert_eq!(
        &crate::model::value::to_value(mapped.card).unwrap(),
        expected
    );
}

#[test]
fn migration_preserves_existing_pile_orientations() {
    let mut expected = riddles_in_the_dark(SCHEMA_VERSION);
    let args = expected.pointer_mut(PILE_ARGS).unwrap();
    assert_eq!(
        args["visibility"],
        node!({"first": "FaceDown", "second": "FaceUp"})
    );
    for epoch in [201, 228] {
        assert_migration(&riddles_in_the_dark(epoch), &expected);
    }
}

#[test]
fn migration_defaults_only_legacy_pile_visibility() {
    let mut source = riddles_in_the_dark(200);
    let mut expected = riddles_in_the_dark(SCHEMA_VERSION);
    expected.pointer_mut(PILE_ARGS).unwrap()["visibility"] = Value::Null;

    let args = source
        .pointer_mut(PILE_ARGS)
        .unwrap()
        .as_object_mut()
        .unwrap();
    assert!(args.remove("visibility").is_some());
    assert_migration(&source, &expected);

    source["schema_version"] = node!(201);
    source["faces"][0]["schema_version"] = node!(201);
    assert!(read_json(&source.to_string()).is_err());
    source.pointer_mut(PILE_ARGS).unwrap()["visibility"] = Value::Null;
    assert_migration(&source, &expected);
}
