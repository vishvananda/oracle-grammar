//! Synthetic IR only: mode-local labels are not definition identities.
use crate::value::{Value, node};
use crate::{
    canonical,
    ir::{Ability, Destination, ObjectRef, ObjectSet, Operation},
    validate,
};

fn effect(result: u32, operation: Value) -> Value {
    node!({"kind":"Effect","args":{"result":result,"operation":operation}})
}

fn bind(result: u32) -> Value {
    effect(
        result,
        node!({"kind":"BindValue","args":{"value":{"kind":"Constant","args":3}}}),
    )
}

fn read(result: u32, receipt: u32) -> Value {
    effect(
        result,
        node!({"kind":"GainLife","args":{
        "players":{"kind":"One","args":{"kind":"AbilityController"}},
        "amount":{"kind":"BoundValue","args":receipt}}}),
    )
}

fn modal(bodies: Vec<Vec<Value>>, common: Vec<Value>) -> Value {
    let modes: Vec<_> = bodies
        .into_iter()
        .map(|instructions| {
            node!({
                "announcement":{"targets":[],"modes":null},
                "body":{"instructions":instructions},"weight":1,"requires":null
            })
        })
        .collect();
    node!([{"kind":"Spell","args":{
        "announcement":{"targets":[],"modes":{
            "count":{"minimum":{"kind":"Constant","args":1},"maximum":{"kind":"Constant","args":1}},
            "options":modes,
            "rules":{"repetition":"OnceEach","availability":"Any","surcharge":null,"targets":"MayShare","acceptance":"Required"},
            "mechanism":{"Announced":{"chooser":"Controller","method":"PlayerChoice"}},"budget":null}},
        "body":{"instructions":common}}}])
}

fn valid(value: &Value) -> Result<(), String> {
    let abilities: Vec<Ability> = crate::value::from_value(value).unwrap();
    validate::abilities(&abilities)
}

fn norm(mut value: Value) -> Value {
    valid(&value).unwrap();
    canonical::abilities(&mut value).unwrap();
    valid(&value).unwrap();
    let mut twice = value.clone();
    canonical::abilities(&mut twice).unwrap();
    assert_eq!(value, twice, "canonicalization must be idempotent");
    value
}

#[test]
fn reused_and_fresh_unused_mode_labels_are_alpha_equivalent() {
    let reused = norm(modal(vec![vec![bind(17)], vec![bind(17)]], vec![]));
    let fresh = norm(modal(vec![vec![bind(23)], vec![bind(91)]], vec![]));
    assert_eq!(reused, fresh);
    let modes = &reused[0]["args"]["announcement"]["modes"]["options"];
    assert_eq!(
        modes[0]["body"]["instructions"][0]["args"]["result"],
        u32::MAX
    );
    assert_eq!(
        modes[1]["body"]["instructions"][0]["args"]["result"],
        u32::MAX - 1
    );
}

#[test]
fn each_used_mode_local_read_resolves_its_own_definition() {
    assert_eq!(
        norm(modal(
            vec![vec![bind(7), read(8, 7)], vec![bind(7), read(8, 7)]],
            vec![]
        )),
        norm(modal(
            vec![vec![bind(40), read(41, 40)], vec![bind(50), read(51, 50)]],
            vec![]
        ))
    );
}

#[test]
fn invalid_separate_common_body_does_not_alias_mode_definitions() {
    // A modal spell cannot also have a common body. Keep this malformed IR
    // refused, while checking that canonicalization cannot repair it by alias.
    let mut reused = modal(vec![vec![bind(7)]], vec![bind(7), read(8, 7)]);
    let mut fresh = modal(vec![vec![bind(80)]], vec![bind(90), read(91, 90)]);
    assert!(valid(&reused).is_err());
    canonical::abilities(&mut reused).unwrap();
    canonical::abilities(&mut fresh).unwrap();
    assert_eq!(reused, fresh);
    assert!(valid(&reused).is_err());
}

