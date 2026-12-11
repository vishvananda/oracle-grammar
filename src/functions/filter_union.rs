//! A binary union of current filters, with every nonempty inverse partition.
use crate::model::value::Value;
use crate::pattern::{Bindings, Pattern};
use crate::semantic_values::{OwnedValues, SemanticValues, tagged};
use smallvec::SmallVec;

pub(crate) fn join<S: SemanticValues>(
    values: &mut S,
    parts: impl IntoIterator<Item = S::Item>,
) -> Result<S::Item, S::Error> {
    let mut items = SmallVec::<[S::Item; 4]>::new();
    for part in parts {
        super::value_bounds(values, &part)?;
        if values.tag(&part, "kind") == Some("AnyOf") {
            let Some(inner) = values
                .field(&part, "args")
                .and_then(|args| values.items(args))
            else {
                return Err(S::refused("filter union needs a filter list"));
            };
            items.extend(inner.iter().cloned());
        } else {
            items.push(part);
        }
    }
    let result = if items.len() == 1 {
        items.pop().expect("one union member")
    } else {
        let args = values.list(items)?;
        tagged(values, "AnyOf", Some(args))?
    };
    super::value_bounds(values, &result)?;
    Ok(result)
}

pub(crate) fn unify<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [left, right] = args else {
        return Vec::new();
    };
    if super::branch_bounds(value).is_err()
        || !value.as_object().is_some_and(|v| v.len() == 2)
        || value["kind"] != "AnyOf"
    {
        return Vec::new();
    }
    let Some(items) = value["args"]
        .as_array()
        .filter(|v| (2..=10).contains(&v.len()))
    else {
        return Vec::new();
    };
    let mut solutions = Vec::new();
    for mask in 1..(1usize << items.len()) - 1 {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for (index, item) in items.iter().enumerate() {
            if mask >> index & 1 == 1 {
                a.push(item.clone());
            } else {
                b.push(item.clone());
            }
        }
        let (Ok(a), Ok(b)) = (join(&mut OwnedValues, a), join(&mut OwnedValues, b)) else {
            return Vec::new();
        };
        for found in left.unify_made(&a, &bindings) {
            solutions.extend(right.unify_made(&b, &found));
        }
    }
    solutions
}

// A creature subtype followed by "and/or creatures with <keyword>" names two
// alternatives. The keyword qualifies the second head. Applying it to the
// union would make the written subtype superfluous among legal combatants.
pub(crate) fn blocker_exception(filter: &Value) -> Result<Value, String> {
    if filter["kind"] == "AllOf"
        && let Some([union, keyword]) = filter["args"].as_array().map(Vec::as_slice)
        && union["kind"] == "AnyOf"
        && keyword["kind"] == "HasKeyword"
        && let Some([subtype, creature]) = union["args"].as_array().map(Vec::as_slice)
        && subtype["kind"] == "Subtype"
        && creature["kind"] == "CardType"
        && creature["args"] == "Creature"
    {
        return Err("the keyword qualifies the second blocker population".into());
    }
    Ok(filter.clone())
}
