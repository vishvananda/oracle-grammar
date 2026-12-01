//! Reject an unproved legacy holder/event alias after an explicitly revealed card,
//! and a bare "it" tested right after one library card is observed.
//! No operand is retargeted: the complete proper reading owns its reveal receipt
//! and later value snapshot, not a fresh read of the next library card.
use super::{Scope, Step, qualified, symbol_name};
use crate::model::value::{Value, node};

fn at<'a>(mut value: &'a Value, path: &[Step]) -> Option<&'a Value> {
    for step in path {
        value = match step {
            Step::Key(key) => value.get(key)?,
            Step::Index(index) => value.get(*index)?,
        };
    }
    Some(value)
}
fn keys(path: &[Step], names: &[&str]) -> bool {
    path.len() == names.len()
        && path
            .iter()
            .zip(names)
            .all(|(step, name)| matches!(step, Step::Key(key) if key.as_str() == *name))
}
pub(super) fn scalar_suffix(mut path: &[Step], mut objects: &Value) -> bool {
    // Each exact unary annotation consumes two path steps. The existing path
    // bound therefore also bounds this transparent-operand walk.
    while matches!(
        symbol_name(objects),
        Some("zone_members" | "exile_followup")
    ) {
        let Some([inner]) = objects["args"].as_array().map(Vec::as_slice) else {
            return false;
        };
        if path.len() < 2
            || !matches!(&path[0], Step::Key(key) if key == "args")
            || path[1] != Step::Index(0)
        {
            return false;
        }
        path = &path[2..];
        objects = inner;
    }
    objects["kind"] == "One" && keys(path, &["args"])
}

struct Proof {
    result: Option<u32>,
}
fn eligible(root: &Value, path: &[Step]) -> Result<Option<Proof>, String> {
    if !matches!(
        root["kind"].as_str(),
        Some("Spell" | "Activated" | "Triggered")
    ) || path.len() < 9
        || !keys(&path[..3], &["args", "body", "instructions"])
        || !keys(&path[4..8], &["args", "operation", "args", "objects"])
    {
        return Ok(None);
    }
    let Step::Index(index) = path[3] else {
        return Ok(None);
    };
    if index == 0 {
        return Ok(None);
    }
    let Some(instructions) = root
        .pointer("/args/body/instructions")
        .and_then(Value::as_array)
    else {
        return Ok(None);
    };
    let Some(effect) = instructions.get(index) else {
        return Ok(None);
    };
    if effect["kind"] != "Effect"
        || effect["args"]["operation"]["kind"] != "Move"
        || !scalar_suffix(&path[8..], &effect["args"]["operation"]["args"]["objects"])
    {
        return Ok(None);
    }
    let Some(reference) = at(root, path) else {
        return Ok(None);
    };
    if symbol_name(reference) != Some("current_named_object") || reference["args"] != node!([]) {
        return Ok(None);
    }
    let previous = &instructions[index - 1];
    if previous["kind"] != "Effect" || previous["args"]["operation"]["kind"] != "Reveal" {
        return Ok(None);
    }
    let operation = &previous["args"]["operation"];
    crate::functions::branch_bounds(operation)?;
    if operation["args"]["objects"]
        != node!({"kind":"Take","args":{
        "objects":{"kind":"Zone","args":{"scope":{"Players":{"zone":"Library","players":{"kind":"One","args":{"kind":"AbilityController"}}}},"kind":"Card","filter":{"kind":"Any"}}},
        "count":{"kind":"Constant","args":1},"from":"Top"}})
    {
        return Ok(None);
    }
    Ok(Some(Proof {
        result: previous["args"]["result"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok()),
    }))
}

/// A first optional move keeps the enclosing instruction's position.
fn move_site<'a>(root: &Value, path: &'a [Step]) -> Option<(&'a [Step], usize)> {
    let mut sequences =
        (1..path.len())
            .rev()
            .filter_map(|depth| match (&path[depth - 1], &path[depth]) {
                (Step::Key(key), Step::Index(index)) if key == "instructions" => {
                    Some((&path[..depth], *index))
                }
                _ => None,
            });
    let (sequence, index) = sequences.next()?;
    let instruction = at(root, sequence)?.get(index)?;
    let suffix = path.strip_prefix(sequence)?.get(1..)?;
    if instruction["kind"] != "Effect"
        || instruction["args"]["operation"]["kind"] != "Move"
        || suffix.len() < 5
        || !keys(&suffix[..4], &["args", "operation", "args", "objects"])
        || !scalar_suffix(
            &suffix[4..],
            &instruction["args"]["operation"]["args"]["objects"],
        )
    {
        return None;
    }
    if index == 0
        && let Some((outer, at_index)) = sequences.next()
        && at(root, outer)?.get(at_index)?["kind"] == "Optional"
        && keys(
            sequence.strip_prefix(outer)?.get(1..)?,
            &["args", "body", "instructions"],
        )
    {
        return Some((outer, at_index));
    }
    Some((sequence, index))
}

