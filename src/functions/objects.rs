//! A singular query keeps its declared zone when used as an action operand.
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern};
use crate::semantic_values::{OwnedValues, SemanticValues, tagged};

fn query_zone(objects: &Value) -> Option<&Value> {
    match objects["kind"].as_str()? {
        "InZone" => objects.pointer("/args/zone"),
        "Zone" => objects
            .pointer("/args/scope/Shared")
            .or_else(|| objects.pointer("/args/scope/Players/zone")),
        "Matching" | "Take" => query_zone(&objects["args"]["objects"]),
        _ => None,
    }
}

fn singleton_zone(objects: &Value) -> Option<&Value> {
    let reference = &objects["args"];
    let query = &reference["args"];
    (objects["kind"] == "One"
        && reference["kind"] == "Query"
        && query["index"] == 0
        && query["objects"]["kind"] == "InZone"
        && query["objects"]["args"]["objects"]["kind"] == "One")
        .then(|| &query["objects"]["args"]["zone"])
}

pub(crate) fn zone_members(objects: &Value) -> Value {
    if singleton_zone(objects).is_some() {
        return objects.clone();
    }
    if objects["kind"] == "InZone" {
        let inner = &objects["args"]["objects"];
        if singleton_zone(inner) == Some(&objects["args"]["zone"]) {
            return inner.clone();
        }
    }
    let reference = &objects["args"];
    let zone = (objects["kind"] == "One" && reference["kind"] == "Query")
        .then(|| query_zone(&reference["args"]["objects"]))
        .flatten();
    match zone {
        Some(zone) => node!({"kind":"InZone","args":{"objects":objects,"zone":zone}}),
        None => objects.clone(),
    }
}

fn unify_zone_members<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [argument] = args else {
        return Vec::new();
    };
    let mut solutions = Vec::new();
    // A lexical return may add this guard from its actual preceding exile.
    // This is an inverse proposal only: complete reparse must prove that the
    // owning Move and result definition supply that context again.
    if value["kind"] == "InZone"
        && value["args"]["zone"] == "Exile"
        && value["args"]["objects"]["kind"] == "One"
        && value["args"]["objects"]["args"]["kind"] == "Result"
        && value["args"]["objects"]["args"]["args"]["phase"] == "After"
    {
        solutions.extend(argument.unify(&value["args"]["objects"], bindings.clone()));
    }
    if let Some(zone) = singleton_zone(value) {
        let guarded = node!({"kind":"InZone","args":{"objects":value,"zone":zone}});
        solutions.extend(argument.unify_made(&guarded, &bindings));
    }
    if zone_members(value) == *value {
        solutions.extend(argument.unify(value, bindings.clone()));
    }
    if value["kind"] == "InZone"
        && let Some(objects) = value.pointer("/args/objects")
        && zone_members(objects) == *value
    {
        solutions.extend(argument.unify(objects, bindings));
    }
    solutions
}

/// The zone of one announced card target, when its domain is a single zone
/// other than the battlefield.
fn targeted_card_zone<'a, S: SemanticValues>(
    values: &'a S,
    objects: &'a S::Item,
) -> Option<&'a S::Item> {
    let reference = values.field(objects, "args")?;
    let slot = values.path(reference, &["args", "slot"])?;
    let text = |value, field| values.str(values.field(value, field)?);
    if text(objects, "kind") != Some("One")
        || text(reference, "kind") != Some("Target")
        || text(slot, "$sym") != Some("target")
    {
        return None;
    }
    let spec = values.items(values.field(slot, "args")?)?.first()?;
    let domain = values.path(spec, &["kind", "Object"])?;
    let [zone] = values.items(values.field(domain, "zones")?)? else {
        return None;
    };
    (text(domain, "kind") == Some("Card") && values.str(zone) != Some("Battlefield"))
        .then_some(zone)
}

/// A change to one card target in a hidden or public zone applies to that
/// card only while it remains in the zone it was targeted in.
pub(crate) fn zone_card_operand<S: SemanticValues>(
    values: &mut S,
    objects: &S::Item,
) -> Result<S::Item, S::Error> {
    match targeted_card_zone(values, objects).cloned() {
        Some(zone) => {
            let args = values.object([("objects", objects.clone()), ("zone", zone)])?;
            tagged(values, "InZone", Some(args))
        }
        None => Ok(objects.clone()),
    }
}

fn zone_card_members(objects: &Value) -> Value {
    zone_card_operand(&mut OwnedValues, objects).expect("owned record construction cannot fail")
}

/// The inverse of either zone-keeping operand function.
pub(crate) fn unify_zone<'p, 'v>(
    name: &str,
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    if name == "zone_card_members" {
        unify_zone_card_members(args, value, bindings)
    } else {
        unify_zone_members(args, value, bindings)
    }
}

