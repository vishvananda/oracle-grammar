//! "That many plus one +1/+1 counters are put on it instead": the change names the counters,
//! what they go on and who puts them a second time. All of it must fit the event, so the
//! change is read as that event again, in its own words, with a new amount.
use super::damage_echo::nouns;
use crate::model::ir_schema::{Schema, Ty};
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern, Syntax, elaborate};
use crate::semantic_values::{OwnedValues, agrees};

pub(crate) const NAME: &str = "recounted";

/// `@recounted(event, changed)` is the ability that makes `changed`'s change to `event`.
/// With a duration it is the operation that does so for that long.
pub(crate) fn checked_call(args: &[Syntax], ty: &Ty, schema: &Schema) -> Result<Pattern, String> {
    let named = |name: &str| Ty::Named(name.into());
    let types = match args.len() {
        2 if *ty == named("Ability") => vec!["ReplacementEvent", "Ability"],
        3 if *ty == named("Operation") => vec!["ReplacementEvent", "Ability", "Duration"],
        _ => return Err("@recounted needs an event, its change and an effect's duration".into()),
    };
    let args = args.iter().zip(types);
    let args = args.map(|(arg, name)| elaborate(arg, &named(name), schema));
    Ok(Pattern::Symbol(
        NAME.into(),
        args.collect::<Result<_, _>>()?,
    ))
}

pub(crate) fn build(
    event: &Value,
    changed: &Value,
    duration: Option<&Value>,
) -> Result<Value, String> {
    // Two mentions of one object differ in where they stand.
    let again = &changed["args"]["event"];
    if !echoes(event)
        .iter()
        .any(|echo| agrees(&OwnedValues, echo, again))
    {
        return Err("the change names other counters than the event".into());
    }
    let body = &changed["args"]["body"];
    Ok(match duration {
        None => node!({"kind": "Replacement", "args": {
            "active": "Battlefield", "event": event, "body": body
        }}),
        Some(duration) => node!({"kind": "CreateReplacement", "args": {
            "event": event, "limit": "UntilExpired", "duration": duration, "body": body
        }}),
    })
}

pub(crate) fn unify<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let made = &value["args"];
    let (event, changed, duration) = match (args, value["kind"].as_str()) {
        ([event, changed], Some("Replacement")) if made["active"] == "Battlefield" => {
            (event, changed, None)
        }
        ([event, changed, duration], Some("CreateReplacement"))
            if made["limit"] == "UntilExpired" =>
        {
            (event, changed, Some(duration))
        }
        _ => return Vec::new(),
    };
    echoes(&made["event"])
        .into_iter()
        .map(|echo| {
            node!({"kind": "Replacement", "args": {
                "active": "Battlefield", "event": echo, "body": made["body"]
            }})
        })
        .flat_map(|again| changed.unify_made(&again, &bindings))
        .flat_map(|bound| event.unify(&made["event"], bound))
        .flat_map(|bound| match duration {
            Some(duration) => duration.unify(&made["duration"], bound),
            None => vec![bound],
        })
        .collect()
}

/// The ways to say this event again: its own counters, on what it named, put by the same
/// player or, as "are put", by nobody in particular.
fn echoes(event: &Value) -> Vec<Value> {
    if let Some(caused) = event["Caused"].get("event") {
        return echoes(caused);
    }
    let Some(placed) = event.get("Counters") else {
        return Vec::new();
    };
    let objects = &placed["objects"];
    let again = if objects["kind"] == "Not" {
        vec![objects.clone()]
    } else {
        nouns(&objects["args"]["args"]["filter"])
    };
    // "On that permanent or player" is said of a permanent or you as well.
    let players = match &placed["players"] {
        Value::Null => Value::Null,
        you if objects["kind"] == "Not" => you.clone(),
        _ => node!({"kind": "All"}),
    };
    let mut voices = vec![(placed["by"].clone(), placed["effect_only"].clone())];
    let passive = (Value::Null, node!(false));
    if voices[0] != passive {
        voices.push(passive);
    }
    let said = |(by, effect): &(Value, Value), noun: &Value| {
        node!({"Counters": {
            "kind": placed["kind"], "objects": noun, "players": players, "by": by,
            "effect_only": effect
        }})
    };
    let voiced = |voice| again.iter().map(move |noun| said(voice, noun));
    voices.iter().flat_map(voiced).collect()
}
