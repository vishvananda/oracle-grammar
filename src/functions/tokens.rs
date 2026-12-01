//! One reversible operation on a token description: its intrinsic abilities.
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern};

pub(crate) fn with_token_abilities(base: &Value, abilities: &Value) -> Result<Value, String> {
    let mut recipe = base.clone();
    let field = recipe
        .pointer_mut("/Defined/abilities")
        .ok_or("intrinsic abilities need a defined token recipe")?;
    if !field.as_array().is_some_and(Vec::is_empty) || !abilities.is_array() {
        return Err("intrinsic abilities need an empty base and an ability list".into());
    }
    *field = abilities.clone();
    Ok(recipe)
}

pub(crate) fn unify_token_abilities<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [base, abilities] = args else {
        return Vec::new();
    };
    let Some(list) = value.pointer("/Defined/abilities").filter(|v| v.is_array()) else {
        return Vec::new();
    };
    let mut stripped = value.clone();
    stripped["Defined"]["abilities"] = node!([]);
    base.unify_made(&stripped, &bindings)
        .into_iter()
        .flat_map(|b| abilities.unify(list, b))
        .collect()
}

/// Append abilities while preserving the exact intrinsic prefix. Bounded split
/// enumeration keeps every supported inverse rather than choosing a first fit.
pub(crate) fn append_token_abilities(base: &Value, added: &Value) -> Result<Value, String> {
    let mut recipe = base.clone();
    let field = recipe
        .pointer_mut("/Defined/abilities")
        .ok_or("abilities require a defined token")?;
    let prefix = field
        .as_array_mut()
        .ok_or("token abilities must be a list")?;
    let suffix = added.as_array().ok_or("added abilities must be a list")?;
    if prefix.len().saturating_add(suffix.len()) > 16 {
        return Err("too many token abilities".into());
    }
    prefix.extend(suffix.iter().cloned());
    Ok(recipe)
}

pub(crate) fn unify_appended_token_abilities<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let [base, added] = args else {
        return Vec::new();
    };
    let Some(list) = value
        .pointer("/Defined/abilities")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    if list.len() > 16 {
        return Vec::new();
    }
    let mut found = Vec::new();
    for split in 0..=list.len() {
        let mut prefix = value.clone();
        prefix["Defined"]["abilities"] = Value::Array(list[..split].to_vec());
        let suffix = Value::Array(list[split..].to_vec());
        for matched in base.unify_made(&prefix, &bindings) {
            found.extend(added.unify_made(&suffix, &matched));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ir_schema::Ty;

    #[test]
    fn appended_abilities_keep_the_exact_intrinsic_prefix() {
        let base = node!({"Defined":{"abilities":[{"kind":"IntrinsicFood"}],"subtypes":["Food"]}});
        let suffix = node!([{"kind":"Vanishing"}, {"kind":"Triggered"}]);
        let value = append_token_abilities(&base, &suffix).unwrap();
        let args = [
            Pattern::Value(base.clone()),
            Pattern::Hole("added".into(), Ty::Opaque),
        ];
        let found = unify_appended_token_abilities(&args, &value, Bindings::new());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].get("added"), Some(&suffix));
        let mut changed = value.clone();
        changed["Defined"]["abilities"][0] = node!({"kind":"Other"});
        assert!(unify_appended_token_abilities(&args, &changed, Bindings::new()).is_empty());
        assert!(append_token_abilities(&base, &node!(vec![0; 16])).is_err());
        assert!(
            unify_appended_token_abilities(
                &args,
                &node!({"Defined":{"abilities":vec![0; 17]}}),
                Bindings::new()
            )
            .is_empty()
        );
    }

    #[test]
    fn attaching_and_extracting_abilities_are_inverses() {
        for color in ["White", "Blue", "Green"] {
            for size in [0, 1, 3] {
                let base = node!({"Defined":{"colors":[color],"abilities":[],"subtypes":["Elf"]}});
                let abilities = Value::Array(
                    (0..size)
                        .map(|_| node!({"kind":"Keyword","args":{"kind":"Flying"}}))
                        .collect(),
                );
                let value = with_token_abilities(&base, &abilities).unwrap();
                let args = [
                    Pattern::Hole("base".into(), Ty::Opaque),
                    Pattern::Hole("abilities".into(), Ty::Opaque),
                ];
                let found = unify_token_abilities(&args, &value, Bindings::new());
                assert_eq!(found.len(), 1);
                assert_eq!(found[0].get("base"), Some(&base));
                assert_eq!(found[0].get("abilities"), Some(&abilities));
                assert_eq!(
                    with_token_abilities(
                        found[0].get("base").unwrap(),
                        found[0].get("abilities").unwrap()
                    )
                    .unwrap(),
                    value
                );
            }
        }
        assert!(with_token_abilities(&node!({"Copy":{}}), &node!([])).is_err());
        assert!(with_token_abilities(&node!({"Defined":{"abilities":[1]}}), &node!([])).is_err());
    }
}
