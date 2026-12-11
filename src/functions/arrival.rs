//! "That creature is a Nightmare in addition to its other types" after a battlefield move
//! describes the object as it enters (CR 614.12), unlike a later "becomes" or "gains". The
//! characteristics join that move's arrival instead of following it as a continuous effect.
use crate::model::value::Value;
use crate::pattern::{Bindings, Pattern};
use crate::semantic_values::{OwnedValues, SemanticValues};
use smallvec::SmallVec;

const STATES: &[&str] = &["args", "destination", "Battlefield", "arrival", "states"];

fn states<'a, S: SemanticValues>(values: &'a S, operation: &'a S::Item) -> Option<&'a [S::Item]> {
    (values.tag(operation, "kind") == Some("Move"))
        .then(|| values.items(values.path(operation, STATES)?))
        .flatten()
}

/// The move with `changes` as its last arrival state.
pub(crate) fn changes<S: SemanticValues>(
    values: &mut S,
    operation: &S::Item,
    changes: &S::Item,
) -> Result<S::Item, S::Error> {
    let Some(existing) = states(values, operation) else {
        return Err(S::refused(
            "entry characteristics need a move onto the battlefield",
        ));
    };
    if existing
        .iter()
        .any(|state| values.field(state, "Changes").is_some())
        || values.items(changes).is_none()
    {
        return Err(S::refused("entry characteristics need one list of changes"));
    }
    let mut existing: SmallVec<[_; 4]> = existing.iter().cloned().collect();
    existing.push(values.object([("Changes", changes.clone())])?);
    let list = values.list(existing)?;
    values.replace_at(operation, STATES, list)
}

/// The printable move and characteristics of an arrival whose last state is its changes.
pub(crate) fn unify<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [operation, written] = args else {
        return Vec::new();
    };
    let Some((last, earlier)) = states(&OwnedValues, value).and_then(<[_]>::split_last) else {
        return Vec::new();
    };
    let Some(changes) = last.get("Changes") else {
        return Vec::new();
    };
    let plain = OwnedValues
        .replace_at(value, STATES, Value::Array(earlier.to_vec()))
        .expect("the checked movement arrival contains its states");
    operation
        .unify_made(&plain, &bindings)
        .into_iter()
        .flat_map(|found| written.unify_made(changes, &found))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::value::node;

    fn moved(states: Value) -> Value {
        node!({"kind":"Move","args":{"objects":{"kind":"One","args":{"kind":"Source"}},
            "destination":{"Battlefield":{"controller":"Owner","arrival":{"controller":null,
            "tapped":false,"counters":[],"states":states}}},"qualifiers":[]}})
    }

    #[test]
    fn entry_characteristics_join_only_a_battlefield_arrival() {
        let nightmare = node!([{"kind":"Subtypes","args":{"Add":["Nightmare"]}}]);
        let entered = changes(&mut OwnedValues, &moved(node!([])), &nightmare).unwrap();
        assert_eq!(entered, moved(node!([{"Changes": nightmare.clone()}])));
        assert!(changes(&mut OwnedValues, &entered, &nightmare).is_err());
        let exiled = node!({"kind":"Move","args":{"destination":{"Exile":{}}}});
        assert!(changes(&mut OwnedValues, &exiled, &nightmare).is_err());
    }
}
