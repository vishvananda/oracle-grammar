//! Names introduced by syntax such as a token recipe are literal text.
use crate::model::ir_schema::{Schema, Ty};
use crate::model::value::Value;
use crate::pattern::{Bindings, Pattern, Syntax, elaborate};

const MAX_WORDS: usize = 16;

pub(crate) fn checked_call(
    symbol: &str,
    args: &[Syntax],
    ty: &Ty,
    schema: &Schema,
) -> Result<Pattern, String> {
    let [parts] = args else {
        return Err("@introduced_name needs one list of words".into());
    };
    let text = Ty::Named("String".into());
    if *ty != text {
        return Err("@introduced_name produces String".into());
    }
    Ok(Pattern::Symbol(
        symbol.into(),
        vec![elaborate(parts, &Ty::Vec(Box::new(text)), schema)?],
    ))
}

pub(crate) fn compose(symbol: &str, parts: &Value) -> Result<Value, String> {
    let words = parts.as_array().ok_or("a name needs a list of words")?;
    if !(1..=MAX_WORDS).contains(&words.len()) {
        return Err("introduced name word limit".into());
    }
    let mut words = words
        .iter()
        .map(Value::as_str)
        .collect::<Option<Vec<_>>>()
        .ok_or("introduced name word is not text")?;
    if symbol != "introduced_name" {
        let last = words.last_mut().ok_or("empty possessive name")?;
        *last = last
            .strip_suffix("'s")
            .ok_or("expected a possessive token name")?;
    }
    let name = words.join(" ");
    if symbol == "introduced_folded_possessive" {
        let mut chars = name.chars();
        let head = chars
            .next()
            .filter(|c| c.is_lowercase())
            .ok_or("expected a folded initial in the token name")?;
        return Ok(Value::from(
            head.to_uppercase().chain(chars).collect::<String>(),
        ));
    }
    Ok(Value::from(name))
}

pub(crate) fn unify<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
    symbol: &str,
) -> Vec<Bindings<'p, 'v>> {
    let ([parts], Some(name)) = (args, value.as_str()) else {
        return Vec::new();
    };
    let folded;
    let name = if symbol == "introduced_folded_possessive" {
        folded = crate::tokens::lower_first(name);
        folded.as_str()
    } else {
        name
    };
    let mut words: Vec<_> = name
        .split(' ')
        .take(MAX_WORDS + 1)
        .map(Value::from)
        .collect();
    if !(1..=MAX_WORDS).contains(&words.len()) || words.iter().any(|word| word.as_str() == Some(""))
    {
        return Vec::new();
    }
    if symbol != "introduced_name" {
        let last = words.last_mut().expect("nonempty bounded name");
        *last = Value::from(format!("{}'s", last.as_str().unwrap_or_default()));
    }
    parts.unify_made(&Value::Array(words), &bindings)
}
