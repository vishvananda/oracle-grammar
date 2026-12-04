//! An unqualified `other` contrasts with a prior compatible target, otherwise
//! with the holder. Ordinary event/pronoun focus does not establish that contrast.
use super::{Scope, Step, at_path, symbol_name};
use crate::model::ir::{DamageSubject, ObjectDomain, ObjectRef};
use crate::model::semantics::single_damage;
use crate::model::value::{Value, node};
use std::collections::BTreeSet;

// Shared through Arc in Referent: snapshots never clone this filter payload.
pub(super) struct Target {
    reference: ObjectRef,
    filter: Value,
    single: bool,
}

pub(super) fn target(reference: &Value, spec: &Value) -> Option<Target> {
    let domain: ObjectDomain = crate::model::value::from_value(&spec["kind"]["Object"]).ok()?;
    if domain != ObjectDomain::permanent() {
        return None;
    }
    let single = ["Exactly", "UpTo", "AsManyAsCan"].iter().any(|tag| {
        let count = &spec["count"][tag];
        count["kind"] == "Constant" && count["args"] == 1
    });
    Some(Target {
        reference: crate::model::value::from_value(reference).ok()?,
        filter: spec["filter"].clone(),
        single,
    })
}

/// Only positively stated noun domains participate; controller/color modifiers
/// do not change which earlier object the contrast names. Disjunctions require
/// proof in every target-filter branch rather than treating one arm as a fact.
fn implies(filter: &Value, noun: &Value) -> bool {
    if filter == noun {
        return true;
    }
    let Some(parts) = filter["args"].as_array() else {
        return false;
    };
    match filter["kind"].as_str() {
        Some("AllOf") => parts.iter().any(|part| implies(part, noun)),
        Some("AnyOf") => !parts.is_empty() && parts.iter().all(|part| implies(part, noun)),
        _ => false,
    }
}

fn compatible(filter: &Value, domain: &Value) -> bool {
    match domain["kind"].as_str() {
        Some("CardType" | "Subtype") => implies(filter, domain),
        Some("AllOf") => domain["args"]
            .as_array()
            .is_some_and(|parts| parts.iter().all(|part| compatible(filter, part))),
        Some("AnyOf") => domain["args"]
            .as_array()
            .is_some_and(|parts| parts.iter().any(|part| compatible(filter, part))),
        _ => true,
    }
}

/// The card types a description names; a subtype names its own card type.
fn card_types(filter: &Value, types: &mut BTreeSet<String>) {
    use crate::model::mtg_types::{ArtifactType, CreatureType, EnchantmentType, LandType};
    let subtype = |name: &Value| {
        let of = |ok: bool, ty: &str| ok.then(|| ty.to_string());
        of(
            crate::model::value::from_value::<CreatureType>(&name).is_ok(),
            "Creature",
        )
        .or_else(|| {
            of(
                crate::model::value::from_value::<ArtifactType>(&name).is_ok(),
                "Artifact",
            )
        })
        .or_else(|| {
            of(
                crate::model::value::from_value::<EnchantmentType>(&name).is_ok(),
                "Enchantment",
            )
        })
        .or_else(|| {
            of(
                crate::model::value::from_value::<LandType>(&name).is_ok(),
                "Land",
            )
        })
    };
    match filter["kind"].as_str() {
        Some("CardType") => types.extend(filter["args"].as_str().map(str::to_string)),
        Some("Subtype") => types.extend(subtype(&filter["args"])),
        Some("AllOf" | "AnyOf") => {
            for part in filter["args"].as_array().into_iter().flatten() {
                card_types(part, types);
            }
        }
        _ => {}
    }
}

/// Whether an earlier target's description and a later "other" noun can name the same
/// kind of object. Without card types on either side, nothing sets them apart.
fn shares_card_type(earlier: &Value, later: &Value) -> bool {
    let (mut first, mut second) = (BTreeSet::new(), BTreeSet::new());
    card_types(earlier, &mut first);
    card_types(later, &mut second);
    first.is_empty() || second.is_empty() || !first.is_disjoint(&second)
}

