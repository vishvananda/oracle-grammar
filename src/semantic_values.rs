//! Shared semantic operations over parse-local handles and owned values.
use crate::model::value::Value;
use smallvec::SmallVec;

pub(crate) trait SemanticValues {
    type Item: Clone;
    type Error;

    fn field<'a>(&'a self, item: &'a Self::Item, key: &str) -> Option<&'a Self::Item>;
    fn fields<'a>(
        &'a self,
        item: &'a Self::Item,
    ) -> Option<impl Iterator<Item = (&'a str, &'a Self::Item)> + 'a>;
    fn items<'a>(&'a self, item: &'a Self::Item) -> Option<&'a [Self::Item]>;
    fn take_field(&self, item: Self::Item, key: &str) -> Option<Self::Item>;
    fn take_items(&self, item: Self::Item) -> Option<impl Iterator<Item = Self::Item> + '_>;
    fn str<'a>(&'a self, item: &'a Self::Item) -> Option<&'a str>;
    fn equal(&self, a: &Self::Item, b: &Self::Item) -> bool;
    fn null(&self) -> Self::Item;
    fn number(&mut self, number: i64) -> Result<Self::Item, Self::Error>;
    fn text(&mut self, text: &str) -> Result<Self::Item, Self::Error>;
    fn list(
        &mut self,
        values: impl IntoIterator<Item = Self::Item>,
    ) -> Result<Self::Item, Self::Error>;
    fn object<const N: usize>(
        &mut self,
        fields: [(&str, Self::Item); N],
    ) -> Result<Self::Item, Self::Error>;
    fn refused(message: &'static str) -> Self::Error;
}

pub(crate) struct OwnedValues;

impl SemanticValues for OwnedValues {
    type Item = Value;
    type Error = String;

    fn field<'a>(&'a self, item: &'a Value, key: &str) -> Option<&'a Value> {
        item.get(key)
    }

    fn fields<'a>(
        &'a self,
        item: &'a Value,
    ) -> Option<impl Iterator<Item = (&'a str, &'a Value)> + 'a> {
        Some(
            item.as_object()?
                .iter()
                .map(|(name, value)| (name.as_str(), value)),
        )
    }

    fn items<'a>(&'a self, item: &'a Value) -> Option<&'a [Value]> {
        item.as_array().map(Vec::as_slice)
    }

    fn take_field(&self, item: Value, key: &str) -> Option<Value> {
        match item {
            Value::Object(mut fields) => fields.remove(key),
            _ => None,
        }
    }

    fn take_items(&self, item: Value) -> Option<impl Iterator<Item = Value> + '_> {
        match item {
            Value::Array(items) => Some(items.into_iter()),
            _ => None,
        }
    }

    fn str<'a>(&'a self, item: &'a Value) -> Option<&'a str> {
        item.as_str()
    }

    fn equal(&self, a: &Value, b: &Value) -> bool {
        a == b
    }

    fn null(&self) -> Value {
        Value::Null
    }

    fn number(&mut self, number: i64) -> Result<Value, String> {
        Ok(Value::from(number))
    }

    fn text(&mut self, text: &str) -> Result<Value, String> {
        Ok(Value::from(text))
    }

    fn list(&mut self, values: impl IntoIterator<Item = Value>) -> Result<Value, String> {
        Ok(Value::Array(values.into_iter().collect()))
    }

    fn object<const N: usize>(&mut self, fields: [(&str, Value); N]) -> Result<Value, String> {
        Ok(Value::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        ))
    }

    fn refused(message: &'static str) -> String {
        message.into()
    }
}

fn tagged<S: SemanticValues>(
    values: &mut S,
    kind: &str,
    args: Option<S::Item>,
) -> Result<S::Item, S::Error> {
    let kind = values.text(kind)?;
    if let Some(args) = args {
        values.object([("kind", kind), ("args", args)])
    } else {
        values.object([("kind", kind)])
    }
}