/// A first optional move still follows the observation immediately. Neither a
/// different branch nor an intervening instruction can borrow that antecedent.
fn single_card_before_move<'a>(root: &'a Value, path: &[Step]) -> Option<&'a Value> {
    let (sequence, index) = move_site(root, path)?;
    let previous = at(root, sequence)?.get(index.checked_sub(1)?)?;
    let operation = &previous["args"]["operation"];
    (previous["kind"] == "Effect"
        && (operation["kind"] == "LookAt" && one_library_card(&operation["args"]["objects"])
            || one_searched_card(operation)
            || one_chosen_card(operation)))
    .then_some(previous)
}

/// A bare pronoun immediately after a one-card look denotes the inspected
/// card. The bounded look-and-move production supplies the complete operand.
pub(super) fn optional_top_graveyard_pronoun(root: &Value, path: &[Step]) -> Result<(), String> {
    let Some((sequence, index)) = move_site(root, path) else {
        return Ok(());
    };
    let Some(instructions) = at(root, sequence).and_then(Value::as_array) else {
        return Ok(());
    };
    let (Some(optional), Some(previous)) = (
        instructions.get(index),
        index
            .checked_sub(1)
            .and_then(|index| instructions.get(index)),
    ) else {
        return Ok(());
    };
    let lookup = &previous["args"]["operation"];
    let moving = &optional["args"]["body"]["instructions"][0]["args"]["operation"];
    if previous["kind"] == "Effect"
        && lookup["kind"] == "LookAt"
        && one_library_card(&lookup["args"]["objects"])
        && optional["kind"] == "Optional"
        && moving["kind"] == "Move"
        && moving["args"]["destination"]
            .get("OwnersGraveyard")
            .is_some()
    {
        return Err("the optional move needs the single previously inspected library card".into());
    }
    Ok(())
}

/// The first move in a successful optional one-card look follows that look.
fn paid_library_look(root: &Value, path: &[Step]) -> Option<()> {
    let (sequence, index) = move_site(root, path)?;
    let [
        conditional_path @ ..,
        Step::Key(args),
        Step::Key(branch),
        Step::Key(_),
    ] = sequence
    else {
        return None;
    };
    if index != 0 || args != "args" || branch != "then" {
        return None;
    }
    let conditional = at(root, conditional_path)?;
    let test = &conditional["args"]["condition"];
    let [outer @ .., Step::Index(before)] = conditional_path else {
        return None;
    };
    let previous = at(root, outer)?.get(before.checked_sub(1)?)?;
    let paid = &previous["args"]["operation"];
    if conditional["kind"] != "If"
        || test["kind"] != "PaymentChosen"
        || test["args"].as_u64()? != previous["args"]["result"].as_u64()?
        || previous["kind"] != "Effect"
        || paid["kind"] != "PayCost"
        || paid["args"]["optional"] != true
    {
        return None;
    }
    let [part] = paid["args"]["cost"]["parts"].as_array()?.as_slice() else {
        return None;
    };
    let action = part.get("PlayerAction")?;
    let [look] = action["body"]["instructions"].as_array()?.as_slice() else {
        return None;
    };
    let operation = &look["args"]["operation"];
    (look["kind"] == "Effect"
        && operation["kind"] == "LookAt"
        && action["player"] == paid["args"]["player"]
        && operation["args"]["player"] == action["player"]
        && one_library_card(&operation["args"]["objects"]))
    .then_some(())
}