/// "Another target" in the paid continuation contrasts with the permanent
/// named in the first sentence. Its type can overlap even when the second
/// target's noun is different. The kicked spell is the subject of the test.
fn paid_return(
    root: &Value,
    path: &[Step],
    scope: &Scope,
    introduced: &[super::references::TargetIntroduction],
) -> Option<Value> {
    let [
        Step::Key(args),
        Step::Key(body),
        Step::Key(instructions),
        Step::Index(1),
        tail @ ..,
    ] = path
    else {
        return None;
    };
    if root["kind"] != "Spell" || args != "args" || body != "body" || instructions != "instructions"
    {
        return None;
    }
    let [first, branch] = root["args"]["body"]["instructions"].as_array()?.as_slice() else {
        return None;
    };
    let (branch, target_path) = if matches!(symbol_name(branch), Some("leading_if" | "resolution"))
    {
        let [Step::Key(args), Step::Index(0), rest @ ..] = tail else {
            return None;
        };
        if args != "args" {
            return None;
        }
        (&branch["args"][0], rest)
    } else {
        (branch, tail)
    };
    let [
        Step::Key(args),
        Step::Key(then),
        Step::Key(instructions),
        Step::Index(0),
        Step::Key(effect_args),
        Step::Key(operation),
        ..,
    ] = target_path
    else {
        return None;
    };
    let test = &branch["args"]["condition"];
    let checked = &test["args"]["object"];
    let follow = &branch["args"]["then"]["instructions"][0]["args"]["operation"];
    let follow = if symbol_name(follow) == Some("owner_return") {
        follow["args"].get(0)?
    } else {
        follow
    };
    if args != "args"
        || then != "then"
        || instructions != "instructions"
        || effect_args != "args"
        || operation != "operation"
        || !(single_damage(follow)
            || matches!(
                follow["kind"].as_str(),
                Some("Move" | "Destroy" | "CreateReplacement")
            ))
        || branch["kind"] != "If"
        || test["kind"] != "ObjectMatches"
        || !(checked["kind"] == "Source" || symbol_name(checked) == Some("self"))
        || test["args"]["filter"] != node!({"kind":"State","args":"Kicked"})
        || branch["args"]["otherwise"]["instructions"] != node!([])
        || !matches!(
            branch["args"]["then"]["instructions"]
                .as_array()?
                .as_slice(),
            [_]
        )
        || first["kind"] != "Effect"
    {
        return None;
    }
    let mut moved = &first["args"]["operation"];
    if symbol_name(moved) == Some("owner_return") {
        moved = moved["args"].get(0)?;
    }
    let reference = acted_target(moved, follow)?;
    if reference["kind"] != "Target" || reference["args"]["index"] != 0 {
        return None;
    }
    let earlier =
        super::references::bound_reference(reference, introduced, scope.target_base).ok()?;
    let matches = |target: &Target| {
        target.single
            && crate::model::value::to_value(&target.reference)
                .ok()
                .as_ref()
                == Some(&earlier)
    };
    scope
        .references
        .iter()
        .filter_map(|item| item.other_target.as_deref())
        .any(matches)
        .then_some(earlier)
}

// These repeated actions name two single battlefield targets. A source's
// absence does not make it the referent of "another" in the kicked clause.
fn acted_target<'a>(first: &'a Value, following: &Value) -> Option<&'a Value> {
    let args = &first["args"];
    match first["kind"].as_str()? {
        "Move" if args["destination"].get("OwnersHand").is_some() => {
            (args["objects"]["kind"] == "One").then_some(&args["objects"]["args"])
        }
        "Destroy" if following["kind"] == "Destroy" => {
            (args["objects"]["kind"] == "One").then_some(&args["objects"]["args"])
        }
        "CreateReplacement" if following["kind"] == "CreateReplacement" => {
            let event = &args["event"]["Damage"];
            let next = &following["args"]["event"]["Damage"];
            if event["kind"] == "Combat"
                && next["kind"] == "Combat"
                && args["limit"] == "UntilExpired"
                && following["args"]["limit"] == "UntilExpired"
                && single_damage_source(&next["sources"]).is_some()
            {
                single_damage_source(&event["sources"])
            } else {
                None
            }
        }
        _ => None,
    }
}

fn single_damage_source(filter: &Value) -> Option<&Value> {
    match filter["kind"].as_str()? {
        "SameObject" => Some(&filter["args"]),
        "InSet" if filter["args"]["kind"] == "One" => Some(&filter["args"]["args"]),
        _ => None,
    }
}

