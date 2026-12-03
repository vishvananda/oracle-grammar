use super::*;

fn creature() -> Value {
    node!({"kind":"CardType","args":"Creature"})
}
fn target_ref(slot: u64) -> Value {
    node!({"kind":"Target","args":{"slot":slot,"index":0}})
}
fn scope() -> Scope {
    super::super::scope_for(&node!({"kind":"Spell","args":{}}), "Fixture", 0)
}
fn remember(scope: &mut Scope, slot: u64, filter: Value) {
    scope.references.push(described(
        target_ref(slot),
        vec![ObjectKind::Permanent],
        &filter,
        true,
    ));
}
fn node() -> Value {
    node!({"args":["Permanent",creature()]})
}

#[test]
fn facts_union_conjunction_and_intersect_nonempty_disjunction() {
    let equipment = node!({"kind":"Subtype","args":"Equipment"});
    let one = described(
        Value::Null,
        vec![],
        &node!({"kind":"AllOf","args":[creature(),equipment]}),
        true,
    );
    assert!(contains(&one.types, &CardType::Creature));
    assert!(!one.subtypes.is_empty());
    for filter in [
        node!({"kind":"AnyOf","args":[creature(),{"kind":"CardType","args":"Land"}]}),
        node!({"kind":"Not","args":creature()}),
        node!({"kind":"AnyOf","args":[]}),
    ] {
        assert!(
            described(Value::Null, vec![], &filter, true)
                .types
                .is_empty()
        );
    }
    let filter = node!({"kind":"AnyOf","args":[{"kind":"AllOf","args":[creature(),{"kind":"Color","args":"Red"}]},creature()]});
    assert_eq!(
        crate::model::value::to_value(described(Value::Null, vec![], &filter, true).types).unwrap(),
        node!(["Creature"])
    );
}

#[test]
fn unique_proven_noun_recovers_across_unrelated_focus_and_deduplicates() {
    let mut scope = scope();
    remember(&mut scope, 2, creature());
    remember(&mut scope, 3, node!({"kind":"Subtype","args":"Equipment"}));
    scope.named_object = Some(target_ref(3));
    assert_eq!(
        resolve(&node(), &scope, false, NounUse::Ordinary).unwrap(),
        target_ref(2)
    );
    remember(&mut scope, 2, creature());
    assert_eq!(
        resolve(&node(), &scope, false, NounUse::Ordinary).unwrap(),
        target_ref(2)
    );
    remember(&mut scope, 4, creature());
    assert!(resolve(&node(), &scope, false, NounUse::Ordinary).is_err());
    scope.named_object = Some(target_ref(4));
    assert_eq!(
        resolve(&node(), &scope, false, NounUse::Ordinary).unwrap(),
        target_ref(4)
    );
}

#[test]
fn unknown_group_and_announced_receipts_do_not_prove_single_noun() {
    let mut scope = scope();
    scope.named_object = Some(node!({"kind":"Source"}));
    remember(&mut scope, 2, node!({"kind":"Any"}));
    let mut group = described(
        target_ref(3),
        vec![ObjectKind::Permanent],
        &creature(),
        false,
    );
    scope.references.push(group.clone());
    assert_eq!(
        resolve(&node(), &scope, false, NounUse::Ordinary).unwrap(),
        node!({"kind":"Source"})
    );
    group.reference = node!({"kind":"Result","args":{"result":7,"phase":"After","index":0}});
    group.single = true;
    scope.references.push(group);
    assert_eq!(
        resolve(&node(), &scope, true, NounUse::Ordinary).unwrap(),
        node!({"kind":"Source"})
    );
}

#[test]
fn objectless_player_event_never_turns_default_source_into_that_card() {
    let mut scope = Scope {
        objectless_player_event: true,
        objects: vec![node!({"kind":"Source"})],
        ..Scope::default()
    };
    assert!(card(&scope).is_err());
    let target = node!({"kind":"Target","args":{"slot":0,"index":0}});
    scope.objects.push(target.clone());
    assert_eq!(card(&scope).unwrap(), target);
    scope.objects.pop();
    scope.objects.push(node!({"kind":"Source"}));
    assert_eq!(card(&scope).unwrap(), node!({"kind":"Source"}));
    scope.objects.pop();
    scope.objectless_player_event = false;
    assert_eq!(card(&scope).unwrap(), node!({"kind":"Source"}));
}
