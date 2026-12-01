//! Scalar focus from proved search and random library- or graveyard-selection movements.
use super::{Scope, Step, at_path, transitions};
use crate::model::ir::{
    Count, EventZone, Expr, MovementDestination, ObjectFilter, ObjectKind, ObjectSet, Operation,
    PlayerRef, PlayerSet, SelectionConstraint, ZoneScope,
};
use crate::model::value::{Value, node};

fn single(count: &Count) -> bool {
    matches!(
        count,
        Count::UpTo(Expr::Constant(1))
            | Count::Exactly(Expr::Constant(1))
            | Count::AsManyAsCan(Expr::Constant(1))
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Selection {
    Search,
    Seek,
    Choice,
}

/// A move establishes its referent only after the selection's written filter
/// has resolved. Both operations share the put-clause's initial token.
pub(super) fn prepare(root: &mut Value) -> Result<(), String> {
    crate::functions::branch_bounds(root)?;
    fn last_at(value: &Value) -> u64 {
        let own = value
            .get("$sym")
            .and_then(|_| value["at"].as_u64())
            .unwrap_or(0);
        let child = match value {
            Value::Object(fields) => fields.values().map(last_at).max(),
            Value::Array(items) => items.iter().map(last_at).max(),
            _ => None,
        };
        own.max(child.unwrap_or(0))
    }
    crate::traverse::rewrite(root, &mut |node| {
        if let Some(items) = node.get_mut("instructions").and_then(Value::as_array_mut) {
            for index in 1..items.len() {
                let (before, after) = items.split_at_mut(index);
                let choice = &before[index - 1]["args"]["operation"];
                if choice["kind"] == "ChooseObjects"
                    && after[0]["kind"] == "Effect"
                    && matches!(
                        after[0]["args"]["operation"]["$sym"].as_str(),
                        Some("choice_move_result" | "seek_move_result")
                    )
                {
                    let at = last_at(choice).max(last_at(&after[0]["args"]["operation"]));
                    after[0]["args"]["operation"]["at"] = node!(at);
                }
            }
        }
        crate::traverse::Visit::Children
    });
    Ok(())
}

fn producer(operation: Operation, selection: Selection) -> bool {
    match operation {
        Operation::Search { choices, .. } if selection == Selection::Search => {
            choices.len() == 1 && single(&choices[0].count)
        }
        Operation::ChooseObjects {
            player: PlayerRef::AbilityController,
            objects:
                ObjectSet::Zone {
                    scope:
                        ZoneScope::Players {
                            zone: EventZone::Library | EventZone::Graveyard,
                            players: PlayerSet::One(PlayerRef::AbilityController),
                        },
                    kind: ObjectKind::Card,
                    filter,
                },
            count,
            constraints,
        } if selection == Selection::Seek => {
            single(&count)
                && matches!(constraints.as_slice(), [SelectionConstraint::AtRandom])
                && library_filter(&filter)
        }
        _ => false,
    }
}

/// Noun filters can still contain a current source property at this stage.
/// Cardinality alone establishes the receipt; native validation checks filters
/// after all their contextual operands have been bound.
fn single_choice(value: &Value) -> bool {
    /// Cards of a hand or graveyard; "your hand or graveyard" is one pool of both.
    fn hand_or_graveyard(objects: &Value) -> bool {
        let zone = |zone: &Value| {
            zone["kind"] == "Zone"
                && matches!(
                    zone["args"]["scope"]["Players"]["zone"].as_str(),
                    Some("Hand" | "Graveyard")
                )
                && zone["args"]["kind"] == "Card"
        };
        zone(objects)
            || objects["kind"] == "Union"
                && objects["args"]
                    .as_array()
                    .is_some_and(|zones| !zones.is_empty() && zones.iter().all(zone))
    }
    value["kind"] == "ChooseObjects"
        && value["args"]["player"]["kind"] == "AbilityController"
        && hand_or_graveyard(&value["args"]["objects"])
        && value["args"]["constraints"] == node!([])
        && crate::model::value::from_value::<Count>(&value["args"]["count"])
            .is_ok_and(|count| single(&count))
}

// Library and graveyard cards have owners but no controllers. A following control qualifier
// belongs to the battlefield population inside a comparison, not its card.
fn library_filter(filter: &ObjectFilter) -> bool {
    match filter {
        ObjectFilter::ControlledBy(_) => false,
        ObjectFilter::AllOf(filters) | ObjectFilter::AnyOf(filters) => {
            filters.iter().all(library_filter)
        }
        ObjectFilter::Not(filter) => library_filter(filter),
        _ => true,
    }
}

pub(super) fn marker(
    root: &mut Value,
    scope: &mut Scope,
    path: &[Step],
    name: &str,
    introduced: &[super::references::TargetIntroduction],
) -> Result<bool, String> {
    let selection = match name {
        "search_move_result" => Selection::Search,
        "seek_move_result" => Selection::Seek,
        "choice_move_result" => Selection::Choice,
        _ => return Ok(false),
    };
    let seek = selection == Selection::Seek;
    if path.len() > 128 {
        return Err("search move receipt depth limit".into());
    }
    let mut work = 32768;
    let mut bytes = 1048576;
    if !bounded(root, 0, &mut work, &mut bytes) {
        return Err("search move work limit".into());
    }
    let wrapped = at_path(root, path).ok_or("search move marker path")?["args"]
        .get(0)
        .ok_or("search move needs an operation")?
        .clone();
    let mut plain = super::references::bound_reference(&wrapped, introduced, scope.target_base)?;
    super::filters::strip(&mut plain);
    let operation: Operation = crate::model::value::from_value(plain)
        .map_err(|why| format!("search move operation: {why}"))?;
    let Operation::Move {
        objects: ObjectSet::Selected(selected),
        destination,
        ..
    } = operation
    else {
        return Err("search/seek move needs Selected objects".into());
    };
    if !matches!(
        (&destination, seek),
        (
            MovementDestination::OwnersHand(_) | MovementDestination::Exile { .. },
            true
        ) | (MovementDestination::Battlefield { .. }, false)
    ) {
        return Err("search/seek move destination disagrees with its receipt".into());
    }
    let (depth, index) = path.iter().enumerate().rev().find_map(|(depth, step)| {
        if let Step::Index(index) = step
            && matches!(depth.checked_sub(1).and_then(|n| path.get(n)), Some(Step::Key(k)) if k == "instructions") {
            Some((depth, *index))
        } else { None }
    }).ok_or("search move needs instruction sequence")?;
    let instructions = at_path(root, &path[..depth])
        .and_then(|v| v.as_array())
        .ok_or("search move instruction sequence")?;
    if instructions.len() > 256 {
        return Err("search move instruction limit".into());
    }
    let candidate = instructions[..index].iter().rev().find(|instruction| {
        instruction["kind"] == "Effect"
            && instruction["args"]["result"].as_u64() == Some(selected.0.into())
    });
    let mut filter: Option<Value> = None;
    let scalar = match candidate {
        Some(instruction) => {
            let mut plain = super::references::bound_reference(
                &instruction["args"]["operation"],
                introduced,
                scope.target_base,
            )?;
            super::filters::strip(&mut plain);
            if selection == Selection::Choice {
                if single_choice(&plain) {
                    if plain["args"]["objects"]["kind"] == "Zone" {
                        filter = Some(plain["args"]["objects"]["args"]["filter"].clone());
                    }
                    true
                } else {
                    false
                }
            } else {
                let op_filter = match selection {
                    Selection::Search => {
                        plain["args"]["choices"].get(0).map(|c| c["filter"].clone())
                    }
                    Selection::Seek => Some(plain["args"]["objects"]["args"]["filter"].clone()),
                    Selection::Choice => None,
                };
                if crate::model::value::from_value(plain)
                    .is_ok_and(|operation| producer(operation, selection))
                {
                    filter = op_filter;
                    true
                } else {
                    false
                }
            }
        }
        None => false,
    };
    if selection != Selection::Search && !scalar {
        return Err(
            "seek move requires one random card from the controller's library or graveyard".into(),
        );
    }
    // Shared found-actions also serve plural searches. They retain their exact
    // old operation, without manufacturing a scalar referent.
    if scalar
        && (selection != Selection::Search
            || instructions.get(index + 1).is_some_and(|next| {
                next["kind"] == "Effect" && next["args"]["operation"]["kind"] == "Shuffle"
            }))
    {
        let result = transitions::effect_result(root, path)?;
        let reference = node!({"kind":"Result","args":{
            "result":result,"phase":"After","index":0}});
        scope.objects.push(reference.clone());
        scope.named_object = Some(reference.clone());
        if let Some(filter) = filter {
            let kind = match destination {
                MovementDestination::Battlefield { .. } => ObjectKind::Permanent,
                _ => ObjectKind::Card,
            };
            super::qualified::moved(scope, reference, kind, &filter)?;
        }
        scope.others.clear();
        scope.pronoun = None;
    }
    Ok(true)
}

fn bounded(value: &Value, depth: usize, work: &mut usize, bytes: &mut usize) -> bool {
    if depth > 128 || *work == 0 {
        return false;
    }
    *work -= 1;
    match value {
        Value::String(text) => charge(bytes, text.len()),
        Value::Array(values) => values.iter().all(|v| bounded(v, depth + 1, work, bytes)),
        Value::Object(values) => values
            .iter()
            .all(|(k, v)| charge(bytes, k.len()) && bounded(v, depth + 1, work, bytes)),
        _ => true,
    }
}

fn charge(bytes: &mut usize, amount: usize) -> bool {
    match bytes.checked_sub(amount) {
        Some(left) => {
            *bytes = left;
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;

    fn engine() -> &'static Engine {
        crate::test_support::engine()
    }

    #[test]
    fn seek_receipts_keep_followups_off_the_source_and_previous_target() {
        let parsed = engine()
            .parse(
                "Seek Study",
                "Tap target creature. Seek a land card and put it onto the battlefield tapped.",
            )
            .unwrap();
        assert_eq!(parsed.readings.len(), 1);
        let steps = &parsed.readings[0][0]["args"]["body"]["instructions"];
        assert_eq!(
            steps[3]["args"]["operation"]["args"]["objects"],
            node!({"kind":"One","args":{"kind":"Result","args":{
            "result":steps[2]["args"]["result"],"phase":"After","index":0}}})
        );
        let parsed = engine().parse("Seek Study", "When this creature enters, seek a creature card and put a +1/+1 counter on this creature.").unwrap();
        assert_eq!(parsed.readings.len(), 1);
        assert_eq!(
            parsed.readings[0][0]["args"]["body"]["instructions"][2]["args"]["operation"]["args"]["placements"]
                [0]["recipients"]["args"],
            node!({"kind":"One","args":{"kind":"Source"}})
        );
    }

    #[test]
    fn seek_comparison_qualifiers_belong_to_the_counted_battlefield_population() {
        let parsed = engine()
            .parse(
                "Seek Study",
                "Seek a permanent card with mana value equal to the number of lands you control.",
            )
            .unwrap();
        assert_eq!(parsed.readings.len(), 1);
        let filter = &parsed.readings[0][0]["args"]["body"]["instructions"][0]["args"]["operation"]
            ["args"]["objects"]["args"]["filter"];
        assert_eq!(filter["args"].as_array().unwrap().len(), 2);
        assert_eq!(
            filter["args"][1]["args"]["test"]["args"]["value"]["args"]["args"]["filter"]["args"][1]
                ["kind"],
            "ControlledBy"
        );
        assert!(
            engine()
                .parse("Seek Study", "Seek a land card you control.")
                .is_err()
        );
    }

    fn example(count: u64) -> (Value, Vec<Step>) {
        let fixtures: Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/search-move-receipt.json"
        ))
        .unwrap();
        let frame = fixtures
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == "Fabled Passage")
            .unwrap();
        let mut root = frame["expected"][0]["args"]["body"]["instructions"][0]["args"].clone();
        root["instructions"][0]["args"]["result"] = node!(19);
        root["instructions"][0]["args"]["operation"]["args"]["choices"][0]["count"]["UpTo"]["args"] =
            node!(count);
        root["instructions"][1]["args"]["result"] = node!(27);
        root["instructions"][1]["args"]["operation"]["args"]["objects"]["args"] = node!(19);
        let operation = root["instructions"][1]["args"]["operation"].take();
        root["instructions"][1]["args"]["operation"] =
            node!({"$sym":"search_move_result","args":[operation]});
        (
            root,
            vec![
                Step::Key("instructions".into()),
                Step::Index(1),
                Step::Key("args".into()),
                Step::Key("operation".into()),
            ],
        )
    }
    #[test]
    fn actual_move_after_address_survives_shuffle() {
        let (mut root, path) = example(1);
        let mut scope = Scope::default();
        assert!(marker(&mut root, &mut scope, &path, "search_move_result", &[]).unwrap());
        assert_eq!(
            scope.object(),
            Some(node!({"kind":"Result","args":{"result":27,"phase":"After","index":0}}))
        );
        assert_eq!(
            root["instructions"][1]["args"]["operation"]["args"][0]["kind"],
            "Move"
        );
    }
    #[test]
    fn plural_search_does_not_guess_first_card() {
        let (mut root, path) = example(2);
        let mut scope = Scope::default();
        marker(&mut root, &mut scope, &path, "search_move_result", &[]).unwrap();
        assert!(scope.objects.is_empty());
    }
    #[test]
    fn mismatched_search_or_missing_shuffle_has_no_focus() {
        for mismatch in [true, false] {
            let (mut root, path) = example(1);
            if mismatch {
                root["instructions"][0]["args"]["result"] = node!(18);
            } else {
                root["instructions"].as_array_mut().unwrap().remove(2);
            }
            let mut scope = Scope::default();
            marker(&mut root, &mut scope, &path, "search_move_result", &[]).unwrap();
            assert!(scope.objects.is_empty());
        }
    }
    #[test]
    fn raw_strings_and_keys_are_bounded_before_cloning() {
        for key in [true, false] {
            let (mut root, path) = example(1);
            if key {
                root.as_object_mut()
                    .unwrap()
                    .insert("x".repeat(1048577), Value::Null);
            } else {
                root["large"] = node!("x".repeat(1048577));
            }
            assert!(
                marker(
                    &mut root,
                    &mut Scope::default(),
                    &path,
                    "search_move_result",
                    &[]
                )
                .is_err()
            );
        }
    }
    #[test]
    fn assigned_target_player_preview_does_not_consume_introductions() {
        let (mut root, path) = example(1);
        let target = node!({"kind":"Target","args":{"slot":{
            "$sym":"target","args":["player"],"at":4},"index":0}});
        root["instructions"][0]["args"]["operation"]["args"]["searcher"] = target.clone();
        root["instructions"][0]["args"]["operation"]["args"]["library_owner"] = target;
        let original = root["instructions"][0].clone();
        let mut scope = Scope {
            target_base: 3,
            ..Scope::default()
        };
        let introduced = vec![((4, node!("player")), 1)];
        marker(
            &mut root,
            &mut scope,
            &path,
            "search_move_result",
            &introduced,
        )
        .unwrap();
        assert_eq!(scope.object().unwrap()["args"]["result"], 27);
        assert_eq!(root["instructions"][0], original);
    }

    #[test]
    fn typed_preview_ignores_context_metadata_without_mutating_the_source() {
        let (mut root, path) = example(1);
        root["instructions"][0]["args"]["operation"]["args"]["choices"][0]["filter"] = node!({"$sym":"in_filter","args":[{"kind":"SharesNameWith",
                "args":{"$sym":"pump_name_ref","args":[{"kind":"Source"}]}}]});
        let original = root["instructions"][0].clone();
        let mut scope = Scope::default();
        marker(&mut root, &mut scope, &path, "search_move_result", &[]).unwrap();
        assert_eq!(scope.object().unwrap()["args"]["result"], 27);
        assert_eq!(root["instructions"][0], original);
    }
}