pub(crate) fn conjuncts<S: SemanticValues>(
    values: &S,
    value: S::Item,
    out: &mut impl Extend<S::Item>,
) {
    match values
        .field(&value, "kind")
        .and_then(|kind| values.str(kind))
    {
        Some("Any") => {}
        Some("AllOf") => {
            if let Some(items) = values
                .take_field(value, "args")
                .and_then(|args| values.take_items(args))
            {
                for item in items {
                    conjuncts(values, item, out);
                }
            }
        }
        _ => out.extend(std::iter::once(value)),
    }
}

pub(crate) fn conjunction<S: SemanticValues>(
    values: &mut S,
    parts: impl AsRef<[S::Item]> + IntoIterator<Item = S::Item>,
) -> Result<S::Item, S::Error> {
    if parts
        .as_ref()
        .iter()
        .any(|part| values.field(part, "$sym").is_some() || values.str(part).is_some())
    {
        let items = values.list(parts)?;
        return tagged(values, "AllOf", Some(items));
    }
    let mut items = SmallVec::<[S::Item; 4]>::new();
    for part in parts {
        conjuncts(values, part, &mut items);
    }
    match items.len() {
        0 => tagged(values, "Any", None),
        1 => Ok(items.pop().expect("one conjunct")),
        _ => {
            let items = values.list(items)?;
            tagged(values, "AllOf", Some(items))
        }
    }
}

fn agrees<S: SemanticValues>(values: &S, left: &S::Item, right: &S::Item) -> bool {
    if let (Some(a), Some(b)) = (values.fields(left), values.fields(right)) {
        let positioned =
            values.field(left, "$sym").is_some() && values.field(right, "$sym").is_some();
        let keep = |&(name, _): &(&str, &S::Item)| !positioned || name != "at";
        let mut count = 0;
        for (key, value) in a.filter(keep) {
            if !values
                .field(right, key)
                .is_some_and(|other| agrees(values, value, other))
            {
                return false;
            }
            count += 1;
        }
        return count == b.filter(keep).count();
    }
    if let (Some(a), Some(b)) = (values.items(left), values.items(right)) {
        return a.len() == b.len() && a.iter().zip(b).all(|(a, b)| agrees(values, a, b));
    }
    values.equal(left, right)
}

pub(crate) fn structural_symbol<S: SemanticValues>(
    values: &mut S,
    name: &str,
    args: &mut (impl AsRef<[S::Item]> + IntoIterator<Item = S::Item> + Default),
) -> Result<Option<S::Item>, S::Error> {
    if name == "and" {
        return conjunction(values, std::mem::take(args)).map(Some);
    }
    Ok(Some(match (name, args.as_ref()) {
        ("agree", [first, repeated]) => {
            if !agrees(values, first, repeated) {
                return Err(S::refused(
                    "a repeated operand disagrees with its first mention",
                ));
            }
            first.clone()
        }
        ("subtype_name", [value]) => values
            .field(value, "args")
            .cloned()
            .unwrap_or_else(|| values.null()),
        ("single_player", [players]) => {
            if values
                .field(players, "kind")
                .and_then(|kind| values.str(kind))
                != Some("One")
            {
                return Err(S::refused("one player is required"));
            }
            values
                .field(players, "args")
                .cloned()
                .unwrap_or_else(|| values.null())
        }
        ("unordered", [items]) => {
            if values.items(items).is_none() {
                return Err(S::refused("@unordered requires an array value"));
            }
            items.clone()
        }
        ("gap", [value]) => tagged(values, "Gap", Some(value.clone()))?,
        ("length", [items]) => {
            let Some(len) = values.items(items).map(<[_]>::len) else {
                return Ok(None);
            };
            let value = values.number(len as i64)?;
            tagged(values, "Constant", Some(value))?
        }
        _ => return Ok(None),
    }))
}
