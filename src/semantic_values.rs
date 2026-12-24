//! Shared semantic operations over parse-local handles and owned values.
use crate::model::value::Value;
use smallvec::SmallVec;
use std::borrow::Cow;

pub(crate) trait SemanticValues {
    type Item: Clone;
    type Error;

    fn field<'a>(&'a self, item: &'a Self::Item, key: &str) -> Option<&'a Self::Item>;
    fn path<'a>(&'a self, item: &'a Self::Item, path: &[&str]) -> Option<&'a Self::Item> {
        path.iter()
            .try_fold(item, |item, field| self.field(item, field))
    }
    fn tag<'a>(&'a self, item: &'a Self::Item, field: &str) -> Option<&'a str> {
        self.str(self.field(item, field)?)
    }
    fn fields<'a>(
        &'a self,
        item: &'a Self::Item,
    ) -> Option<impl Iterator<Item = (&'a str, &'a Self::Item)> + 'a>;
    fn items<'a>(&'a self, item: &'a Self::Item) -> Option<&'a [Self::Item]>;
    fn take_field(&self, item: Self::Item, key: &str) -> Option<Self::Item>;
    fn take_items(&self, item: Self::Item) -> Option<impl Iterator<Item = Self::Item> + '_>;
    fn boolean(&self, item: &Self::Item) -> Option<bool>;
    fn unsigned(&self, item: &Self::Item) -> Option<u64>;
    fn str<'a>(&'a self, item: &'a Self::Item) -> Option<&'a str>;
    fn equal(&self, a: &Self::Item, b: &Self::Item) -> bool;
    fn owned<'a>(&self, item: &'a Self::Item) -> Cow<'a, Value>;
    fn null(&self) -> Self::Item;
    fn flag(&mut self, flag: bool) -> Result<Self::Item, Self::Error>;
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
    fn set_field(
        &mut self,
        object: &Self::Item,
        field: &str,
        value: Self::Item,
    ) -> Result<Self::Item, Self::Error>;
    fn replace_at(
        &mut self,
        object: &Self::Item,
        path: &[&str],
        value: Self::Item,
    ) -> Result<Self::Item, Self::Error> {
        let Some((field, suffix)) = path.split_first() else {
            return Ok(value);
        };
        let value = if suffix.is_empty() {
            value
        } else {
            let child = self
                .field(object, field)
                .cloned()
                .ok_or_else(|| Self::refused("semantic field is missing"))?;
            self.replace_at(&child, suffix, value)?
        };
        self.set_field(object, field, value)
    }
    fn children_edit(
        &mut self,
        item: &Self::Item,
        edit: impl FnMut(&mut Self, &Self::Item, bool) -> Result<Option<Self::Item>, Self::Error>,
    ) -> Result<Option<Self::Item>, Self::Error>;
    fn fits_bytes(&self, item: &Self::Item, limit: usize) -> bool;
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

    fn unsigned(&self, item: &Value) -> Option<u64> {
        item.as_u64()
    }

    fn boolean(&self, item: &Value) -> Option<bool> {
        item.as_bool()
    }

    fn str<'a>(&'a self, item: &'a Value) -> Option<&'a str> {
        item.as_str()
    }

    fn equal(&self, a: &Value, b: &Value) -> bool {
        a == b
    }

    fn owned<'a>(&self, item: &'a Value) -> Cow<'a, Value> {
        Cow::Borrowed(item)
    }

    fn null(&self) -> Value {
        Value::Null
    }

    fn flag(&mut self, flag: bool) -> Result<Value, String> {
        Ok(Value::Bool(flag))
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

    fn set_field(&mut self, object: &Value, field: &str, value: Value) -> Result<Value, String> {
        let mut object = object.clone();
        object
            .as_object_mut()
            .ok_or("expected semantic record")?
            .insert(field.to_owned(), value);
        Ok(object)
    }

    fn children_edit(
        &mut self,
        item: &Value,
        mut edit: impl FnMut(&mut Self, &Value, bool) -> Result<Option<Value>, String>,
    ) -> Result<Option<Value>, String> {
        let mut updated = None;
        match item {
            Value::Object(fields) => {
                for (key, child) in fields {
                    if let Some(next) = edit(self, child, true)? {
                        updated.get_or_insert_with(|| item.clone())[key] = next;
                    }
                }
            }
            Value::Array(items) => {
                for (index, child) in items.iter().enumerate() {
                    if let Some(next) = edit(self, child, false)? {
                        updated.get_or_insert_with(|| item.clone())[index] = next;
                    }
                }
            }
            _ => {}
        }
        Ok(updated)
    }

    fn fits_bytes(&self, item: &Value, limit: usize) -> bool {
        crate::functions::optional_scope::json_size_upper_bound(item, limit) <= limit
            || item.encoded_len() <= limit
    }

    fn refused(message: &'static str) -> String {
        message.into()
    }
}

