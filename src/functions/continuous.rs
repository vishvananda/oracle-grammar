//! Split a continuous clause into maximal runs with independent evaluation.
//! Keeping run order makes the inverse linear and preserves every interleaving.
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern};

use crate::semantic_values::{OwnedValues, SemanticValues, tagged};
use smallvec::SmallVec;

fn creature_animation<S: SemanticValues>(values: &S, change: &S::Item) -> bool {
    let Some(args) = values.field(change, "args") else {
        return false;
    };
    match values.tag(change, "kind") {
        Some("AddCardType") => values.str(args) == Some("Creature"),
        Some("SetCardTypes") => matches!(values.items(args), Some([kind])
            if values.str(kind) == Some("Creature")),
        _ => false,
    }
}

fn creature_changes<'a, S: SemanticValues>(
    values: &'a S,
    change: &'a S::Item,
) -> Option<&'a [S::Item]> {
    if values.tag(change, "kind") != Some("Subtypes") {
        return None;
    }
    let edit = values.field(change, "args")?;
    values
        .path(edit, &["Replace", "Creature"])
        .and_then(|types| values.items(types))
        .or_else(|| {
            values
                .field(edit, "Add")
                .and_then(|types| values.items(types))
                .filter(|types| {
                    types
                        .iter()
                        .all(|kind| crate::model::subtype::creature_subtype(&values.owned(kind)))
                })
        })
}

pub(super) fn listed_creature_types(change: &Value) -> Option<&[Value]> {
    creature_changes(&OwnedValues, change)
}

/// CR 205.1b: an explicit retention phrase adds the animation's creature types.
/// Only the immediate animation changes are visited.
pub(crate) fn retain_animation_types<S: SemanticValues>(
    values: &mut S,
    value: &S::Item,
) -> Result<S::Item, S::Error> {
    let changes = values
        .items(value)
        .ok_or_else(|| S::refused("retained animation needs changes"))?;
    if changes.len() > 64
        || changes
            .iter()
            .filter(|c| super::sets_base_stats(values, c))
            .count()
            != 1
        || changes
            .iter()
            .filter(|c| creature_animation(values, c))
            .count()
            != 1
        || changes
            .iter()
            .filter(|c| {
                creature_changes(values, c).is_some()
                    || values.tag(c, "kind") == Some("AllCreatureTypes")
            })
            .count()
            > 8
    {
        return Err(S::refused(
            "retained animation needs one creature animation",
        ));
    }
    let changes = changes.iter().cloned().collect::<SmallVec<[_; 8]>>();
    let output = changes
        .into_iter()
        .map(|change| retained_change(values, change))
        .collect::<Result<SmallVec<[_; 8]>, _>>()?;
    values.list(output)
}

fn retained_change<S: SemanticValues>(
    values: &mut S,
    change: S::Item,
) -> Result<S::Item, S::Error> {
    if values.tag(&change, "kind") == Some("SetCardTypes") && creature_animation(values, &change) {
        let creature = values.text("Creature")?;
        return tagged(values, "AddCardType", Some(creature));
    }
    if values.tag(&change, "kind") == Some("Subtypes")
        && let Some(types) = values
            .path(&change, &["args", "Replace", "Creature"])
            .filter(|types| values.items(types).is_some())
            .cloned()
    {
        let args = values.object([("Add", types)])?;
        return values.set_field(&change, "args", args);
    }
    Ok(change)
}

pub(crate) fn unify_retained_animation_types<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [inner] = args else {
        return Vec::new();
    };
    if !retain_animation_types(&mut OwnedValues, value).is_ok_and(|retained| retained == *value) {
        return Vec::new();
    }
    retained_preimages(value)
        .into_iter()
        .flat_map(|changes| inner.unify_made(&changes, &bindings))
        .collect()
}

fn retained_preimages(value: &Value) -> Vec<Value> {
    let indices: Vec<usize> = value
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter_map(|(i, c)| listed_creature_types(c).is_some().then_some(i))
        .collect();
    let creature = value
        .as_array()
        .unwrap()
        .iter()
        .position(|change| creature_animation(&OwnedValues, change))
        .expect("validated retained creature animation");
    // At most eight subtype changes and one card-type choice: 512 preimages.
    (0..1usize << (indices.len() + 1))
        .map(|mask| {
            let mut candidate = value.clone();
            if mask & (1 << indices.len()) != 0 {
                candidate[creature] = node!({"kind":"SetCardTypes","args":["Creature"]});
            }
            for (bit, index) in indices.iter().enumerate() {
                if mask & (1 << bit) != 0 {
                    let types = candidate[*index]["args"]["Add"].take();
                    candidate[*index]["args"] = node!({"Replace":{"Creature":types}});
                }
            }
            candidate
        })
        .collect()
}

