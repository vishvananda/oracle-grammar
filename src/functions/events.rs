//! Event alternatives have no semantic order; their written order is grammar data.
use crate::model::value::Value;
use crate::pattern::{Bindings, Pattern};
use crate::semantic_values::SemanticValues;

pub(crate) fn either_event<S: SemanticValues>(
    values: &mut S,
    left: &S::Item,
    right: &S::Item,
) -> Result<S::Item, S::Error> {
    let events = values.list([left.clone(), right.clone()])?;
    values.object([("AnyOf", events)])
}

/// Two alternatives admit at most two assignments, both retained. This is not
/// a permutation search over arbitrary lists or a first-match event selection.
pub(crate) fn unify_either_event<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [left, right] = args else {
        return Vec::new();
    };
    let Some([first, second]) = value
        .get("AnyOf")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
    else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for bound in left.unify(first, bindings.clone()) {
        found.extend(right.unify(second, bound));
    }
    if first != second {
        for bound in left.unify(second, bindings) {
            found.extend(right.unify(first, bound));
        }
    }
    found
}