// For a matching arrival, "other" contrasts with that entering object.
// Outside an entering event, this threshold still excludes the ability holder.
fn entering_control_count(root: &Value, path: &[Step], domain: &Value) -> bool {
    let [Step::Key(args), Step::Key(condition), ..] = path else {
        return false;
    };
    if args != "args"
        || condition != "intervening_if"
        || root["kind"] != "Triggered"
        || !matches!(domain["kind"].as_str(), Some("Subtype" | "CardType"))
    {
        return false;
    }
    let mut event = &root["args"]["event"];
    while let Some(inner) = super::events::inner(event) {
        event = inner;
    }
    let arrival = &event["ZoneChange"];
    let controlled =
        node!({"kind":"ControlledBy","args":{"kind":"One","args":{"kind":"AbilityController"}}});
    let objects = if arrival["to"] == "Battlefield" {
        &arrival["objects"]
    } else {
        let player_event = &event["Player"];
        if player_event["event"] != "EntersUnderControl"
            || !(player_event["players"]["kind"] == "All"
                || player_event["players"] == controlled["args"])
        {
            return false;
        }
        &player_event["objects"]
    };
    implies(objects, domain) && implies(objects, &controlled)
}

pub(super) fn control_count(root: &mut Value, path: &[Step], marker: &str) -> Result<bool, String> {
    if marker != "control_other_count" {
        return Ok(false);
    }
    let domain = at_path(root, path).ok_or("counted other path")?["args"][0].clone();
    let reference = if entering_control_count(root, path, &domain) {
        node!({"kind":"EventSubject"})
    } else {
        node!({"kind":"Source"})
    };
    *at_path(root, path).ok_or("counted other path")? = reference;
    Ok(true)
}

pub(super) fn resolve_marker(
    marker: &str,
    root: &Value,
    path: &[Step],
    scope: &Scope,
    domain: &Value,
    introduced: &[super::references::TargetIntroduction],
) -> Result<Value, String> {
    match marker {
        "another_target_reference" => paid_return(root, path, scope, introduced)
            .map_or_else(|| another_target(scope, domain), Ok),
        "other_reference" => resolve(scope, domain),
        "other_filter" => super::other_filter::resolve(scope, domain),
        _ => Err("unknown contextual-other marker".into()),
    }
}

pub(super) fn resolve(scope: &Scope, domain: &Value) -> Result<Value, String> {
    // An explicitly acted-on holder supersedes an earlier target contrast.
    // Event focus is deliberately absent from this test.
    if scope.object() == Some(node!({"kind":"Source"})) {
        return Ok(holder_contrast(scope, domain));
    }
    let mut eligible = scope.references.iter().filter_map(|entry| {
        let target = entry.other_target.as_ref()?;
        let ObjectRef::Target { slot, .. } = &target.reference else {
            return None;
        };
        // Independent generated triggers cannot acquire an outer target as an
        // implicit contrast; ordinary lexical continuations retain their floor.
        (usize::from(slot.0) >= scope.target_base && compatible(&target.filter, domain))
            .then_some(target)
    });
    let Some(target) = eligible.next() else {
        return Ok(holder_contrast(scope, domain));
    };
    if !target.single || eligible.next().is_some() {
        return Err("other needs one compatible prior target, not a target group".into());
    }
    crate::model::value::to_value(&target.reference).map_err(|error| error.to_string())
}

/// A directly preceding target of the same kind establishes an explicit contrast.
/// An earlier artifact, enchantment, land or Equipment target does not merely by
/// coming first: "other target creatures" then excludes the source (Jaheira, Heroic
/// Harper; Amy Rose). Event focus does not contrast.
fn another_target(scope: &Scope, domain: &Value) -> Result<Value, String> {
    if let Some(reference) = scope.object() {
        if reference["kind"] == "Target" {
            let typed: ObjectRef =
                crate::model::value::from_value(&reference).map_err(|error| error.to_string())?;
            let ObjectRef::Target { slot, index } = typed else {
                return Err("another target needs a target reference".into());
            };
            let target = scope
                .references
                .iter()
                .filter_map(|entry| entry.other_target.as_ref())
                .find(|target| {
                    matches!(&target.reference, ObjectRef::Target { slot: prior, index: at }
                        if prior.0 == slot.0 && *at == index)
                });
            let Some(target) =
                target.filter(|target| target.single && usize::from(slot.0) >= scope.target_base)
            else {
                return Err("another target needs a singular prior battlefield target".into());
            };
            if shares_card_type(&target.filter, domain) {
                return Ok(reference);
            }
            return resolve(scope, domain);
        }
        // Native normalization surfaces the distinguished Damage role as
        // EventSubject. A proof for one role never licenses its sibling.
        if scope
            .other_source_damage
            .is_some_and(|role| reference == node!({"kind":"Damage","args":role}))
        {
            return Ok(node!({"kind":"EventSubject"}));
        }
        if scope.other_source_event
            && matches!(
                reference["kind"].as_str(),
                Some("EventSubject" | "EventDestination")
            )
        {
            return Ok(reference);
        }
    }
    resolve(scope, domain)
}

