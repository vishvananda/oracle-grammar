//! "Reveals cards from the top of their library until they reveal two land cards. That player
//! puts those land cards onto the battlefield, then shuffles." One sentence says what ends the
//! reveal, what then happens to the cards it found, and who does it all. These functions fill
//! each part in from the others, so that each is written once.
use super::damage_echo::nouns;
use crate::model::ir_schema::{Schema, Ty};
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern, Syntax, elaborate};
use crate::semantic_values::{OwnedValues, agrees};

/// `@reveal_until(who, stop)`: `who` reveals from their own library until `stop`.
const REVEAL: &str = "reveal_until";
/// `@found_again(stop, words)`: what ended the reveal, where `words` can name it again. Words
/// with a count of zero say for themselves which of the revealed cards they mean, as "all
/// creature cards revealed this way" does.
const FOUND: &str = "found_again";
/// `@done_by(who, part)`: `part`, with `who` for its `@subject`.
const DONE: &str = "done_by";

pub(crate) fn is_symbol(name: &str) -> bool {
    matches!(name, REVEAL | FOUND | DONE)
}

pub(crate) fn checked_call(
    name: &str,
    args: &[Syntax],
    ty: &Ty,
    schema: &Schema,
) -> Result<Pattern, String> {
    let named = |name: &str| Ty::Named(name.into());
    let [first, second] = args else {
        return Err(format!("@{name} needs two operands"));
    };
    let (types, makes) = match name {
        REVEAL => (("PlayerRef", "ExileLibraryStop"), *ty == named("Operation")),
        FOUND => (
            ("ExileLibraryStop", "ExileLibraryStop"),
            *ty == named("ObjectFilter"),
        ),
        _ => {
            let part = elaborate(second, ty, schema)?;
            let who = elaborate(first, &named("PlayerRef"), schema)?;
            return Ok(Pattern::Symbol(name.into(), vec![who, part]));
        }
    };
    if !makes {
        return Err(format!("@{name} is used as another type"));
    }
    Ok(Pattern::Symbol(
        name.into(),
        vec![
            elaborate(first, &named(types.0), schema)?,
            elaborate(second, &named(types.1), schema)?,
        ],
    ))
}

/// `at` is where the whole sentence starts: a part counts earlier results from there, however
/// far into the sentence it stands itself.
pub(crate) fn build(name: &str, first: &Value, second: &Value, at: usize) -> Result<Value, String> {
    match name {
        REVEAL => Ok(placed(&reveal(first, second), at)),
        FOUND => {
            if second["Matching"]["count"] == number(0) {
                return Ok(second["Matching"]["filter"].clone());
            }
            // Two mentions of one object differ in where they stand.
            let said = |words: &Value| agrees(&OwnedValues, words, second);
            if again(first).iter().any(said) {
                return Ok(first["Matching"]["filter"].clone());
            }
            Err("the cards named again are not the ones that end the reveal".into())
        }
        _ => Ok(placed(&swapped(second, &subject(), first), at)),
    }
}

pub(crate) fn unify<'p, 'v>(
    name: &str,
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [first, second] = args else {
        return Vec::new();
    };
    match name {
        REVEAL if value["kind"] == "RevealUntil" && value["args"]["at_most"] == Value::Null => {
            let stop = node!({"Matching": {
                "filter": value["args"]["filter"], "count": value["args"]["count"]
            }});
            first
                .unify(&value["args"]["library"], bindings)
                .iter()
                .flat_map(|bound| second.unify_made(&stop, bound))
                .collect()
        }
        FOUND => {
            let Some(stop) = known(first, &bindings) else {
                return Vec::new();
            };
            let mut words = vec![node!({"Matching": {"filter": value, "count": number(0)}})];
            if stop["Matching"]["filter"] == *value {
                words.extend(again(&stop));
            }
            words
                .iter()
                .flat_map(|words| second.unify_made(words, &bindings))
                .collect()
        }
        DONE => {
            let Some(who) = known(first, &bindings) else {
                return Vec::new();
            };
            second.unify_made(&swapped(value, &who, &subject()), &bindings)
        }
        _ => Vec::new(),
    }
}

fn number(count: u64) -> Value {
    node!({"kind": "Constant", "args": count})
}

fn subject() -> Value {
    node!({"$sym": "subject", "args": [], "at": 0})
}

fn reveal(who: &Value, stop: &Value) -> Value {
    node!({"kind": "RevealUntil", "args": {
        "library": who, "filter": stop["Matching"]["filter"], "count": stop["Matching"]["count"],
        "at_most": Value::Null
    }})
}

/// What an operand stands for: itself, or what its capture already holds.
fn known(operand: &Pattern, bindings: &Bindings<'_, '_>) -> Option<Value> {
    match operand {
        Pattern::Value(value) => Some(value.clone()),
        Pattern::Hole(name, _) => bindings.get(name).cloned(),
        Pattern::Object(fields) => fields
            .iter()
            .map(|(name, field)| Some((name.clone(), known(field, bindings)?)))
            .collect::<Option<_>>()
            .map(Value::Object),
        _ => None,
    }
}

/// The ways to name what ended a reveal: "that card" or "those cards", and either with the
/// words of the stop or one of them. A single card is never "those", nor several "that".
fn again(stop: &Value) -> Vec<Value> {
    let one = stop["Matching"]["count"] == number(1);
    let count = number(if one { 1 } else { 2 });
    let filter = &stop["Matching"]["filter"];
    let mut words = nouns(filter);
    if !words.contains(filter) {
        words.push(filter.clone());
    }
    words
        .into_iter()
        .map(|filter| node!({"Matching": {"filter": filter, "count": count}}))
        .collect()
}

/// `value` with the symbols that count back to an earlier result standing at `at`.
fn placed(value: &Value, at: usize) -> Value {
    match value {
        Value::Object(fields) => {
            let counts = fields
                .get("$sym")
                .and_then(Value::as_str)
                .is_some_and(|name| matches!(name, "marked" | "back" | "that_many"));
            Value::Object(
                fields
                    .iter()
                    .map(|(name, field)| match name.as_str() {
                        "at" if counts => (name.clone(), node!(at)),
                        _ => (name.clone(), placed(field, at)),
                    })
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(|item| placed(item, at)).collect()),
        other => other.clone(),
    }
}

/// `value` with `new` wherever a field holds `old`.
fn swapped(value: &Value, old: &Value, new: &Value) -> Value {
    if agrees(&OwnedValues, value, old) {
        return new.clone();
    }
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(name, field)| (name.clone(), swapped(field, old, new)))
                .collect(),
        ),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| swapped(item, old, new)).collect())
        }
        other => other.clone(),
    }
}
