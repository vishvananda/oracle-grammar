use crate::{model::value::from_value, test_support::engine};

#[test]
fn binding_preserves_authored_result_order_and_prints_wire_inputs() {
    let engine = engine();
    let name = "Torrent of Fire";
    let text = "Torrent of Fire deals damage to any target equal to the greatest mana value among permanents you control.";
    let types = ["Sorcery".into()];
    let parsed = engine.parse_types(name, text, &types).unwrap();
    let [reading] = parsed.readings.as_slice() else {
        panic!("expected a unique semantic reading");
    };
    let abilities: Vec<crate::model::ir::Ability> = from_value(reading).unwrap();
    crate::model::validate::abilities(&abilities).unwrap();
    let source =
        &reading[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["source"];
    assert_eq!(source["kind"], "Source");
    let printed = engine
        .print_keyed(name, &reading.to_json(), &types, &[])
        .unwrap()
        .unwrap();
    assert_eq!(
        engine.parse_types(name, &printed, &types).unwrap().readings,
        parsed.readings,
    );
}