/// One ordinary library search selects at most one card, even when finding
/// one is optional. An earlier object cannot stand in for that selection.
fn one_searched_card(operation: &Value) -> bool {
    if operation["kind"] != "Search"
        || operation["args"]["also"] != node!([])
        || operation["args"]["either"] != false
        || operation["args"]["outside"] != false
    {
        return false;
    }
    let Some([choice]) = operation["args"]["choices"].as_array().map(Vec::as_slice) else {
        return false;
    };
    ["Exactly", "AsManyAsCan", "UpTo"]
        .iter()
        .any(|kind| choice["count"][*kind] == node!({"kind":"Constant","args":1}))
}

/// A choice with a one-card bound supplies its actual selection to the next move.
fn one_chosen_card(operation: &Value) -> bool {
    operation["kind"] == "ChooseObjects"
        && operation["args"]["constraints"] == node!([])
        && ["Exactly", "AsManyAsCan", "UpTo"]
            .iter()
            .any(|kind| operation["args"]["count"][*kind] == node!({"kind":"Constant","args":1}))
        && {
            let objects = &operation["args"]["objects"];
            let zone = if objects["kind"] == "Take" {
                &objects["args"]["objects"]
            } else {
                objects
            };
            zone["kind"] == "Zone" && zone["args"]["kind"] == "Card"
        }
}

pub(super) fn resolve(
    root: &Value,
    path: &[Step],
    own: bool,
    scope: &Scope,
) -> Result<Value, String> {
    // Decide ownership/shape before invoking the existing reference clone path.
    let proof = if own { eligible(root, path)? } else { None };
    let reference = qualified::card(scope)?;
    if reference == node!({"kind":"Source"}) && super::historical_death::unproved_source(root, path)
    {
        return Err(
            "a historical death card requires its destination query, not the source".into(),
        );
    }
    if own
        && at(root, path).is_some_and(|node| symbol_name(node) == Some("current_named_object"))
        && let Some(previous) = single_card_before_move(root, path)
    {
        let operation = &previous["args"]["operation"];
        let result = &previous["args"]["result"];
        let chosen = matches!(operation["kind"].as_str(), Some("Search" | "ChooseObjects"));
        crate::functions::branch_bounds(operation)?;
        let receipt = node!({"kind":"Query","args":{
            "objects":{"kind":if chosen { "Selected" } else { "Observed" },"args":result},"index":0}});
        let same_card = if chosen {
            reference
                == node!({"kind":"Result","args":{
                "result":result,"phase":"After","index":0}})
        } else {
            let objects = &operation["args"]["objects"];
            let queried = node!({"kind":"Query","args":{"objects":objects,"index":0}});
            reference == queried || objects["kind"] == "One" && reference == objects["args"]
        };
        if reference != receipt && !same_card {
            return Err("that card needs the preceding one-card observation or selection".into());
        }
    }
    if own && reference == node!({"kind":"Source"}) && paid_library_look(root, path).is_some() {
        return Err("that card in a successful look branch is the card just looked at".into());
    }
    if let Some(proof) = proof {
        let same = proof.result.is_some_and(|result| {
            reference
                == node!({"kind":"Query","args":{
            "objects":{"kind":"Observed","args":result},"index":0}})
        });
        if !same {
            return Err(
                "that card after revealing one library card needs that actual reveal receipt"
                    .into(),
            );
        }
    }

    Ok(reference)
}

/// One card read off a library top: a one-card slice, or the library's first card
/// as a seeded "look at <the top card of your library>" spells it.
fn one_library_card(objects: &Value) -> bool {
    let query = &objects["args"]["args"];
    super::card_receipt::top_card(objects)
        || objects["kind"] == "One"
            && objects["args"]["kind"] == "Query"
            && query["index"] == 0
            && query["objects"]["kind"] == "Zone"
            && query["objects"]["args"]["scope"]["Players"]["zone"] == "Library"
}

/// The branch tests the single card just revealed. Its first unqualified
/// move refers to that tested card in either arm.
pub(super) fn tests_previous_reveal(previous: &Value, branch: &Value) -> bool {
    let reveal = &previous["args"]["operation"];
    let test = &branch["args"]["condition"];
    let left = &test["args"]["left"];
    let matching = &left["args"];
    let observed = &matching["args"]["objects"];
    previous["kind"] == "Effect"
        && reveal["kind"] == "Reveal"
        && super::card_receipt::top_card(&reveal["args"]["objects"])
        && branch["kind"] == "If"
        && test["kind"] == "Compare"
        && test["args"]["test"]
            == node!({"kind":"Compare","args":{
                "comparison":"GreaterOrEqual","value":{"kind":"Constant","args":1}
            }})
        && left["kind"] == "CountObjects"
        && matching["kind"] == "Matching"
        && observed["kind"] == "Observed"
        && observed["args"].is_u64()
        && observed["args"] == previous["args"]["result"]
}