fn unify_zone_card_members<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [argument] = args else {
        return Vec::new();
    };
    if value["kind"] == "InZone"
        && let Some(objects) = value.pointer("/args/objects")
        && zone_card_members(objects) == *value
    {
        return argument.unify(objects, bindings);
    }
    if zone_card_members(value) == *value {
        return argument.unify(value, bindings);
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ir_schema::Ty;

    fn card_target(zones: Value, kind: &str) -> Value {
        let spec = node!({"slot":0,"kind":{"Object":{"kind":kind,"zones":zones}}});
        node!({"kind":"One","args":{"kind":"Target","args":{
            "slot":{"$sym":"target","args":[spec],"at":0},"index":0}}})
    }

    #[test]
    fn a_card_target_keeps_its_single_zone_and_inverts() {
        let args = [Pattern::Hole(
            "objects".into(),
            Ty::Named("ObjectSet".into()),
        )];
        let objects = card_target(node!(["Graveyard"]), "Card");
        let value = zone_card_members(&objects);
        assert_eq!(value["kind"], "InZone");
        assert_eq!(value["args"]["zone"], "Graveyard");
        let found = unify_zone_card_members(&args, &value, Bindings::new());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].get("objects"), Some(&objects));
        assert!(unify_zone_card_members(&args, &objects, Bindings::new()).is_empty());
        for other in [
            card_target(node!(["Battlefield"]), "Card"),
            card_target(node!(["Graveyard", "Exile"]), "Card"),
            card_target(node!(["Graveyard"]), "Permanent"),
            node!({"kind":"One","args":{"kind":"Target","args":{"slot":0,"index":0}}}),
        ] {
            assert_eq!(zone_card_members(&other), other);
            let found = unify_zone_card_members(&args, &other, Bindings::new());
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].get("objects"), Some(&other));
        }
    }

    #[test]
    fn singular_zone_actions_and_their_references_are_inverses() {
        for zone in ["Exile", "Graveyard", "Library"] {
            let scope = if zone == "Exile" {
                node!({"Shared":zone})
            } else {
                node!({"Players":{"zone":zone,"players":{"kind":"One","args":{"kind":"AbilityController"}}}})
            };
            let reference = node!({"kind":"Query","args":{"objects":{"kind":"Zone",
                "args":{"scope":scope,"kind":"Card","filter":{"kind":"ExiledWith","args":{"kind":"Source"}}}},"index":0}});
            let objects = node!({"kind":"One","args":reference});
            let args = [Pattern::Hole(
                "objects".into(),
                Ty::Named("ObjectSet".into()),
            )];
            let value = zone_members(&objects);
            let found = unify_zone_members(&args, &value, Bindings::new());
            assert!(found.iter().any(|b| b.get("objects") == Some(&objects)));
            for binding in &found {
                assert_eq!(zone_members(binding.get("objects").unwrap()), value);
            }
            let mut wrong = value;
            wrong["args"]["zone"] = node!("Battlefield");
            let found = unify_zone_members(&args, &wrong, Bindings::new());
            assert!(found.iter().all(|b| b.get("objects") != Some(&objects)));
        }
        for objects in [
            node!({"kind":"One","args":{"kind":"Source"}}),
            node!({"kind":"Zone","args":{"scope":{"Shared":"Battlefield"},"kind":"Permanent","filter":{"kind":"Any"}}}),
        ] {
            assert_eq!(zone_members(&objects), objects);
        }
    }

    #[test]
    fn a_current_singleton_query_does_not_need_another_zone_check() {
        for zone in ["Exile", "Graveyard", "Library"] {
            let reference = node!({"kind":"Query","args":{"objects":{"kind":"InZone",
                "args":{"objects":{"kind":"One","args":{"kind":"EventDestination"}},"zone":zone}},"index":0}});
            let objects = node!({"kind":"One","args":reference});
            assert_eq!(zone_members(&objects), objects);
            let args = [Pattern::Hole(
                "objects".into(),
                Ty::Named("ObjectSet".into()),
            )];
            let found = unify_zone_members(&args, &objects, Bindings::new());
            let guarded = node!({"kind":"InZone","args":{"objects":objects,"zone":zone}});
            assert_eq!(zone_members(&guarded), objects);
            assert_eq!(found.len(), 2);
            assert!(found.iter().any(|b| b.get("objects") == Some(&objects)));
            assert!(found.iter().any(|b| b.get("objects") == Some(&guarded)));
            for binding in found {
                assert_eq!(zone_members(binding.get("objects").unwrap()), objects);
            }
            let other = node!({"kind":"InZone","args":{"objects":objects,"zone":"Command"}});
            assert_eq!(zone_members(&other), other);
        }
    }
}
