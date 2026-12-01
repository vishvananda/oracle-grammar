//! Each printed Backup ability grants the non-Backup abilities below it.
use crate::model::ir_schema::{Schema, Ty};
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern, Syntax, elaborate};

pub(crate) fn checked_call(args: &[Syntax], ty: &Ty, schema: &Schema) -> Result<Pattern, String> {
    let [amount, following] = args else {
        return Err("@backup_following needs a count and the following abilities".into());
    };
    let abilities = Ty::Vec(Box::new(Ty::Named("Ability".into())));
    if *ty != abilities {
        return Err("@backup_following produces a list of abilities".into());
    }
    Ok(Pattern::Symbol(
        "backup_following".into(),
        vec![
            elaborate(amount, &Ty::Named("i64".into()), schema)?,
            elaborate(following, &abilities, schema)?,
        ],
    ))
}

fn is_backup(mut ability: &Value) -> bool {
    while ability["kind"] == "WithPresentation" {
        ability = &ability["args"]["ability"];
    }
    ability["kind"] == "Backup"
}

fn granted(following: &[Value]) -> impl Iterator<Item = &Value> {
    following.iter().filter(|ability| !is_backup(ability))
}

pub(crate) fn compose(amount: &Value, following: &Value) -> Result<Value, String> {
    let following = following
        .as_array()
        .ok_or("Backup needs following abilities")?;
    let abilities = Value::Array(granted(following).cloned().collect());
    let first = node!({"kind":"Backup","args":{"amount":amount,"abilities":abilities}});
    Ok(Value::Array(
        std::iter::once(first)
            .chain(following.iter().cloned())
            .collect(),
    ))
}

pub(crate) fn unify<'p, 'v>(
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
) -> Vec<Bindings<'p, 'v>> {
    let ([amount, following], Some([first, rest @ ..])) =
        (args, value.as_array().map(Vec::as_slice))
    else {
        return Vec::new();
    };
    if first["kind"] != "Backup"
        || first["args"]["abilities"]
            .as_array()
            .is_none_or(|items| !items.iter().eq(granted(rest)))
    {
        return Vec::new();
    }
    let rest = Value::Array(rest.to_vec());
    amount
        .unify(&first["args"]["amount"], bindings)
        .into_iter()
        .flat_map(|bindings| following.unify_made(&rest, &bindings))
        .collect()
}