#[test]
fn mode_definitions_cannot_supply_sibling_or_common_reads() {
    for value in [
        modal(vec![vec![bind(7)], vec![read(8, 7)]], vec![]),
        modal(vec![vec![bind(7)]], vec![read(8, 7)]),
    ] {
        assert!(valid(&value).is_err());
    }
}

#[test]
fn same_scope_duplicate_definitions_remain_invalid() {
    let mut value = modal(vec![vec![bind(7), bind(7), read(8, 7)]], vec![]);
    assert!(valid(&value).is_err());
    canonical::abilities(&mut value).unwrap();
    assert!(valid(&value).unwrap_err().contains("duplicate result"));
}

#[test]
fn immediate_optional_receipt_exports_survive_mode_scope() {
    let body = |id| {
        let movement = crate::value::to_value(Operation::Move {
            objects: ObjectSet::One(ObjectRef::Source),
            destination: (Destination::Exile).into(),
            qualifiers: vec![],
        })
        .unwrap();
        vec![
            node!({"kind":"Optional","args":{"decider":{"kind":"AbilityController"},
            "body":{"instructions":[effect(id, movement)]}}}),
            effect(
                id + 1,
                node!({"kind":"Reveal","args":{"objects":{
            "kind":"Transition","args":{"result":id,"phase":"After"}}}}),
            ),
        ]
    };
    assert_eq!(
        norm(modal(vec![body(7), body(7)], vec![])),
        norm(modal(vec![body(20), body(40)], vec![]))
    );
}

#[test]
fn mode_bearing_created_trigger_retains_genuine_outer_capture() {
    let captured = |outer, creator, local| {
        let nested = modal(
            vec![
                vec![read(80, outer), bind(local)],
                vec![read(81, outer), bind(local)],
            ],
            vec![],
        );
        let mut value = modal(vec![], vec![]);
        value[0]["args"]["announcement"]["modes"] = Value::Null;
        value[0]["args"]["body"]["instructions"] = node!([
            bind(outer),
            effect(
                creator,
                node!({"kind":"CreateTrigger","args":{
                "event":{"Turn":{"point":"UpkeepBegins","players":{"kind":"One","args":{"kind":"AbilityController"}}}},
                "duration":"EndOfTurn","once":false,"intervening_if":null,
                "announcement":nested[0]["args"]["announcement"],
                "body":{"instructions":[]}}})
            )
        ]);
        value
    };
    let value = norm(captured(7, 8, 9));
    assert_eq!(value, norm(captured(17, 18, 19)));
    assert_eq!(
        value[0]["args"]["body"]["instructions"][0]["args"]["result"],
        0
    );
}

