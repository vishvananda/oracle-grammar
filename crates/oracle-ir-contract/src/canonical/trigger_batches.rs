//! Normalize event grouping when only one event-independent trigger can resolve.
use crate::value::{Value, node};

fn entry_or_death(event: &Value) -> bool {
    (event["ZoneChange"]["from"] == "Battlefield" && event["ZoneChange"]["to"] == "Graveyard")
        || event["ZoneChange"]["to"] == "Battlefield"
        || event["Player"]["event"] == "EntersUnderControl"
}

fn once_per_turn(value: &Value) -> bool {
    value["kind"] == "Triggered" && value["args"]["limits"]["per_turn"] == 1
}

pub fn limited_single_event(value: &Value) -> bool {
    once_per_turn(value) && entry_or_death(&value["args"]["event"])
}

fn enter(work: &mut usize, depth: usize) -> Result<(), String> {
    if *work == 0 || depth > 128 {
        return Err("event-free trigger work/depth limit".into());
    }
    *work -= 1;
    Ok(())
}

// Conservative across nested declarations too: a correct Batch remains
// available when this redundant representation cannot prove independence.
fn event_read(value: &Value, work: &mut usize, depth: usize) -> Result<bool, String> {
    enter(work, depth)?;
    if matches!(
        value["kind"].as_str(),
        Some(
            "EventSubject"
                | "EventDestination"
                | "EventStackObject"
                | "EventOther"
                | "EventOtherPlayer"
                | "EventGroup"
                | "EventAmount"
                | "EventActivationX"
                | "EventActivationCountersRemoved"
                | "EventWasSacrifice"
                | "Damage"
                | "DamageRecipients"
                | "DamagedByEvent"
                | "CountersTheEventPut"
                | "Discarded"
                | "BlockPair"
                | "Scoped"
                | "Prior"
                | "Primitive"
                | "Term"
                | "Form"
        )
    ) || matches!(value.as_str(), Some("SpentOnEventCost" | "ProducedByEvent"))
    {
        return Ok(true);
    }
    match value {
        Value::Object(fields) => {
            for child in fields.values() {
                if event_read(child, work, depth + 1)? {
                    return Ok(true);
                }
            }
        }
        Value::Array(items) => {
            for child in items {
                if event_read(child, work, depth + 1)? {
                    return Ok(true);
                }
            }
        }
        _ => {}
    }
    Ok(false)
}