/// Retain the existing self-event spelling only with a source-identity proof.
/// In particular a general land/creature event cannot supply this contrast.
pub(super) fn source_event(event: &Value) -> bool {
    if let Some(inner) = super::events::inner(event) {
        return source_event(inner);
    }
    if let Some(cases) = event["AnyOf"].as_array() {
        return !cases.is_empty() && cases.iter().all(source_event);
    }
    if event["Batch"]["per"] == "Subject" {
        return source_event(&event["Batch"]["event"]);
    }
    let source = node!({"kind":"SameObject","args":{"kind":"Source"}});
    if let Some(objects) = super::events::object_event(event) {
        return objects == &source;
    }
    if event["Counters"]["objects"] == source || event["Attack"]["attackers"] == source {
        return true;
    }
    source_damage(event).is_some()
}

/// Direct damage focus is a typed Damage role, not an EventSubject spelling.
/// Prove exactly the distinguished role against the holder before surfacing it.
pub(super) fn source_damage(event: &Value) -> Option<DamageSubject> {
    if let Some(inner) = super::events::inner(event) {
        return source_damage(inner);
    }
    let source = node!({"kind":"SameObject","args":{"kind":"Source"}});
    match event["Damage"]["subject"].as_str() {
        Some("Source") if event["Damage"]["sources"] == source => Some(DamageSubject::Source),
        Some("Recipient") if event["Damage"]["recipients"]["Objects"] == source => {
            Some(DamageSubject::Recipient)
        }
        _ => None,
    }
}

fn source(scope: &Scope) -> Value {
    // Preserve the existing holder spelling's proven source-departure role.
    node!({"kind":if scope.leaving {"EventSubject"} else {"Source"}})
}

fn creature() -> Value {
    node!({"kind":"CardType","args":"Creature"})
}

/// A noncreature attachment is never among "other creatures". An Aura's
/// static contrasts them with the creature it enchants; an attachment's
/// trigger with the creature its event dealt damage to.
fn holder_contrast(scope: &Scope, domain: &Value) -> Value {
    if implies(domain, &creature()) {
        if scope.attached_holder {
            return node!({"kind":"AttachedTo","args":{"kind":"Source"}});
        }
        if let Some(counterpart) = damaged_counterpart(scope) {
            return counterpart;
        }
    }
    source(scope)
}

/// The creature a noncreature attachment's damage event names besides its subject.
fn damaged_counterpart(scope: &Scope) -> Option<Value> {
    let recipient = node!({"kind":"Damage","args":"Recipient"});
    (scope.attached_trigger && scope.others.contains(&recipient)).then_some(recipient)
}

/// `each other creature`, spelled with a pronoun or a learned Source fallback:
/// in a noncreature attachment's damage trigger the contrast is the damaged
/// creature, as in Kusari-Gama. A distributive Pump count keeps its member.
pub(super) fn counterpart_marker(
    root: &mut Value,
    scope: &Scope,
    path: &[Step],
    name: &str,
) -> Result<bool, String> {
    let Some(counterpart) = damaged_counterpart(scope) else {
        return Ok(false);
    };
    let marker = match (name, path) {
        ("it", [annotation @ .., Step::Key(args), Step::Index(0)]) if args == "args" => annotation,
        ("pump_other_ref", _) => path,
        _ => return Ok(false),
    };
    if marker.len() > 128 {
        return Ok(false);
    }
    let mut node: &Value = root;
    let mut domain = None;
    for step in marker {
        match node["kind"].as_str() {
            Some("AllOf") => domain = Some(node),
            Some("Pump") => return Ok(false),
            _ => {}
        }
        node = match step {
            Step::Key(key) => &node[key.as_str()],
            Step::Index(index) => &node[*index],
        };
    }
    let constant = name != "it" && super::pump_counts::constant_marker(node);
    if !(constant || name == "it" && symbol_name(node) == Some("pump_other_ref"))
        || !domain.is_some_and(|filter| implies(filter, &creature()))
    {
        return Ok(false);
    }
    *at_path(root, path).ok_or("damaged counterpart path")? = counterpart;
    Ok(true)
}

