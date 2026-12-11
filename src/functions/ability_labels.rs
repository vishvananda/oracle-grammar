//! Keep optional presentation at its written position in an ability.
use crate::model::ir_schema::{Schema, Ty};
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern, Syntax, UnifyCtx, elaborate};
use crate::semantic_values::SemanticValues;

pub(crate) fn is_symbol(name: &str) -> bool {
    matches!(
        name,
        "optional_ability_label"
            | "optional_ability_reminder"
            | "optional_cost_reminder"
            | "unlabelled_instructions"
    )
}

pub(crate) fn checked_call(
    name: &str,
    args: &[Syntax],
    ty: &Ty,
    schema: &Schema,
) -> Result<Pattern, String> {
    let ability = Ty::Named("Ability".into());
    let arguments = match (name, args) {
        (
            "optional_ability_label" | "optional_ability_reminder" | "optional_cost_reminder",
            [inner, decoration],
        ) if *ty == ability => {
            vec![
                elaborate(inner, &ability, schema)?,
                elaborate(
                    decoration,
                    &Ty::Option(Box::new(Ty::Named(
                        match name {
                            "optional_ability_label" => "String",
                            "optional_cost_reminder" => "Cost",
                            _ => "bool",
                        }
                        .into(),
                    ))),
                    schema,
                )?,
            ]
        }
        ("unlabelled_instructions", [spell])
            if *ty == Ty::Vec(Box::new(Ty::Named("Instruction".into()))) =>
        {
            vec![elaborate(spell, &ability, schema)?]
        }
        _ => {
            return Err(format!(
                "@{name} needs an ability and the matching result type"
            ));
        }
    };
    Ok(Pattern::Symbol(name.into(), arguments))
}

pub(crate) fn fill<S: SemanticValues>(
    values: &mut S,
    name: &str,
    args: &[S::Item],
) -> Result<S::Item, S::Error> {
    match (name, args) {
        (
            "optional_ability_label" | "optional_ability_reminder" | "optional_cost_reminder",
            [ability, decoration],
        ) if tag(values, ability) != Some("WithPresentation") => {
            optional_presentation(values, name, ability, decoration)
        }
        ("unlabelled_instructions", [spell]) => {
            let instructions = ordinary(values, spell);
            instructions
                .cloned()
                .ok_or_else(|| S::refused("a labelled paragraph needs the complete spell"))
        }
        _ => Err(S::refused("ability label needs one underlying ability")),
    }
}

fn tag<'a, S: SemanticValues>(values: &'a S, item: &'a S::Item) -> Option<&'a str> {
    values.field(item, "kind").and_then(|kind| values.str(kind))
}

fn optional_presentation<S: SemanticValues>(
    values: &mut S,
    name: &str,
    ability: &S::Item,
    decoration: &S::Item,
) -> Result<S::Item, S::Error> {
    let null = values.null();
    if values.equal(decoration, &null) {
        return Ok(ability.clone());
    }
    let (label, reminder) = match name {
        "optional_ability_label" if values.str(decoration).is_some() => (decoration.clone(), false),
        "optional_ability_reminder" if values.boolean(decoration) == Some(true) => (null, true),
        "optional_cost_reminder"
            if tag(values, ability) == Some("CostBranch")
                && values
                    .field(ability, "args")
                    .and_then(|args| values.field(args, "cost"))
                    .is_some_and(|cost| values.equal(cost, decoration)) =>
        {
            (null, true)
        }
        _ => return Err(S::refused("invalid optional ability presentation")),
    };
    let kind = values.text("WithPresentation")?;
    let reminder = values.flag(reminder)?;
    let args = values.object([
        ("label", label),
        ("reminder", reminder),
        ("ability", ability.clone()),
    ])?;
    values.object([("kind", kind), ("args", args)])
}

fn ordinary<'a, S: SemanticValues>(values: &'a S, spell: &'a S::Item) -> Option<&'a S::Item> {
    if tag(values, spell) != Some("Spell") {
        return None;
    }
    let fields = values.field(spell, "args")?;
    let modes = values
        .field(fields, "announcement")
        .and_then(|a| values.field(a, "modes"));
    if modes.is_some_and(|m| !values.equal(m, &values.null())) {
        return None;
    }
    let instructions = values.field(values.field(fields, "body")?, "instructions")?;
    values.items(instructions).map(|_| instructions)
}

pub(crate) fn unify<'p, 'v>(
    name: &str,
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
    ctx: Option<UnifyCtx<'p>>,
) -> Vec<Bindings<'p, 'v>> {
    match (name, args) {
        (
            "optional_ability_label" | "optional_ability_reminder" | "optional_cost_reminder",
            [ability, decoration],
        ) => {
            let Some((inner, presented)) = underlying(name, value) else {
                return Vec::new();
            };
            decoration
                .unify_with(presented, bindings, ctx)
                .into_iter()
                .flat_map(|bound| ability.unify_with(inner, bound, ctx))
                .collect()
        }
        ("unlabelled_instructions", [spell]) if value.is_array() => {
            let unlabelled = node!({"kind":"Spell","args":{
                "announcement":{"$sym":"announcement","args":[]},
                "body":{"instructions":value}
            }});
            spell.unify_made(&unlabelled, &bindings)
        }
        _ => Vec::new(),
    }
}

fn underlying<'a>(name: &str, value: &'a Value) -> Option<(&'a Value, &'a Value)> {
    if value["kind"] != "WithPresentation" {
        return Some((value, &Value::Null));
    }
    let fields = &value["args"];
    let ability = &fields["ability"];
    if ability["kind"] == "WithPresentation" {
        return None;
    }
    let label = &fields["label"];
    let reminder = &fields["reminder"];
    match name {
        "optional_ability_label" if reminder == false && label.is_string() => {
            Some((ability, label))
        }
        "optional_ability_reminder" if reminder == true && label.is_null() => {
            Some((ability, reminder))
        }
        "optional_cost_reminder"
            if reminder == true && label.is_null() && ability["kind"] == "CostBranch" =>
        {
            Some((ability, &ability["args"]["cost"]))
        }
        _ => None,
    }
}