/// Reject collapsed groups if resolution, announcement, or an intervening
/// condition observes the triggering participant or group. This proof is shared
/// by pre-canonical grammar binding and canonical comparison of saved IR.
pub fn event_independent(value: &Value) -> Result<bool, String> {
    let mut work = 131_072;
    for field in ["announcement", "intervening_if", "body"] {
        if event_read(&value["args"][field], &mut work, 0)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn source_exclusion(filter: &Value, source: &Value) -> bool {
    let exclusion = |value: &Value| value["kind"] == "Not" && value["args"] == *source;
    exclusion(filter)
        || (filter["kind"] == "AllOf"
            && filter["args"]
                .as_array()
                .is_some_and(|items| items.iter().any(exclusion)))
}

fn disjoint_source_union(left: &Value, right: &Value) -> Option<Value> {
    let is_source =
        |value: &Value| value["kind"] == "SameObject" && value["args"]["kind"] == "Source";
    if (is_source(left) && source_exclusion(right, left))
        || (is_source(right) && source_exclusion(left, right))
    {
        return Some(node!({"kind":"AnyOf", "args":[left,right]}));
    }
    None
}

fn disjoint_event_union(value: &Value) -> Option<Value> {
    let events = value["args"]["event"]["AnyOf"].as_array()?.as_slice();
    if let [left, right] = events
        && once_per_turn(value)
    {
        let (first, second) = (&left["ZoneChange"], &right["ZoneChange"]);
        if first["from"] == "Battlefield"
            && second["from"] == "Battlefield"
            && first["to"] == "Graveyard"
            && second["to"] == "Graveyard"
        {
            let objects = disjoint_source_union(&first["objects"], &second["objects"])?;
            return Some(node!({"ZoneChange":{
                "objects":objects,"from":"Battlefield","to":"Graveyard"
            }}));
        }
    }
    let [a, b, c] = events else {
        return None;
    };
    // Only the two mutually exclusive face-up alternatives are combined.
    // The independently matched entry event keeps its own subject and scope.
    for (entrant, left, right) in [(a, b, c), (b, a, c), (c, a, b)] {
        let (first, second) = (&left["Object"], &right["Object"]);
        if entrant["Player"]["event"] == "EntersUnderControl"
            && first["event"] == "TurnsFaceUp"
            && second["event"] == "TurnsFaceUp"
        {
            let objects = disjoint_source_union(&first["objects"], &second["objects"])?;
            let faceup = node!({"Object":{"event":"TurnsFaceUp","objects":objects}});
            return Some(node!({"AnyOf":[entrant, faceup]}));
        }
    }
    None
}

fn first_counters_on_source(value: &mut Value) {
    let events = &mut value["args"]["event"];
    let first = &events["FirstEachTurn"];
    let batch = &first["Batch"];
    let counters = &batch["event"]["Counters"];
    if batch["per"] == "Subject"
        && batch["count"].is_null()
        && batch["including"].is_null()
        && counters["change"] == "Put"
        && counters["objects"] == node!({"kind":"SameObject","args":{"kind":"Source"}})
    {
        let event = events["FirstEachTurn"].take();
        *events = node!({"FirstForObjectEachTurn":event});
    }
}

pub(super) fn normalize_occurrence(value: &mut Value) {
    first_counters_on_source(value);
    if let Some(event) = disjoint_event_union(value)
        && matches!(event_independent(value), Ok(true))
    {
        value["args"]["event"] = event;
        return;
    }
    let event = &value["args"]["event"];
    let batch = &event["Batch"];
    if once_per_turn(value)
        && event.as_object().is_some_and(|fields| fields.len() == 1)
        && batch.as_object().is_some_and(|fields| fields.len() == 4)
        && batch["per"] == "Whole"
        && batch.get("count").is_some_and(Value::is_null)
        && batch.get("including").is_some_and(Value::is_null)
        && entry_or_death(&batch["event"])
        && matches!(event_independent(value), Ok(true))
    {
        let event = value["args"]["event"]["Batch"]["event"].take();
        value["args"]["event"] = event;
    }
}

/// These groups have one member per matching object, so their reported
/// magnitude is the population size. Damage and per-subject amounts can name
/// another quantity and are left alone.
pub(super) fn amount_is_group_size(event: &Value) -> bool {
    let batch = &event["Batch"];
    let event = &batch["event"];
    batch["per"] == "Whole"
        && (event.get("Attack").is_some()
            || event["Player"]["event"] == "EntersUnderControl"
            || event["ZoneChange"]["to"] == "Battlefield")
}

/// Each member of an attack batch is a declared, matching attacker. A batch
/// exists when at least one attacker matches (CR 508.3a, 508.3c and 508.3d).
pub(super) fn attack_minimum(value: &mut Value) {
    let batch = &mut value["Batch"];
    if batch["per"] == "Whole"
        && batch["event"].get("Attack").is_some()
        && batch["count"] == node!(["GreaterOrEqual", {"kind":"Constant","args":1}])
    {
        batch["count"] = Value::Null;
    }
}

// Matching rules may spell a redundant cardinality or explicit capped group.
// Build these inverse forms alongside the canonical one, then verify the text.
#[derive(Clone, Copy)]
enum WrittenEvent {
    AttackMinimum,
    CappedGroup,
    GroupAmount,
}

fn implicit_attack(value: &Value) -> bool {
    let batch = &value["Batch"];
    batch["per"] == "Whole"
        && batch["event"].get("Attack").is_some()
        && batch.get("count").is_some_and(Value::is_null)
}

fn group_size(value: &Value) -> bool {
    value["kind"] == "CountObjects"
        && value["args"]["kind"] == "EventGroup"
        && value["args"]
            .as_object()
            .is_some_and(|fields| fields.len() == 1)
        && value.as_object().is_some_and(|fields| fields.len() == 2)
}

fn group_scope(value: &Value, ty: &crate::ir_schema::Ty) -> Option<bool> {
    match ty {
        crate::ir_schema::Ty::Named(name) if name == "Ability" => {
            Some(amount_is_group_size(&value["args"]["event"]))
        }
        crate::ir_schema::Ty::Named(name) if name == "Operation" => match value["kind"].as_str()? {
            "CreateTrigger" => Some(amount_is_group_size(&value["args"]["event"])),
            "CreateDelayedTrigger" | "CreateReplacement" | "ReflexiveTrigger" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn has_written_form(value: &Value, limit: &mut usize, depth: usize) -> bool {
    if *limit == 0 || depth > 128 {
        return false;
    }
    *limit -= 1;
    match value {
        Value::Object(fields) => {
            implicit_attack(value)
                || limited_single_event(value)
                || group_size(value)
                || fields
                    .values()
                    .any(|child| has_written_form(child, limit, depth + 1))
        }
        Value::Array(items) => items
            .iter()
            .any(|child| has_written_form(child, limit, depth + 1)),
        _ => false,
    }
}

#[derive(Default)]
struct WrittenEvents {
    sites: Vec<(String, WrittenEvent)>,
    group_scopes: Vec<bool>,
}
impl super::walk::Visit for WrittenEvents {
    fn enter(&mut self, value: &Value, ty: &crate::ir_schema::Ty) {
        if let Some(group) = group_scope(value, ty) {
            self.group_scopes.push(group);
        }
    }

    fn leave(
        &mut self,
        value: &mut Value,
        ty: &crate::ir_schema::Ty,
        _: bool,
        path: &str,
        _: &mut super::walk::Walker<'_>,
    ) -> Result<(), String> {
        if group_scope(value, ty).is_some() {
            self.group_scopes.pop();
        }
        if self.sites.len() == 5 {
            return Ok(());
        }
        if matches!(ty, crate::ir_schema::Ty::Named(name) if name == "EventSpec")
            && implicit_attack(value)
        {
            self.sites.push((path.into(), WrittenEvent::AttackMinimum));
        }
        if matches!(ty, crate::ir_schema::Ty::Named(name) if name == "Ability")
            && limited_single_event(value)
            && matches!(event_independent(value), Ok(true))
        {
            self.sites
                .push((format!("{path}/args/event"), WrittenEvent::CappedGroup));
        }
        if self.sites.len() < 5
            && matches!(ty,crate::ir_schema::Ty::Named(name) if name == "Expr")
            && self.group_scopes.last() == Some(&true)
            && group_size(value)
            && !path.contains("/event/")
        {
            self.sites.push((path.into(), WrittenEvent::GroupAmount));
        }
        Ok(())
    }
}

pub fn print_views(ability: &Value) -> Result<Vec<Value>, String> {
    if !has_written_form(ability, &mut 131_072, 0) {
        return Ok(Vec::new());
    }
    let mut view = ability.clone();
    let mut sites = WrittenEvents::default();
    super::walk::Walker::new(super::schema()?).walk(
        &mut view,
        &crate::ir_schema::Ty::Named("Ability".into()),
        false,
        "",
        0,
        &mut sites,
    )?;
    if sites.sites.is_empty() {
        return Ok(Vec::new());
    }
    let all = (1 << sites.sites.len()) - 1;
    std::iter::once(all).chain(1..all).map(|mask| {
        let mut variant = view.clone();
        // The typed walker visits children first, so wrapping a parent keeps
        // every previously restored child attached to the same event.
        for (at, (path, form)) in sites.sites.iter().enumerate() {
            if mask & (1 << at) == 0 {
                continue;
            }
            let event = variant.pointer_mut(path).ok_or("event print view lost its path")?;
            match form {
                WrittenEvent::AttackMinimum => {
                    event["Batch"]["count"] = node!(["GreaterOrEqual", {"kind":"Constant","args":1}]);
                }
                WrittenEvent::GroupAmount => {
                    *event = node!({"kind":"EventAmount"});
                }
                WrittenEvent::CappedGroup => {
                    *event = node!({"Batch":{"event":event.take(),"per":"Whole","count":null,"including":null}});
                }
            }
        }
        Ok(variant)
    }).collect()
}