pub(crate) fn retain_animation<S: SemanticValues>(
    values: &mut S,
    value: &S::Item,
) -> Result<S::Item, S::Error> {
    if values.tag(value, "kind") != Some("CreateContinuousEffect") {
        return Err(S::refused("retention needs a continuous animation"));
    }
    let path = &["args", "changes"];
    let changes = values
        .path(value, path)
        .cloned()
        .unwrap_or_else(|| values.null());
    let changes = retain_animation_types(values, &changes)?;
    values.replace_at(value, path, changes)
}

pub(crate) fn unify_retained_animation<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [inner] = args else {
        return Vec::new();
    };
    if !retain_animation(&mut OwnedValues, value).is_ok_and(|retained| retained == *value) {
        return Vec::new();
    }
    retained_preimages(&value["args"]["changes"])
        .into_iter()
        .flat_map(|changes| {
            let mut candidate = value.clone();
            candidate["args"]["changes"] = changes;
            inner.unify_made(&candidate, &bindings)
        })
        .collect()
}

fn rules(change: &Value) -> bool {
    matches!(change["kind"].as_str(), Some("Rule" | "PlayerRule"))
}

fn evaluation(rule: bool) -> Value {
    node!(if rule { "LiveObjects" } else { "Snapshot" })
}

fn changes(value: &Value) -> Result<&[Value], String> {
    if value["kind"] != "Effect"
        || value
            .pointer("/args/operation/kind")
            .and_then(Value::as_str)
            != Some("CreateContinuousEffect")
    {
        return Err("@continuous_parts needs a continuous-effect instruction".into());
    }
    value
        .pointer("/args/operation/args/changes")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .map(Vec::as_slice)
        .ok_or_else(|| "@continuous_parts needs nonempty changes".into())
}

pub(crate) fn parts(template: &Value) -> Result<Value, String> {
    let changes = changes(template)?;
    let mut base = template.clone();
    base["args"]["operation"]["args"]["changes"] = node!([]);
    let mut output = Vec::new();
    let mut start = 0;
    while start < changes.len() {
        let rule = rules(&changes[start]);
        let mut end = start + 1;
        while end < changes.len() && rules(&changes[end]) == rule {
            end += 1;
        }
        let mut part = base.clone();
        let fields = &mut part["args"]["operation"]["args"];
        fields["changes"] = node!(changes[start..end]);
        fields["evaluation"] = evaluation(rule);
        output.push(part);
        start = end;
    }
    Ok(Value::Array(output))
}

fn common(value: &Value) -> Value {
    let mut value = value.clone();
    value["args"].as_object_mut().unwrap().remove("result");
    let fields = value["args"]["operation"]["args"].as_object_mut().unwrap();
    fields.remove("changes");
    fields.remove("evaluation");
    super::plain(&value)
}

fn combined(value: &Value) -> Option<Value> {
    let items = value.as_array()?;
    let first = items.first()?;
    changes(first).ok()?;
    let wanted = common(first);
    let mut all = Vec::new();
    let mut previous = None;
    for item in items {
        let changes = changes(item).ok()?;
        let rule = rules(&changes[0]);
        if previous == Some(rule)
            || changes.iter().any(|change| rules(change) != rule)
            || item.pointer("/args/operation/args/evaluation") != Some(&evaluation(rule))
            || common(item) != wanted
        {
            return None;
        }
        previous = Some(rule);
        all.extend_from_slice(changes);
    }
    let mut template = first.clone();
    // Unbinding introduces a target at one use only. Keep that introduction as
    // the shared subject while comparing the remaining uses by their address.
    if let Some(affected) = items.iter().find_map(|item| {
        let affected = item.pointer("/args/operation/args/affected")?;
        (super::plain(affected) != *affected).then_some(affected)
    }) {
        template["args"]["operation"]["args"]["affected"] = affected.clone();
    }
    template["args"]["operation"]["args"]["changes"] = node!(all);
    template["args"]["operation"]["args"]["evaluation"] = node!("Snapshot");
    Some(template)
}