/// What a card attaches to when it is not a creature itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Attachment {
    #[default]
    None,
    /// Enchants creatures, without a bestow creature form.
    Aura,
    /// Enchants a noncreature permanent or a player.
    OtherAura,
    /// Equips creatures, without a reconfigure creature form.
    Equipment,
}

pub(crate) fn attachment(abilities: &Value) -> Attachment {
    let Some(items) = abilities.as_array() else {
        return Attachment::None;
    };
    let items = items.iter().map(super::presentation::core);
    let mechanic = |name: &str| {
        items
            .clone()
            .any(|item| item["kind"] == "Mechanic" && item["args"]["mechanic"] == name)
    };
    if items.clone().any(|item| {
        item["kind"] == "Enchant" && implies(&item["args"]["hosts"]["Permanents"], &creature())
    }) && !mechanic("Bestow")
    {
        return Attachment::Aura;
    }
    if items.clone().any(|item| item["kind"] == "Enchant") && !mechanic("Bestow") {
        return Attachment::OtherAura;
    }
    if items
        .clone()
        .any(|item| item["kind"] == "Activated" && item["args"]["origin"] == "Equip")
        && !mechanic("Reconfigure")
    {
        return Attachment::Equipment;
    }
    Attachment::None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn creature() -> Value {
        node!({"kind":"CardType","args":"Creature"})
    }

    fn specification(count: Value, filter: Value) -> Value {
        node!({"kind":{"Object":{"kind":"Permanent","zones":["Battlefield"]}},
            "count":count,"filter":filter})
    }

    fn with_target(scope: &mut Scope, slot: usize, count: Value, filter: Value) {
        let reference = node!({"kind":"Target","args":{"slot":slot,"index":0}});
        super::super::qualified::target(scope, reference, &specification(count, filter)).unwrap();
    }

    #[test]
    fn another_target_keeps_subtype_and_union_targets_without_domain_proof() {
        for filter in [
            node!({"kind":"Subtype","args":"Dinosaur"}),
            node!({"kind":"AnyOf","args":[creature(),
                {"kind":"CardType","args":"Artifact"}]}),
        ] {
            let mut scope = Scope::default();
            with_target(
                &mut scope,
                0,
                node!({"Exactly":{"kind":"Constant","args":1}}),
                filter,
            );
            scope
                .objects
                .push(node!({"kind":"Target","args":{"slot":0,"index":0}}));
            assert_eq!(
                another_target(&scope, &creature()).unwrap()["kind"],
                "Target"
            );
            assert_eq!(resolve(&scope, &creature()).unwrap()["kind"], "Source");
        }
    }

    #[test]
    fn another_target_rejects_groups_and_does_not_capture_unrelated_events() {
        let mut scope = Scope::default();
        with_target(
            &mut scope,
            0,
            node!({"Exactly":{"kind":"Constant","args":2}}),
            creature(),
        );
        scope
            .objects
            .push(node!({"kind":"Target","args":{"slot":0,"index":0}}));
        assert!(another_target(&scope, &creature()).is_err());
        let mut scope = Scope::default();
        scope.objects.push(node!({"kind":"EventSubject"}));
        assert_eq!(
            another_target(&scope, &creature()).unwrap()["kind"],
            "Source"
        );
        scope.other_source_event = true;
        assert_eq!(
            another_target(&scope, &creature()).unwrap()["kind"],
            "EventSubject"
        );
    }

    #[test]
    fn only_the_proven_damage_role_can_surface_as_event_subject() {
        let mut scope = Scope {
            other_source_event: true,
            other_source_damage: Some(DamageSubject::Source),
            ..Scope::default()
        };
        scope.objects.push(node!({"kind":"Damage","args":"Source"}));
        assert_eq!(
            another_target(&scope, &creature()).unwrap()["kind"],
            "EventSubject"
        );
        scope
            .objects
            .push(node!({"kind":"Damage","args":"Recipient"}));
        assert_eq!(
            another_target(&scope, &creature()).unwrap()["kind"],
            "Source"
        );
        scope.other_source_damage = Some(DamageSubject::Recipient);
        assert_eq!(
            another_target(&scope, &creature()).unwrap()["kind"],
            "EventSubject"
        );
    }

    #[test]
    fn source_event_proof_requires_every_alternative_and_the_distinguished_role() {
        let objects = node!({"kind":"SameObject","args":{"kind":"Source"}});
        let own = node!({"Object":{"event":"Attacks","objects":objects}});
        assert!(source_event(&node!({"AnyOf":[own.clone(),own.clone()]})));
        assert!(!source_event(
            &node!({"AnyOf":[own,{"Object":{"event":"Attacks","objects":creature()}}]})
        ));
        assert!(!source_event(&node!({"AnyOf":[]})));
        let damage = node!({"Damage":{"subject":"Source","sources":objects,
            "recipients":{"Objects":creature()}}});
        assert!(source_event(&damage));
        assert_eq!(source_damage(&damage), Some(DamageSubject::Source));
        let mut recipient = damage;
        recipient["Damage"]["subject"] = node!("Recipient");
        assert!(!source_event(&recipient));
        assert_eq!(source_damage(&recipient), None);
        assert!(source_event(&node!({"Batch":{"per":"Subject","event":{
            "Counters":{"objects":objects}}}})));
    }

    #[test]
    fn noun_metadata_does_not_collect_its_filter_references_twice() {
        for marker in ["other_reference", "another_target_reference"] {
            let source = node!({"$sym":"self","args":[],"at":20});
            let filter = node!({"kind":"AllOf","args":[creature(),
            {"kind":"MadeBy","args":source}]});
            let value = node!({"kind":"AllOf","args":[
                {"kind":"Not","args":{"kind":"SameObject","args":{"$sym":marker,"args":[filter],"at":10}}}, filter
            ]});
            let mut found = Vec::new();
            super::super::references::collect(
                &value,
                &mut Vec::new(),
                &mut found,
                super::super::filters::Context::Outside,
                &mut false,
            );
            assert_eq!(found.len(), 2);
            assert_eq!(found.iter().filter(|item| item.at == 20).count(), 1);
        }
    }

    #[test]
    fn event_focus_is_not_an_other_contrast() {
        let mut scope = Scope::default();
        scope.objects.push(node!({"kind":"EventSubject"}));
        assert_eq!(
            resolve(&scope, &creature()).unwrap(),
            node!({"kind":"Source"})
        );
    }

    #[test]
    fn singular_target_is_eligible_and_groups_refuse() {
        let mut scope = Scope::default();
        with_target(
            &mut scope,
            0,
            node!({"Exactly":{"kind":"Constant","args":1}}),
            creature(),
        );
        assert_eq!(resolve(&scope, &creature()).unwrap()["kind"], "Target");
        with_target(
            &mut scope,
            1,
            node!({"Exactly":{"kind":"Constant","args":1}}),
            creature(),
        );
        assert!(resolve(&scope, &creature()).is_err());
        let mut group = Scope::default();
        with_target(
            &mut group,
            0,
            node!({"Exactly":{"kind":"Constant","args":2}}),
            creature(),
        );
        assert!(resolve(&group, &creature()).is_err());
    }

    #[test]
    fn unrelated_target_domains_keep_the_holder_contrast() {
        let mut scope = Scope::default();
        with_target(
            &mut scope,
            0,
            node!({"Exactly":{"kind":"Constant","args":1}}),
            node!({"kind":"CardType","args":"Land"}),
        );
        assert_eq!(
            resolve(&scope, &creature()).unwrap(),
            node!({"kind":"Source"})
        );
    }

    #[test]
    fn disjunctions_do_not_prove_a_noun_or_capture_an_outer_target() {
        assert!(!compatible(
            &node!({"kind":"AnyOf","args":[creature(),
            {"kind":"CardType","args":"Artifact"}]}),
            &creature()
        ));
        let mut scope = Scope::default();
        with_target(
            &mut scope,
            0,
            node!({"Exactly":{"kind":"Constant","args":1}}),
            creature(),
        );
        scope.target_base = 1;
        assert_eq!(
            resolve(&scope, &creature()).unwrap(),
            node!({"kind":"Source"})
        );
    }
}
