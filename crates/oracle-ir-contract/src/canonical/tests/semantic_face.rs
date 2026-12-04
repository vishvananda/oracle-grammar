use super::*;

fn face(abilities: Value) -> Card {
    crate::value::from_value(node!({
        "schema_version":SCHEMA_VERSION, "name":"Test face", "abilities":abilities,
        "characteristics":{
            "supertypes":[], "card_types":["Creature"], "subtypes":[],
            "mana_cost":null, "color_indicator":["Red","White"], "power_toughness":[2,1],
            "loyalty":null, "defense":null
        }
    }))
    .unwrap()
}

fn meaning(card: &Card) -> Value {
    let canonical = canonical::semantic_card(card).unwrap();
    validate::card(&canonical).unwrap();
    crate::value::to_value(canonical).unwrap()
}

#[test]
fn semantic_face_compares_color_indicators_as_sets() {
    let a = face(node!([]));
    let mut b = a.clone();
    b.characteristics.color_indicator.reverse();
    assert_eq!(meaning(&a), meaning(&b));
    assert_eq!(
        canonical::card(&a).unwrap().characteristics.color_indicator,
        [ManaColor::Red, ManaColor::White]
    );
    b.characteristics.color_indicator.pop();
    assert_ne!(meaning(&a), meaning(&b));
}

fn prevention(source_kind: &str, kind: &str) -> Card {
    face(node!([{"kind":"Replacement","args":{
        "active":"Battlefield",
        "event":{"Damage":{
            "source_kind":source_kind, "sources":{"kind":"CardType","args":"Creature"},
            "recipients":{"Objects":{"kind":"SameObject","args":{"kind":"Source"}}},
            "kind":kind, "grouping":"SourceRecipient", "subject":"Recipient"
        }},
        "body":{"instructions":[{"kind":"Effect","args":{
            "result":0,"operation":{"kind":"ModifyEvent","args":{"change":{"PreventDamage":"All"}}}
        }}]}
    }}]))
}

#[test]
fn semantic_face_folds_only_the_implied_combat_source_domain() {
    let any_combat = prevention("Any", "Combat");
    let permanent_combat = prevention("Permanent", "Combat");
    assert_eq!(meaning(&any_combat), meaning(&permanent_combat));
    let original = crate::value::to_value(canonical::card(&any_combat).unwrap()).unwrap();
    assert_eq!(
        original["abilities"][0]["args"]["event"]["Damage"]["source_kind"],
        "Any"
    );
    for kind in ["Any", "Noncombat"] {
        assert_ne!(
            meaning(&prevention("Any", kind)),
            meaning(&prevention("Permanent", kind))
        );
    }
}
