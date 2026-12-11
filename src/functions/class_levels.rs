//! Class labels are positional IR data, checked before discarding their spelling.
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern};
use crate::semantic_values::SemanticValues;
use smallvec::SmallVec;

// A resource limit, not a two-/three-level semantic restriction. Both directions
// bound their own linear allocation even for caller-supplied synthesized IR.
const MAX_LEVELS: usize = 4096;

fn number(index: usize) -> Option<i64> {
    i64::try_from(index).ok()?.checked_add(2)
}

pub(crate) fn lower<S: SemanticValues>(
    values: &mut S,
    value: &S::Item,
) -> Result<S::Item, S::Error> {
    let rows = values
        .items(value)
        .ok_or_else(|| S::refused("Class labels need a tuple list"))?;
    if rows.is_empty() || rows.len() > MAX_LEVELS {
        return Err(S::refused(
            "Class level list is empty or exceeds its work limit",
        ));
    }
    let mut levels = SmallVec::<[S::Item; 4]>::new();
    for (index, row) in rows.iter().enumerate() {
        let Some([label, level]) = values.items(row) else {
            return Err(S::refused("Class label row needs exactly two operands"));
        };
        if values.unsigned(label) != Some(index as u64 + 2) {
            return Err(S::refused("Class labels must be consecutive from level 2"));
        }
        levels.push(level.clone());
    }
    values.list(levels)
}

pub(crate) fn unify<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [rows] = args else { return Vec::new() };
    let Some(levels) = value.as_array() else {
        return Vec::new();
    };
    if levels.is_empty() || levels.len() > MAX_LEVELS {
        return Vec::new();
    }
    let Some(labelled) = levels
        .iter()
        .enumerate()
        .map(|(index, level)| number(index).map(|n| node!([n, level])))
        .collect::<Option<Vec<_>>>()
    else {
        return Vec::new();
    };
    rows.unify_made(&Value::Array(labelled), &bindings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ir_schema::Ty;
    use crate::pattern::Pattern;
    use crate::semantic_values::OwnedValues;

    #[test]
    fn tuple_labels_lower_and_inverse_uses_current_vector() {
        let level = node!({"cost":{"parts":[]},"abilities":[]});
        for count in [1, 2, 3, 17] {
            let levels = Value::Array(vec![level.clone(); count]);
            let rows = Value::Array((0..count).map(|i| node!([i + 2, level])).collect());
            assert_eq!(lower(&mut OwnedValues, &rows).unwrap(), levels);
            let args = [Pattern::Hole("rows".into(), Ty::Opaque)];
            let found = unify(&args, &levels, Bindings::new());
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].get("rows"), Some(&rows));
        }
    }

    #[test]
    fn invalid_empty_skipped_repeated_or_reordered_labels_refuse() {
        for labels in [
            vec![],
            vec![0],
            vec![1],
            vec![3],
            vec![2, 4],
            vec![2, 2],
            vec![3, 2],
        ] {
            let rows = Value::Array(labels.into_iter().map(|n| node!([n, {}])).collect());
            assert!(lower(&mut OwnedValues, &rows).is_err(), "{rows}");
        }
        for malformed in [node!([[2]]), node!([[2, {}, {}]]), node!([["2", {}]])] {
            assert!(lower(&mut OwnedValues, &malformed).is_err());
        }
        assert!(
            lower(
                &mut OwnedValues,
                &Value::Array(vec![node!([2, {}]); MAX_LEVELS + 1])
            )
            .is_err()
        );
        assert_eq!(number(usize::MAX), None);
    }
}
