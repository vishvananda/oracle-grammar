use super::validate_ability;
use crate::value::node;
use oracle_ir::ir::Ability;

#[test]
fn land_play_cost_is_a_required_action_cost_not_a_spell_or_mana_ability() {
    let value = node!({"kind":"LandPlayCost","args":{"cost":{"parts":[{"Mana":[{"Generic":1},{"Color":"Blue"}]}]}}});
    let ability: Ability = crate::value::from_value(&value).unwrap();
    assert!(validate_ability(&ability).is_ok());
    let mut empty = value;
    empty["args"]["cost"]["parts"] = node!([]);
    let empty: Ability = crate::value::from_value(empty).unwrap();
    assert!(validate_ability(&empty).is_err());
}
