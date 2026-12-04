use crate::value::{Input, Value, node};
use crate::{canonical, ir::Ability, validate};

fn reverse_wire(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(fields) => serde_json::Value::Object(
            fields
                .iter()
                .rev()
                .map(|(k, v)| (k.clone(), reverse_wire(v)))
                .collect(),
        ),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(reverse_wire).collect())
        }
        scalar => scalar.clone(),
    }
}

fn reverse_fields(value: &Value) -> Value {
    reverse_wire(&value.to_json()).semantic().into_owned()
}
fn normalize(mut value: Value) -> Value {
    let typed: Vec<Ability> = crate::value::from_value(&value).unwrap();
    validate::abilities(&typed).unwrap();
    canonical::abilities(&mut value).unwrap();
    let once = value.clone();
    canonical::abilities(&mut value).unwrap();
    assert_eq!(value, once);
    let typed: Vec<Ability> = crate::value::from_value(&value).unwrap();
    validate::abilities(&typed).unwrap();
    value
}
fn trigger(event: Value) -> Value {
    node!({"kind":"Triggered","args":{"event":event,"intervening_if":null,
        "limits":{"per_turn":null,"total":null},"announcement":{"targets":[],"modes":null},
        "body":{"instructions":[{"kind":"Effect","args":{"result":5,"operation":{"kind":"Draw","args":{
            "players":{"kind":"One","args":{"kind":"AbilityController"}},"amount":{"kind":"Constant","args":1}}}}}]}}})
}
#[test]
fn commutative_keys_ignore_recursive_object_insertion_order() {
    let a = node!({"Object":{"event":"Attacks","objects":{"kind":"CardType","args":"Creature"}}});
    let b = node!({"ZoneChange":{"objects":{"kind":"CardType","args":"Artifact"},"from":null,"to":"Battlefield"}});
    let filter = node!({"kind":"AllOf","args":[{"kind":"State","args":"Enchanted"},
        {"kind":"CardType","args":"Creature"},{"kind":"ControlledBy","args":{"kind":"One","args":{"kind":"AbilityController"}}}]});
    let query = |filter| {
        node!({"kind":"Objects","args":{"kind":"Zone","args":{
        "scope":{"Shared":"Battlefield"},"kind":"Permanent","filter":filter}}})
    };
    let static_ability = node!({"kind":"Static","args":{"kind":"Ordinary","affected":{"Objects":{"kind":"Zone","args":{
        "scope":{"Shared":"Battlefield"},"kind":"Permanent","filter":filter}}},"changes":[{"kind":"Pump","args":{"power":{"kind":"Constant","args":1},"toughness":{"kind":"Constant","args":1}}}]}});
    let union_damage = node!({"kind":"Spell","args":{"announcement":{"targets":[],"modes":null},"body":{"instructions":[
        {"kind":"Effect","args":{"result":0,"operation":{"kind":"DealDamage","args":{"rider":null,"additional":[],"source":{"kind":"Source"},
        "recipients":{"kind":"Union","args":[query(node!({"kind":"CardType","args":"Creature"})),query(node!({"kind":"State","args":"Enchanted"}))]},
        "amount":{"kind":"Constant","args":1},"preventable":true}}}}
    ]}}});
    for value in [
        node!([static_ability]),
        node!([trigger(node!({"AnyOf":[a.clone(),b.clone()]}))]),
        node!([trigger(a), trigger(b)]),
        node!([union_damage]),
    ] {
        let encoded = value.to_json();
        let reversed = reverse_wire(&encoded);
        assert_ne!(
            encoded.to_string(),
            reversed.to_string(),
            "preserve_order must be enabled"
        );
        assert_eq!(
            normalize(value),
            normalize(reversed.semantic().into_owned())
        );
    }
}
#[test]
fn comparison_key_retains_array_and_scalar_values() {
    let a: Value =
        serde_json::from_str(r#"{"z":[1,true,null,"x"],"a":{"kind":"Constant","args":2}}"#)
            .unwrap();
    assert_eq!(
        super::super::trace::key(&a, false),
        super::super::trace::key(&reverse_fields(&a), false)
    );
    let mut b = a.clone();
    b["z"].as_array_mut().unwrap().reverse();
    assert_ne!(
        super::super::trace::key(&a, false),
        super::super::trace::key(&b, false)
    );
}
#[test]
fn ordered_instructions_remain_distinct() {
    let mut a = node!([{"kind":"Spell","args":{"announcement":{"targets":[],"modes":null},"body":{"instructions":[
        {"kind":"Effect","args":{"result":1,"operation":{"kind":"GainLife","args":{"players":{"kind":"One","args":{"kind":"AbilityController"}},"amount":{"kind":"Constant","args":1}}}}},
        {"kind":"Effect","args":{"result":2,"operation":{"kind":"LoseLife","args":{"players":{"kind":"One","args":{"kind":"AbilityController"}},"amount":{"kind":"Constant","args":2}}}}}
    ]}}}]);
    let first = normalize(a.clone());
    a[0]["args"]["body"]["instructions"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_ne!(first, normalize(a));
}

#[test]
fn tracing_key_strips_origins_but_preserves_result_ids() {
    let tagged = node!({"kind":"Result","args":{
        "result":{"$mtgish_id":7,"$site_origins":[3,5]},"epoch":"Before","index":0}});
    let original = tagged.clone();
    let plain = node!({"kind":"Result","args":{"result":7,"epoch":"Before","index":0}});
    let mut other_origins = tagged.clone();
    other_origins["args"]["result"]["$site_origins"] = node!([99]);
    let key = |value: &Value| super::super::trace::key(value, true);
    assert_eq!(key(&tagged), key(&reverse_fields(&tagged)));
    assert_eq!(key(&tagged), key(&plain));
    assert_eq!(key(&tagged), key(&other_origins));
    other_origins["args"]["result"]["$mtgish_id"] = node!(8);
    assert_ne!(key(&tagged), key(&other_origins));
    assert_eq!(tagged, original, "comparison keys must not mutate inputs");
    assert_ne!(
        super::super::trace::key(&tagged, false),
        super::super::trace::key(&plain, false),
        "origin stripping is limited to tracing mode"
    );
}

#[test]
fn tracing_key_preserves_ordered_arrays_and_ordinary_numeric_objects() {
    let a = node!([
        {"kind":"Result","args":{"result":{"$mtgish_id":2,"$site_origins":[0]},
            "epoch":"After","index":0}},
        {"kind":"Source"}
    ]);
    let mut b = reverse_fields(&a);
    assert_eq!(
        super::super::trace::key(&a, true),
        super::super::trace::key(&b, true)
    );
    b.as_array_mut().unwrap().reverse();
    assert_ne!(
        super::super::trace::key(&a, true),
        super::super::trace::key(&b, true)
    );
    let ordinary = node!({"$mtgish_id":2,"ordinary":[1,true,null,"x"]});
    assert_eq!(
        super::super::trace::key(&ordinary, true),
        super::super::trace::key(&ordinary, false),
        "an ordinary object without origins is not a traced numeric leaf"
    );
}
