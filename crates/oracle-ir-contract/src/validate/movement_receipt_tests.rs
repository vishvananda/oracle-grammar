use super::validate_ability;
use crate::value::{Value, node};
use oracle_ir::ir::Ability;

fn spell(producer: Value, wrap_optional: bool) -> Ability {
    let effect = node!({"kind":"Effect","args":{"result":0,"operation":producer}});
    let first = if wrap_optional {
        node!({"kind":"Optional","args":{"decider":{"kind":"AbilityController"},"body":{"instructions":[effect]}}})
    } else {
        effect
    };
    crate::value::from_value(node!({"kind":"Spell","args":{
        "announcement":{"targets":[],"modes":null},
        "body":{"instructions":[first,{"kind":"If","args":{
            "condition":{"kind":"MovedToOwnersLibrary","args":{"result":0,"end":"Top"}},
            "then":{"instructions":[]},"otherwise":{"instructions":[]}
        }}]}
    }}))
    .unwrap()
}

fn movement(objects: Value) -> Value {
    node!({"kind":"Move","args":{"objects":objects,"destination":{
        "Library":{"position":"Top","order":"DestinationDefault","arrival":{"counters":[],"states":[]}}},"qualifiers":[]}})
}

#[test]
fn library_placement_receipt_requires_a_visible_singular_move() {
    let one = node!({"kind":"One","args":{"kind":"Source"}});
    validate_ability(&spell(movement(one.clone()), false)).unwrap();
    validate_ability(&spell(movement(one.clone()), true)).unwrap();
    let by_player = node!({"kind":"EachPlayer","args":{"players":{"kind":"One","args":{"kind":"AbilityController"}},"action":movement(one.clone())}});
    validate_ability(&spell(by_player, true)).unwrap();
    let by_all =
        node!({"kind":"EachPlayer","args":{"players":{"kind":"All"},"action":movement(one)}});
    assert!(validate_ability(&spell(by_all, true)).is_err());
    let batch = node!({"kind":"Zone","args":{"scope":{"Shared":"Battlefield"},"kind":"Permanent","filter":{"kind":"Any"}}});
    assert!(validate_ability(&spell(movement(batch), false)).is_err());
    let draw = node!({"kind":"Draw","args":{"players":{"kind":"One","args":{"kind":"AbilityController"}},"amount":{"kind":"Constant","args":1}}});
    assert!(validate_ability(&spell(draw, false)).is_err());
}

#[test]
fn a_receipt_cannot_be_read_before_its_move() {
    let ability = spell(
        movement(node!({"kind":"One","args":{"kind":"Source"}})),
        false,
    );
    let mut value = crate::value::to_value(ability).unwrap();
    value["args"]["body"]["instructions"]
        .as_array_mut()
        .unwrap()
        .swap(0, 1);
    let reordered: Ability = crate::value::from_value(value).unwrap();
    assert!(validate_ability(&reordered).is_err());
}
