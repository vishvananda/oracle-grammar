use super::validate_ability;
use crate::value::{Value, node};
use oracle_ir::ir::Ability;

fn ability(actions: Value, participant: Value) -> Ability {
    crate::value::from_value(node!({"kind":"Triggered","args":{
        "event":{"Spell":{"event":"Cast","players":{"kind":"One","args":{"kind":"AbilityController"}},
            "spells":{"kind":"CastPaymentParticipant","args":{"participant":participant,"actions":actions}}}},
        "intervening_if":null,"limits":{"per_turn":null,"total":null},
        "announcement":{"targets":[],"modes":null},"body":{"instructions":[]}
    }})).unwrap()
}

#[test]
fn payment_actions_require_distinct_nonempty_actions_and_scoped_participants() {
    let creature = node!({"kind":"CardType","args":"Creature"});
    for action in ["TapForCost", "TapForManaSpent", "SacrificeForCost"] {
        assert!(validate_ability(&ability(node!([action]), creature.clone())).is_ok());
    }
    assert!(
        validate_ability(&ability(
            node!(["TapForCost", "TapForManaSpent", "SacrificeForCost"]),
            creature.clone()
        ))
        .is_ok()
    );
    assert!(validate_ability(&ability(node!([]), creature.clone())).is_err());
    assert!(validate_ability(&ability(node!(["TapForCost", "TapForCost"]), creature)).is_err());
    let unbound = node!({"kind":"SameObject","args":{"kind":"Target","args":{"slot":7,"index":0}}});
    assert!(validate_ability(&ability(node!(["TapForCost"]), unbound)).is_err());
}