pub(crate) fn unify_parts<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let ([template], Some(combined)) = (args, combined(value)) else {
        return Vec::new();
    };
    template.unify_made(&combined, &bindings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retention_inverse_keeps_mixed_modes_and_has_a_finite_bound() {
        let mut changes = node!([
            {"kind":"SetBasePowerToughness","args":{"power":{"kind":"Constant","args":2},"toughness":{"kind":"Constant","args":3}}},
            {"kind":"AddCardType","args":"Creature"},
            {"kind":"Subtypes","args":{"Add":["Bird"]}},
            {"kind":"Subtypes","args":{"Add":["Angel"]}}
        ]);
        let actual: std::collections::BTreeSet<_> = retained_preimages(&changes)
            .iter()
            .map(|v| {
                assert_eq!(
                    retain_animation_types(&mut OwnedValues, v).unwrap(),
                    changes
                );
                (
                    v[2]["args"]["Add"].is_array(),
                    v[3]["args"]["Add"].is_array(),
                )
            })
            .collect();
        assert_eq!(
            actual,
            [(true, true), (true, false), (false, true), (false, false)].into()
        );
        let extra = changes[2].clone();
        for _ in 0..6 {
            changes.as_array_mut().unwrap().push(extra.clone());
        }
        assert!(retain_animation_types(&mut OwnedValues, &changes).is_ok());
        assert_eq!(retained_preimages(&changes).len(), 512);
        changes.as_array_mut().unwrap().push(extra);
        assert!(retain_animation_types(&mut OwnedValues, &changes).is_err());
    }

    #[test]
    fn explicit_retention_preserves_prior_card_types_after_a_creature_setter() {
        let original = node!([
            {"kind":"SetBasePowerToughness","args":{"power":{"kind":"Constant","args":4},"toughness":{"kind":"Constant","args":4}}},
            {"kind":"Subtypes","args":{"Replace":{"Creature":["Dragon"]}}},
            {"kind":"SetCardTypes","args":["Creature"]}
        ]);
        let kept = retain_animation_types(&mut OwnedValues, &original).unwrap();
        assert_eq!(kept[1]["args"], node!({"Add":["Dragon"]}));
        assert_eq!(kept[2], node!({"kind":"AddCardType","args":"Creature"}));
        assert!(retained_preimages(&kept).contains(&original));
        for candidate in retained_preimages(&kept) {
            assert_eq!(
                retain_animation_types(&mut OwnedValues, &candidate).unwrap(),
                kept
            );
        }
        let mut unsupported = original;
        unsupported[2]["args"] = node!(["Creature", "Planeswalker"]);
        assert!(retain_animation_types(&mut OwnedValues, &unsupported).is_err());
    }

    #[test]
    fn retention_keeps_every_creature_type_as_written() {
        let changes = node!([
            {"kind":"SetBasePowerToughness","args":{"power":{"kind":"Constant","args":2},"toughness":{"kind":"Constant","args":2}}},
            {"kind":"AddCardType","args":"Creature"},
            {"kind":"AllCreatureTypes"}
        ]);
        assert_eq!(
            retain_animation_types(&mut OwnedValues, &changes).unwrap(),
            changes
        );
        let preimages = retained_preimages(&changes);
        assert_eq!(preimages.len(), 2);
        assert!(preimages.contains(&changes));
        assert!(preimages.iter().all(|v| v[2] == changes[2]));
    }

    fn template(changes: Value) -> Value {
        node!({"kind":"Effect","args":{"result":0,"operation":{
            "kind":"CreateContinuousEffect","args":{"source":{"kind":"Source"},
            "affected":{"Objects":{"kind":"One","args":{"kind":"Source"}}},
            "changes":changes,"duration":"EndOfTurn","evaluation":"Snapshot"}}}})
    }

    #[test]
    fn every_small_interleaving_splits_and_combines_without_losing_order() {
        for count in 1..=6 {
            for mask in 0..1 << count {
                let changes: Vec<Value> = (0..count).map(|i| {
                    if mask >> i & 1 == 1 {
                        node!({"kind":"Rule","args":{"AttackException":{"ignore":"Defender","defenders":"Any"}}})
                    } else {
                        node!({"kind":"Pump","args":{"power":{"kind":"Constant","args":i},"toughness":{"kind":"Constant","args":1}}})
                    }
                }).collect();
                let template = template(node!(changes));
                let split = parts(&template).unwrap();
                assert_eq!(combined(&split), Some(template));
            }
        }
    }

    #[test]
    fn inverse_refuses_mismatched_subjects_durations_and_evaluation() {
        let input = template(node!([
            {"kind":"Pump","args":{"power":{"kind":"Constant","args":1},"toughness":{"kind":"Constant","args":1}}},
            {"kind":"Rule","args":{"AttackException":{"ignore":"Defender","defenders":"Any"}}}
        ]));
        for field in ["source", "affected", "duration", "evaluation"] {
            let mut split = parts(&input).unwrap();
            split[1]["args"]["operation"]["args"][field] = Value::Null;
            assert!(combined(&split).is_none(), "{field}");
        }
        assert!(parts(&template(node!([]))).is_err());
        assert!(combined(&node!([])).is_none());
    }

    #[test]
    fn inverse_preserves_one_target_introduction_in_the_shared_subject() {
        let mut input = template(node!([
            {"kind":"Pump","args":{"power":{"kind":"Constant","args":1},"toughness":{"kind":"Constant","args":1}}},
            {"kind":"Rule","args":{"AttackException":{"ignore":"Defender","defenders":"Any"}}}
        ]));
        input["args"]["operation"]["args"]["affected"] = node!({"Objects":{"kind":"One","args":{
            "kind":"Target","args":{"slot":0,"index":0}}}});
        let mut split = parts(&input).unwrap();
        let mention = node!({"$sym":"target","at":0,"args":[{"slot":0}]});
        split[1]["args"]["operation"]["args"]["affected"]["Objects"]["args"]["args"]["slot"] =
            mention.clone();
        let restored = combined(&split).unwrap();
        assert_eq!(super::super::plain(&restored), input);
        assert_eq!(
            restored["args"]["operation"]["args"]["affected"]["Objects"]["args"]["args"]["slot"],
            mention
        );
    }
}