/// The effect `instruction` performs last: itself, or the last effect of a conditional
/// branch that ends it ("If you do, reveal the top card of your library.").
fn last_effect(instruction: &Value) -> &Value {
    let body = match instruction["kind"].as_str() {
        Some("If") => &instruction["args"]["then"]["instructions"],
        Some("Optional") => &instruction["args"]["body"]["instructions"],
        _ => return instruction,
    };
    body.as_array()
        .and_then(|body| body.last())
        .map_or(instruction, last_effect)
}

/// "Reveal the top card of your library. If it's a land card, ...": right after one
/// library card is revealed or looked at, "it's <kind> card" counts that card among
/// the cards observed, as `top_reveal_test` and `top_card_put_onto_battlefield` read it.
/// A bare "it" tested there is refused, so the generic test can't add a twin naming the
/// creature that entered, the attacker, the card itself or the observed card's first
/// member.
pub(super) fn tested_pronoun(root: &Value, path: &[Step]) -> Result<(), String> {
    let Some(start) = path.len().checked_sub(5) else {
        return Ok(());
    };
    let Step::Index(index) = path[start] else {
        return Ok(());
    };
    if index == 0 || !keys(&path[start + 1..], &["args", "condition", "args", "object"]) {
        return Ok(());
    }
    let Some(instructions) = at(root, &path[..start]).and_then(Value::as_array) else {
        return Ok(());
    };
    let (Some(test), Some(previous)) = (instructions.get(index), instructions.get(index - 1))
    else {
        return Ok(());
    };
    let operation = &last_effect(previous)["args"]["operation"];
    if test["kind"] == "If"
        && test["args"]["condition"]["kind"] == "ObjectMatches"
        && matches!(operation["kind"].as_str(), Some("Reveal" | "LookAt"))
        && one_library_card(&operation["args"]["objects"])
    {
        return Err("a test right after one library card is observed counts that card".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Value, Vec<Step>, Scope) {
        let root = node!({"kind":"Triggered","args":{"body":{"instructions":[{"kind":"Effect","args":{"result":17,"operation":{"kind":"Reveal","args":{"objects":{"kind":"Take","args":{"objects":{"kind":"Zone","args":{"scope":{"Players":{"zone":"Library","players":{"kind":"One","args":{"kind":"AbilityController"}}}},"kind":"Card","filter":{"kind":"Any"}}},"count":{"kind":"Constant","args":1},"from":"Top"}}}}}},{"kind":"Effect","args":{"result":18,"operation":{"kind":"Move","args":{"objects":{"kind":"One","args":{"$sym":"current_named_object","args":[],"at":10}},"destination":{"OwnersHand":{"counters":[],"states":[]}},"qualifiers":[]}}}}]}}});
        (
            root,
            steps("/args/body/instructions/1/args/operation/args/objects/args"),
            Scope {
                objects: vec![node!({"kind":"Source"})],
                root_card_scope: true,
                ..Scope::default()
            },
        )
    }
    fn steps(pointer: &str) -> Vec<Step> {
        pointer
            .trim_start_matches('/')
            .split('/')
            .map(|s| s.parse().map_or_else(|_| Step::Key(s.into()), Step::Index))
            .collect()
    }
    #[test]
    fn holder_and_permanent_event_fallbacks_refuse_without_operand_rewrite() {
        let (root, path, mut scope) = fixture();
        let unchanged = root.clone();
        for kind in ["Source", "EventSubject", "GrantingObject"] {
            scope.objects = vec![node!({"kind":kind})];
            assert!(resolve(&root, &path, true, &scope).is_err());
        }
        assert_eq!(root, unchanged);
    }
    #[test]
    fn exact_unary_action_envelope_retains_lexical_card_proof() {
        let (mut root, _, scope) = fixture();
        let objects = root
            .pointer_mut("/args/body/instructions/1/args/operation/args/objects")
            .unwrap();
        *objects = node!({"$sym":"exile_followup","args":[objects.clone()],"at":9});
        let path = steps("/args/body/instructions/1/args/operation/args/objects/args/0/args");
        assert!(resolve(&root, &path, true, &scope).is_err());
        root.pointer_mut("/args/body/instructions/1/args/operation/args/objects/args")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(node!({"kind":"Any"}));
        assert_eq!(
            resolve(&root, &path, true, &scope).unwrap(),
            node!({"kind":"Source"})
        );
    }
    #[test]
    fn only_the_exact_previous_reveal_receipt_proves_marker_identity() {
        let (root, path, mut scope) = fixture();
        let right =
            node!({"kind":"Query","args":{"objects":{"kind":"Observed","args":17},"index":0}});
        scope.objects = vec![right.clone()];
        assert_eq!(resolve(&root, &path, true, &scope).unwrap(), right);
        for reference in [
            node!({"kind":"Query","args":{"objects":{"kind":"Observed","args":16},"index":0}}),
            node!({"kind":"Target","args":{"slot":2,"index":0}}),
            node!({"kind":"EventSubject"}),
        ] {
            scope.objects = vec![reference.clone()];
            scope.references.push(qualified::event(
                reference,
                &node!({"kind":"Any"}),
                true,
                false,
            ));
            assert!(resolve(&root, &path, true, &scope).is_err());
        }
        let mut explicit = root.clone();
        let target = node!({"kind":"Target","args":{"slot":2,"index":0}});
        *explicit
            .pointer_mut("/args/body/instructions/1/args/operation/args/objects/args")
            .unwrap() = target.clone();
        scope.objects = vec![target.clone()];
        assert_eq!(resolve(&explicit, &path, true, &scope).unwrap(), target);
    }
    #[test]
    fn unsupported_producers_and_explicit_words_keep_old_behavior() {
        let (root, path, scope) = fixture();
        for pointer in [
            "/args/body/instructions/0/args/operation/args/objects/args/count/args",
            "/args/body/instructions/0/args/operation/args/objects/args/objects/args/scope/Players/players/args/kind",
        ] {
            let mut variant = root.clone();
            *variant.pointer_mut(pointer).unwrap() = if pointer.ends_with("kind") {
                node!("EventSubject")
            } else {
                node!(2)
            };
            assert_eq!(
                resolve(&variant, &path, true, &scope).unwrap(),
                node!({"kind":"Source"})
            );
        }
        let mut variant = root.clone();
        variant
            .pointer_mut("/args/body/instructions/1/args/operation/args/objects/args/$sym")
            .unwrap()
            .clone_from(&node!("self"));
        assert_eq!(
            resolve(&variant, &path, true, &scope).unwrap(),
            node!({"kind":"Source"})
        );
        assert_eq!(
            resolve(&root, &path, false, &scope).unwrap(),
            node!({"kind":"Source"})
        );
        assert!(!scope.nested().root_card_scope);
    }
    #[test]
    fn intervening_action_and_nested_programs_cannot_borrow_the_proof() {
        let (mut root, _, scope) = fixture();
        let instructions = root
            .pointer_mut("/args/body/instructions")
            .unwrap()
            .as_array_mut()
            .unwrap();
        instructions.insert(
            1,
            node!({"kind":"Effect","args":{"result":99,"operation":{"kind":"GainLife"}}}),
        );
        let path = steps("/args/body/instructions/2/args/operation/args/objects/args");
        assert_eq!(
            resolve(&root, &path, true, &scope).unwrap(),
            node!({"kind":"Source"})
        );
        let (inner, _, _) = fixture();
        let wrapped = node!({"kind":"Triggered","args":{"body":{"instructions":[{"kind":"If","args":{"then":inner["args"]["body"]}}]}}});
        let path = steps(
            "/args/body/instructions/0/args/then/instructions/1/args/operation/args/objects/args",
        );
        assert_eq!(
            resolve(&wrapped, &path, true, &scope).unwrap(),
            node!({"kind":"Source"})
        );
    }
    #[test]
    fn oversized_candidate_producer_fails_closed_before_reference_clone() {
        let (mut root, path, scope) = fixture();
        let mut deep = node!(null);
        for _ in 0..130 {
            deep = node!([deep]);
        }
        root["args"]["body"]["instructions"][0]["args"]["operation"]["args"]["extra"] = deep;
        assert!(resolve(&root, &path, true, &scope).is_err());
    }
}
