//! The group an earlier instruction acted on, which "they" or "those creatures" names.
//!
//! "Creatures you control get +2/+0 until end of turn. Untap those creatures." The words name
//! the group by its role, so a clause that uses them reads after any clause that settles a
//! group. This speaks only where no target, token batch or event supplies one, and only for
//! the nearest instruction that could: any other action between them takes the focus.
//!
//! "Put those cards onto the battlefield and the rest on the bottom of your library. Sacrifice
//! those lands ...": cards put away in a library are no permanents, so nothing of that step is
//! what "those lands" names, and the step before it is asked.
//!
//! A tap or an untap settles no group. Its result holds the permanents that changed, and
//! "those creatures" also means the ones that were tapped already. So a clause that taps a
//! group notes it first, and its follow-up asks for the noted group by `@noted_group`.
use super::{Step, card_receipt::at, movement, symbol_name, transitions::population_path};
use crate::model::ir::ObjectKind;
use crate::model::value::{Value, from_value, node};

/// The value a later step still has to check, without the symbol that asks for the check.
fn unchecked(value: &Value) -> &Value {
    match symbol_name(value) {
        Some("distributive_pump_subject" | "implicit_control_change") => &value["args"][0],
        _ => value,
    }
}

/// How a later instruction names the group, when the operation's own result records it.
fn settled(operation: &Value, objects: &Value, result: u64) -> Option<Value> {
    let found = objects["kind"] == "Matching" && objects["args"]["objects"]["kind"] == "Observed";
    if objects["kind"] != "Zone" && !found || listed(&objects["args"]["filter"]) {
        return None;
    }
    match operation["kind"].as_str()? {
        "CreateContinuousEffect" if objects["args"]["scope"]["Shared"] == "Battlefield" => {
            Some(node!({"kind": "Affected", "args": result}))
        }
        "Move" if movement::zone(&operation["args"]["destination"]) == Some("Battlefield") => {
            Some(node!({"kind": "Transition", "args": {"result": result, "phase": "After"}}))
        }
        _ => None,
    }
}

/// Whether a step only puts cards away in a library.
fn puts_away(operation: &Value) -> bool {
    matches!(
        operation["kind"].as_str(),
        Some("ReorderLibrary" | "Shuffle")
    )
}

/// "Until you reveal a land card" finds one card, which no plural names.
fn found_one(instructions: &[Value], objects: &Value) -> bool {
    let from = &objects["args"]["objects"];
    from["kind"] == "Observed"
        && instructions.iter().any(|instruction| {
            let args = &instruction["args"];
            args["operation"]["kind"] == "RevealUntil"
                && args["result"] == from["args"]
                && args["operation"]["args"]["count"] == node!({"kind": "Constant", "args": 1})
        })
}

/// "It and target creature" lists its objects, and a later plural names that same list.
fn listed(filter: &Value) -> bool {
    match filter["kind"].as_str() {
        Some("SameObject") => true,
        Some("AnyOf" | "AllOf") => filter["args"]
            .as_array()
            .is_some_and(|parts| parts.iter().any(listed)),
        _ => false,
    }
}

/// The noun must follow from what the population's own words say.
fn proves(objects: &Value, kind: &ObjectKind, noun: &Value) -> bool {
    let filter = &objects["args"]["filter"];
    // Each of these is on the battlefield by now, whatever it was called before.
    matches!(kind, ObjectKind::Any | ObjectKind::Permanent)
        && (noun["kind"] == "Any"
            || filter == noun
            || filter["kind"] == "AllOf"
                && filter["args"]
                    .as_array()
                    .is_some_and(|parts| parts.contains(noun)))
}

/// Resolve `@group_reference(kind, noun)` at `path` from the instructions before it.
pub(super) fn group(root: &Value, path: &[Step], kind: &Value, noun: &Value) -> Option<Value> {
    let kind: ObjectKind = from_value(kind).ok()?;
    // Inside another ability, "they" cannot reach out to this one's instructions.
    let inner = path.iter().rposition(
        |step| matches!(step, Step::Key(key) if matches!(key.as_str(), "ability" | "event")),
    );
    // The result a nearer action named, whose own words still have to prove the noun.
    let mut named = None;
    for depth in (inner.map_or(0, |at| at + 1)..path.len()).rev() {
        let (Step::Index(index), Some(Step::Key(key))) =
            (&path[depth], depth.checked_sub(1).map(|above| &path[above]))
        else {
            continue;
        };
        if key != "instructions" {
            continue;
        }
        let instructions = at(root, &path[..depth])?.as_array()?;
        for instruction in instructions.get(..*index)?.iter().rev() {
            let result = instruction["args"]["result"].as_u64();
            if named.is_some() && result != named {
                continue;
            }
            if instruction["kind"] != "Effect" {
                return None;
            }
            let operation = unchecked(&instruction["args"]["operation"]);
            if kind == ObjectKind::Permanent && puts_away(operation) {
                continue;
            }
            let objects = unchecked(at(operation, &population_path(operation)?)?);
            if found_one(instructions, objects) {
                return None;
            }
            if named.is_none() && operation["kind"] != "Move" && objects["kind"] == "Affected" {
                named = Some(objects["args"].as_u64()?);
                continue;
            }
            return settled(operation, objects, result?).filter(|_| proves(objects, &kind, noun));
        }
    }
    None
}

/// Resolve `@noted_group(kind, noun)` at `path`: the group that the same program noted and
/// then acted on in the instruction just before.
pub(super) fn noted(root: &Value, path: &[Step], kind: &Value, noun: &Value) -> Option<Value> {
    let kind: ObjectKind = from_value(kind).ok()?;
    let depth = path.windows(2).rposition(
        |steps| matches!(steps, [Step::Key(key), Step::Index(_)] if key == "instructions"),
    )?;
    let instructions = at(root, &path[..=depth])?.as_array()?;
    let Step::Index(index) = path[depth + 1] else {
        return None;
    };
    let [.., note, action] = instructions.get(..index)? else {
        return None;
    };
    let result = note["args"]["result"].as_u64()?;
    let operation = unchecked(&action["args"]["operation"]);
    let group = node!({"kind": "Selected", "args": result});
    let objects = unchecked(at(
        &note["args"]["operation"],
        &[Step::Key("args".into()), Step::Key("objects".into())],
    )?);
    (note["args"]["operation"]["kind"] == "NoteObjects"
        && *at(operation, &population_path(operation)?)? == group
        && proves(objects, &kind, noun))
    .then_some(group)
}
