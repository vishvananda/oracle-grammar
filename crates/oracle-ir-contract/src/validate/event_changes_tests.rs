use super::validate_ability;
use crate::value::{Value, node};

fn accepts(event: &Value, change: &Value) -> bool {
    let ability = node!({"kind": "Replacement", "args": {
        "active": "Battlefield",
        "event": event,
        "body": {"instructions": [{"kind": "Effect", "args": {
            "result": 4294967295u32,
            "operation": {"kind": "ModifyEvent", "args": {"change": change}}
        }}]}
    }});
    validate_ability(&crate::value::from_value(ability).unwrap()).is_ok()
}

fn player(event: &str) -> Value {
    let you = node!({"kind": "One", "args": {"kind": "AbilityController"}});
    node!({"Player": {"event": event, "players": you}})
}

#[test]
fn a_change_fits_the_event_it_replaces() {
    let dies = node!({"ZoneChange": {
        "objects": {"kind": "Any"}, "from": "Battlefield", "to": "Graveyard"
    }});
    let enters = node!({"Enter": {"objects": {"kind": "Any"}}});
    let exile = node!({"SetDestination": "Exile"});
    let extra_die = node!({"RollExtraDie": "Lowest"});
    let extra_coin = node!("FlipExtraCoin");
    let double = node!({"SetAmount": {"kind": "Constant", "args": 2}});
    let cancel = node!("Cancel");
    for (event, fitting) in [
        (dies.clone(), vec![&exile, &cancel]),
        (enters.clone(), vec![&exile, &cancel]),
        (player("RollDice"), vec![&extra_die, &cancel]),
        (player("FlipCoin"), vec![&extra_coin, &cancel]),
        (player("GainLife"), vec![&double, &cancel]),
        (player("Draw"), vec![&cancel]),
    ] {
        for change in [&exile, &extra_die, &extra_coin, &double, &cancel] {
            let fits = fitting.contains(&change);
            assert_eq!(accepts(&event, change), fits, "{event} {change}");
        }
    }
}

/// Of several events, every one must be able to change that way.
#[test]
fn a_change_fits_every_event_it_may_replace() {
    let dies = node!({"ZoneChange": {
        "objects": {"kind": "Any"}, "from": "Battlefield", "to": "Graveyard"
    }});
    let enters = node!({"Enter": {"objects": {"kind": "Any"}}});
    let exile = node!({"SetDestination": "Exile"});
    let either = |other: Value| node!({"Either": [dies.clone(), other]});
    assert!(accepts(&either(enters), &exile));
    assert!(!accepts(&either(player("FlipCoin")), &exile));
}