fn targeted_modal(slots: [u32; 2]) -> Value {
    let mut value = modal(vec![vec![], vec![]], vec![]);
    for (mode, slot) in value[0]["args"]["announcement"]["modes"]["options"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(slots)
    {
        mode["announcement"]["targets"] = node!([player_target(slot)]);
        mode["body"]["instructions"] = node!([target_life(slot)]);
    }
    value
}
fn player_target(slot: u32) -> Value {
    node!({"slot":slot,"kind":"Player","count":{"Exactly":{"kind":"Constant","args":1}},
        "filter":{"kind":"Any"},"players":{"kind":"All"},"distribute":null,
        "constraints":[],"chooser":null})
}
fn target_life(slot: u32) -> Value {
    effect(
        0,
        node!({"kind":"GainLife","args":{
            "players":{"kind":"One","args":{"kind":"Target","args":{"slot":slot,"index":0}}},
            "amount":{"kind":"Constant","args":3}
        }}),
    )
}
#[test]
fn independent_mode_target_slots_are_alpha_equivalent() {
    assert_eq!(norm(targeted_modal([7, 7])), norm(targeted_modal([7, 29])));
}
#[test]
fn mode_target_definitions_cannot_supply_sibling_reads_or_hide_duplicates() {
    let mut leaking = targeted_modal([7, 7]);
    leaking[0]["args"]["announcement"]["modes"]["options"][1]["announcement"]["targets"] =
        node!([]);
    assert!(valid(&leaking).is_err());
    canonical::abilities(&mut leaking).unwrap();
    assert!(valid(&leaking).is_err());
    let mut duplicate = targeted_modal([7, 7]);
    duplicate[0]["args"]["announcement"]["modes"]["options"][0]["announcement"]["targets"] =
        node!([player_target(7), player_target(7)]);
    assert!(valid(&duplicate).is_err());
    canonical::abilities(&mut duplicate).unwrap();
    assert!(valid(&duplicate).is_err());
}
#[test]
fn mode_target_scopes_preserve_genuine_outer_targets() {
    let captured = |outer: u32, locals: [u32; 2]| {
        let mut nested = targeted_modal(locals);
        for mode in nested[0]["args"]["announcement"]["modes"]["options"]
            .as_array_mut()
            .unwrap()
        {
            mode["body"]["instructions"] = node!([target_life(outer)]);
        }
        let mut value = modal(vec![], vec![]);
        value[0]["args"]["announcement"] = node!({"targets":[player_target(outer)],"modes":null});
        value[0]["args"]["body"]["instructions"] = node!([effect(
            0,
            node!({"kind":"CreateTrigger","args":{
                "event":{"Turn":{"point":"UpkeepBegins","players":{"kind":"One","args":{"kind":"AbilityController"}}}},
                "duration":"EndOfTurn","once":false,"intervening_if":null,
                "announcement":nested[0]["args"]["announcement"],"body":{"instructions":[]}
            }})
        )]);
        value
    };
    assert_eq!(norm(captured(7, [23, 23])), norm(captured(41, [59, 61])));
}

fn shared_modal() -> Value {
    let mut value = modal(vec![vec![], vec![]], vec![]);
    let selection = &mut value[0]["args"]["announcement"]["modes"];
    selection["count"]["minimum"] = node!({"kind":"Constant","args":0});
    selection["count"]["maximum"] = node!({"kind":"Constant","args":2});
    selection["mechanism"] =
        node!({"AnnouncedShared":{"chooser":"Controller","method":"PlayerChoice"}});
    for mode in selection["options"].as_array_mut().unwrap() {
        mode["announcement"]["targets"] = node!([{"slot":0,"kind":{"Object":{"kind":"Card","zones":["Graveyard"]}},
            "count":{"Exactly":{"kind":"Constant","args":1}},"filter":{"kind":"Any"},
            "players":null,"distribute":null,"constraints":[],"chooser":null}]);
    }
    value[0]["args"]["body"]["instructions"] = node!([effect(
        0,
        node!({"kind":"Move","args":{
        "objects":{"kind":"ChosenModeTargets"},"destination":{"OwnersHand":{"counters":[],"states":[]}},"qualifiers":[]}})
    )]);
    value
}

#[test]
fn shared_modal_targets_are_scoped_to_one_common_move() {
    let valid_shared = shared_modal();
    assert!(valid(&valid_shared).is_ok());
    let mut renamed = valid_shared.clone();
    renamed[0]["args"]["announcement"]["modes"]["options"][0]["announcement"]["targets"][0]["slot"] =
        node!(4);
    renamed[0]["args"]["announcement"]["modes"]["options"][1]["announcement"]["targets"][0]["slot"] =
        node!(9);
    assert_eq!(norm(valid_shared.clone()), norm(renamed));
    let mut wrong_mechanism = valid_shared.clone();
    wrong_mechanism[0]["args"]["announcement"]["modes"]["mechanism"] =
        node!({"Announced":{"chooser":"Controller","method":"PlayerChoice"}});
    assert!(valid(&wrong_mechanism).is_err());
    let mut leak = valid_shared.clone();
    leak[0]["args"]["announcement"]["modes"] = Value::Null;
    assert!(valid(&leak).is_err());
    let mut bad_mode = valid_shared.clone();
    bad_mode[0]["args"]["announcement"]["modes"]["options"][0]["body"]["instructions"] =
        node!([bind(0)]);
    assert!(valid(&bad_mode).is_err());
    let mut wrong_kind = valid_shared;
    wrong_kind[0]["args"]["announcement"]["modes"]["options"][0]["announcement"]["targets"] =
        node!([player_target(0)]);
    assert!(valid(&wrong_kind).is_err());
}
