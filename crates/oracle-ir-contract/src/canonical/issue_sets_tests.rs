use super::*;

fn live(scope: Value) -> Value {
    node!({"kind":"Zone","args":{"scope":scope,"kind":"Card",
        "filter":{"kind":"ExiledWith","args":{"kind":"Source"}}}})
}

#[test]
fn same_zone_live_queries_keep_their_player_filter_and_origin_operands() {
    for scope in [
        node!({"Shared":"Exile"}),
        node!({"Players":{"zone":"Library",
        "players":{"kind":"One","args":{"kind":"Target","args":{
            "slot":{"$mtgish_id":7,"$site_origins":[2]},"index":0}}}}}),
    ] {
        let zone = scope
            .get("Shared")
            .unwrap_or(&scope["Players"]["zone"])
            .clone();
        let objects = live(scope);
        let mut value = node!({"kind":"InZone","args":{"objects":objects,"zone":zone}});
        repeated_current_zone(&mut value);
        assert_eq!(value, objects);
    }
}

#[test]
fn historical_selected_observed_and_top_queries_keep_their_zone_qualification() {
    for objects in [
        node!({"kind":"Observed","args":0}),
        node!({"kind":"Selected","args":0}),
        node!({"kind":"Transition","args":{"result":0,"phase":"After"}}),
        node!({"kind":"Take","args":{"objects":live(node!({"Shared":"Exile"})),
            "count":{"kind":"Constant","args":1},"from":"Top"}}),
    ] {
        let original = node!({"kind":"InZone","args":{"objects":objects,"zone":"Exile"}});
        let mut value = original.clone();
        repeated_current_zone(&mut value);
        assert_eq!(value, original);
    }
    let mut mismatch = node!({"kind":"InZone","args":{
        "objects":live(node!({"Shared":"Graveyard"})),"zone":"Exile"}});
    let original = mismatch.clone();
    repeated_current_zone(&mut mismatch);
    assert_eq!(mismatch, original);
}

#[test]
fn reductions_do_not_erase_unknown_outer_fields_or_nonvacuous_predicates() {
    let objects = live(node!({"Shared":"Exile"}));
    let mut unknown = node!({"kind":"InZone","args":{"objects":objects,"zone":"Exile"},
        "unknown":true});
    let original = unknown.clone();
    repeated_current_zone(&mut unknown);
    assert_eq!(unknown, original);
    let mut filtered = node!({"kind":"Matching","args":{
        "objects":objects,"filter":{"kind":"CardType","args":"Creature"}}});
    let original = filtered.clone();
    sets::matching(&mut filtered, false, false);
    assert_eq!(filtered, original);
    let mut all = node!({"kind":"Matching","args":{
        "objects":objects,"filter":{"kind":"Any"}}});
    sets::matching(&mut all, false, false);
    assert_eq!(all, objects);
}

fn matched(objects: Value, filter: Value) -> Value {
    node!({"kind":"Matching","args":{"objects":objects,"filter":filter}})
}

#[test]
fn nested_matching_combines_filters_and_keeps_recorded_arrival_and_id_origins() {
    let receipt = node!({"kind":"Transition","args":{
        "result":{"$mtgish_id":7,"$site_origins":[2]},"phase":"After"}});
    let creature = node!({"kind":"CardType","args":"Creature"});
    let exile = node!({"kind":"InZone","args":{"Shared":"Exile"}});
    let nested = matched(matched(receipt.clone(), creature.clone()), exile.clone());
    let mut written = nested.clone();
    sets::matching(&mut written, true, true);
    assert_eq!(written, nested, "authored nesting remains printable");
    let mut compared = nested;
    sets::matching(&mut compared, false, true);
    assert_eq!(compared["args"]["objects"], receipt);
    let mut predicates = vec![creature, exile];
    predicates.sort_by(|a, b| trace::compare(a, b, true));
    assert_eq!(
        compared["args"]["filter"],
        node!({"kind":"AllOf","args":predicates})
    );
    let once = compared.clone();
    sets::matching(&mut compared, false, true);
    assert_eq!(compared, once);
}

#[test]
fn matching_proof_keeps_unknown_fields_and_respects_its_conjunct_bound() {
    let receipt = node!({"kind":"Transition","args":{"result":7,"phase":"Before"}});
    let filter = node!({"kind":"CardType","args":"Creature"});
    let mut unknown = matched(receipt.clone(), filter.clone());
    unknown["unknown"] = node!(true);
    let mut nested = matched(unknown, filter.clone());
    let original = nested.clone();
    sets::matching(&mut nested, false, false);
    assert_eq!(nested, original);
    let mut wide = matched(
        matched(
            receipt,
            node!({"kind":"AllOf","args":vec![filter.clone();64]}),
        ),
        filter,
    );
    let original = wide.clone();
    sets::matching(&mut wide, false, false);
    assert_eq!(wide, original);
}

#[test]
fn malformed_identity_filters_cannot_disappear_in_a_conjunction() {
    let unknown = node!({"kind":"Any","unknown":true});
    let mut filters = vec![
        unknown.clone(),
        node!({"kind":"CardType","args":"Creature"}),
    ];
    drop_identity(&mut filters);
    assert!(filters.contains(&unknown));
    let unknown =
        node!({"kind":"AllOf","args":[{"kind":"CardType","args":"Creature"}],"unknown":true});
    let mut filters = vec![unknown.clone()];
    flatten(&mut filters, "AllOf");
    assert_eq!(filters, vec![unknown]);
}
