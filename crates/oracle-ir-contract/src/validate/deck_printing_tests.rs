use super::validate_ability;
use crate::value::node;
use oracle_ir::ir::Ability;

#[test]
fn deck_restriction_keeps_printing_roles_and_independent_exceptions() {
    let value = node!({"kind":"DeckOnlyCards","args":{
        "roles":"CommanderOrCompanion",
        "allowed":{"kind":"AnyOf","args":[
            {"kind":"PrintingHas","args":"MysteryBoosterSet"},
            {"kind":"PrintingHas","args":"PlaytestCard"}
        ]},
        "basic_lands":true,"any_color_identity":true
    }});
    let ability: Ability = crate::value::from_value(&value).unwrap();
    assert!(validate_ability(&ability).is_ok());
    for field in ["basic_lands", "any_color_identity"] {
        let mut changed = value.clone();
        changed["args"][field] = node!(false);
        let changed: Ability = crate::value::from_value(&changed).unwrap();
        assert!(validate_ability(&changed).is_ok());
        assert_ne!(
            crate::value::to_value(&ability).unwrap(),
            crate::value::to_value(changed).unwrap()
        );
    }
    let mut invalid = value;
    invalid["args"]["allowed"] = node!({"kind":"SameObject","args":{"kind":"EventSubject"}});
    let invalid: Ability = crate::value::from_value(invalid).unwrap();
    assert!(validate_ability(&invalid).is_err());
}