pub(crate) fn tagged<S: SemanticValues>(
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

pub(crate) fn agrees<S: SemanticValues>(values: &S, left: &S::Item, right: &S::Item) -> bool {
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
    at: usize,
) -> Result<Option<S::Item>, S::Error> {
    if name == "and" {
        return conjunction(values, std::mem::take(args)).map(Some);
    }
    if name == "or" {
        return crate::functions::filter_union::join(values, std::mem::take(args)).map(Some);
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
        ("times", [factor, count]) => {
            if values.tag(factor, "kind") == Some("Constant")
                && values
                    .field(factor, "args")
                    .and_then(|n| values.unsigned(n))
                    == Some(1)
            {
                count.clone()
            } else {
                let args = values.list([factor.clone(), count.clone()])?;
                tagged(values, "Multiply", Some(args))?
            }
        }
        ("length", [items]) => {
            let Some(len) = values.items(items).map(<[_]>::len) else {
                return Ok(None);
            };
            let value = values.number(len as i64)?;
            tagged(values, "Constant", Some(value))?
        }
        ("token_abilities" | "token_abilities_append", [base, abilities]) => {
            token_abilities(values, name == "token_abilities_append", base, abilities)?
        }
        ("apply", [subject, body]) => {
            apply_subject(values, subject, body)?.unwrap_or_else(|| body.clone())
        }
        ("then_sequence" | "optional_then", [head, tail]) => {
            crate::functions::optional_scope::then_sequence_values(
                values,
                head,
                tail,
                name == "optional_then",
            )?
        }
        ("saga_final_chapter", [chapters, number]) => {
            crate::functions::saga_chapters::agree(values, chapters, number)?
        }
        ("class_levels", [rows]) => crate::functions::class_levels::lower(values, rows)?,
        ("noun_conjunction", [filters]) => {
            let kind = values.text("AnyOf")?;
            let symbol = values.text(name)?;
            let at = values.number(at as i64)?;
            values.object([
                ("kind", kind),
                ("args", filters.clone()),
                ("$sym", symbol),
                ("at", at),
            ])?
        }
        ("either_event", [left, right]) => crate::functions::either_event(values, left, right)?,
        ("keyword_abilities" | "keyword_changes", [keywords]) => {
            let wrapper = if name == "keyword_abilities" {
                "Keyword"
            } else {
                "GrantKeyword"
            };
            crate::functions::keyword_list(values, keywords, wrapper)?
        }
        ("zone_card_members", [objects]) => crate::functions::zone_card_operand(values, objects)?,
        ("in_filter", [operand]) => crate::bind::filter_operand(values, operand)?,
        ("implicit_card_set", [objects]) => {
            crate::bind::exile_followups::lexical_operand(values, objects, at)?
        }
        ("arrival_changes", [operation, changes]) => {
            crate::functions::arrival::changes(values, operation, changes)?
        }
        ("retain_animation_types", [changes]) => {
            crate::functions::retain_animation_types(values, changes)?
        }
        ("retain_animation", [operation]) => crate::functions::retain_animation(values, operation)?,
        ("entering_controller", [ability]) => crate::functions::entering::bind(values, ability)?,
        ("implicit_return_grant" | "return_grant", [operation]) => {
            crate::bind::return_grants::annotate(
                values,
                operation,
                at,
                name == "implicit_return_grant",
            )?
        }
        _ if crate::functions::ability_labels::is_symbol(name) => {
            crate::functions::ability_labels::fill(values, name, args.as_ref())?
        }
        _ => return Ok(None),
    }))
}

fn apply_subject<S: SemanticValues>(
    values: &mut S,
    subject: &S::Item,
    body: &S::Item,
) -> Result<Option<S::Item>, S::Error> {
    values.children_edit(body, |values, child, record_field| {
        if record_field
            && values
                .field(child, "$sym")
                .and_then(|name| values.str(name))
                == Some("subject")
        {
            Ok(Some(subject.clone()))
        } else {
            apply_subject(values, subject, child)
        }
    })
}

pub(crate) fn token_abilities<S: SemanticValues>(
    values: &mut S,
    append: bool,
    base: &S::Item,
    added: &S::Item,
) -> Result<S::Item, S::Error> {
    let defined = values
        .field(base, "Defined")
        .cloned()
        .ok_or_else(|| S::refused("intrinsic abilities need a defined token recipe"))?;
    let intrinsic = values
        .field(&defined, "abilities")
        .and_then(|list| values.items(list))
        .ok_or_else(|| S::refused("token abilities must be a list"))?;
    let suffix = values
        .items(added)
        .ok_or_else(|| S::refused("added abilities must be a list"))?;
    let abilities = if append {
        if intrinsic.len().saturating_add(suffix.len()) > 16 {
            return Err(S::refused("too many token abilities"));
        }
        let combined: SmallVec<[S::Item; 8]> = intrinsic.iter().chain(suffix).cloned().collect();
        values.list(combined)?
    } else if intrinsic.is_empty() {
        added.clone()
    } else {
        return Err(S::refused("intrinsic abilities need an empty base"));
    };
    let defined = values.set_field(&defined, "abilities", abilities)?;
    values.set_field(base, "Defined", defined)
}
