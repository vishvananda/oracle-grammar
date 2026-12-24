//! "It deals double that damage to that player instead": the words that name the recipient a
//! second time must fit what the damage would be dealt to. "To a creature an opponent
//! controls ... to that player" would deal it to someone else, so it is not read.
use crate::model::ir_schema::{Schema, Ty};
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern, Syntax, elaborate};
use crate::semantic_values::{OwnedValues, agrees};

pub(crate) const NAME: &str = "echoed";

/// `@echoed(event, echo)` is the event, where `echo` can name its recipients again.
pub(crate) fn checked_call(args: &[Syntax], ty: &Ty, schema: &Schema) -> Result<Pattern, String> {
    let [event, echo] = args else {
        return Err("@echoed needs an event and its recipients' second name".into());
    };
    if *ty != Ty::Named("ReplacementEvent".into()) {
        return Err("@echoed produces a ReplacementEvent".into());
    }
    Ok(Pattern::Symbol(
        NAME.into(),
        vec![
            elaborate(event, ty, schema)?,
            elaborate(echo, &Ty::Named("DamageRecipients".into()), schema)?,
        ],
    ))
}

pub(crate) fn build(event: &Value, echo: &Value) -> Result<Value, String> {
    // Two mentions of one object differ in where they stand.
    let names = |other: &Value| agrees(&OwnedValues, other, echo);
    if echoes(event).iter().any(names) {
        return Ok(event.clone());
    }
    Err("the change names a recipient the damage would not be dealt to".into())
}

pub(crate) fn unify<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [event, echo] = args else {
        return Vec::new();
    };
    echoes(value)
        .iter()
        .flat_map(|named| echo.unify_made(named, &bindings))
        .flat_map(|bound| event.unify(value, bound))
        .collect()
}

/// What can name this event's recipients again, as recipients: the same words for one object
/// or for you, "that player", or "that" with a noun the event used or "permanent".
fn echoes(event: &Value) -> Vec<Value> {
    if let Some(cases) = event["Either"].as_array() {
        let mut shared = cases.first().map(echoes).unwrap_or_default();
        shared.retain(|echo| cases.iter().skip(1).all(|case| echoes(case).contains(echo)));
        return shared;
    }
    if let Some(inner) = event["Measured"].get("event") {
        return echoes(inner);
    }
    let recipients = &event["Damage"]["recipients"];
    if let Some(objects) = recipients.get("Objects") {
        if objects["kind"] == "SameObject" {
            return vec![recipients.clone()];
        }
        return nouns(objects)
            .into_iter()
            .map(|noun| node!({"Objects": noun}))
            .collect();
    }
    if let Some(players) = recipients.get("Players") {
        let you = players["kind"] == "One" && players["args"]["kind"] == "AbilityController";
        return vec![if you {
            recipients.clone()
        } else {
            node!({"Players": {"kind": "All"}})
        }];
    }
    let either =
        |noun: Value| node!({"ObjectsAndPlayers": {"objects": noun, "players": {"kind": "All"}}});
    match recipients.get("ObjectsAndPlayers") {
        Some(both) => nouns(&both["objects"]).into_iter().map(either).collect(),
        None if recipients == "Any" => vec![either(node!({"kind": "Any"}))],
        None => Vec::new(),
    }
}

/// The nouns an object filter states, each as a filter of its own, and "permanent", which is
/// true of them all.
pub(super) fn nouns(filter: &Value) -> Vec<Value> {
    let parts = match filter["kind"].as_str() {
        Some("AllOf") => filter["args"].as_array().map(Vec::as_slice),
        _ => Some(std::slice::from_ref(filter)),
    };
    let mut found: Vec<Value> = parts
        .unwrap_or_default()
        .iter()
        .filter(|part| matches!(part["kind"].as_str(), Some("CardType" | "Subtype")))
        .cloned()
        .collect();
    found.push(node!({"kind": "Any"}));
    found
}
