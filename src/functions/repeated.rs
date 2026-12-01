//! An operand repeated by an explanatory phrase must have the same typed value.
use crate::pattern::{Bindings, Pattern};
use serde_json::Value;

pub(crate) fn unify_agree<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [first, repeated] = args else {
        return Vec::new();
    };
    first
        .unify(value, bindings)
        .into_iter()
        .flat_map(|bound| repeated.unify(value, bound))
        .collect()
}
