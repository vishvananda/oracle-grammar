use super::validate_ability;
use crate::value::{Value, node};
use oracle_ir::ir::Ability;

fn commander_filter(filter: Value) -> Ability {
    crate::value::from_value(node!({"kind":"CommanderDeckRule","args":{
        "kind":"Term","args":{"family":"DeckConstruction","form":"CanHaveAnyCards",
            "operands":[{"kind":"Filter","args":filter}]}
    }}))
    .unwrap()
}
#[test]
fn transgender_character_is_a_catalog_trait_not_a_name_or_unbound_reference() {
    let trait_rule =
        commander_filter(node!({"kind":"RepresentsCharacterTrait","args":"Transgender"}));
    let named_rule = commander_filter(node!({"kind":"RepresentsCharacter","args":"Alesha"}));
    assert!(validate_ability(&trait_rule).is_ok());
    assert!(validate_ability(&named_rule).is_ok());
    assert_ne!(
        crate::value::to_value(trait_rule).unwrap(),
        crate::value::to_value(named_rule).unwrap()
    );
    let invalid = commander_filter(node!({"kind":"SameObject","args":{"kind":"EventSubject"}}));
    assert!(validate_ability(&invalid).is_err());
}
