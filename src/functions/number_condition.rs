//! Numeric X conditions require an actual choice or an applied definition.
//! Private derivation marks distinguish an explicit where-definition from an
//! unrelated numeric effect with the same native shape; none survive binding.
use crate::model::ir_schema::{Schema, Ty};
use crate::model::value::{Value, node};
use crate::pattern::{Bindings, Pattern, Syntax, UnifyCtx, elaborate};
use crate::semantic_values::{OwnedValues, SemanticValues};
use smallvec::SmallVec;

const DEFINITION: &str = "$where_x_definition";
const CONDITION: &str = "$number_condition";
const WRITTEN_AMOUNT: &str = "$written_x_amount";

pub(super) fn checked_written_amount(
    args: &[Syntax],
    ty: &Ty,
    schema: &Schema,
) -> Result<Pattern, String> {
    match args {
        [amount] if *ty == Ty::Named("Expr".into()) => Ok(Pattern::Symbol(
            "written_x".into(),
            vec![elaborate(amount, ty, schema)?],
        )),
        _ => Err("@written_x annotates one Expr".into()),
    }
}

pub(crate) fn unify_definition<'p, 'v>(
    name: &str,
    args: &'p [Pattern],
    value: &'v Value,
    bindings: Bindings<'p, 'v>,
    ctx: Option<UnifyCtx<'p>>,
) -> Vec<Bindings<'p, 'v>> {
    match (name, args) {
        ("where", _) => super::unify_where(args, value, bindings),
        ("where_snapshot", _) => super::value_snapshot::unify(args, value, bindings),
        ("capture_amount", _) => super::capture_amount::unify(args, value, bindings),
        ("written_x", [amount]) => amount.unify_with(value, bindings, ctx),
        _ => Vec::new(),
    }
}

/// The operative expression may have replaced a literal X before a reminder
/// is checked. Keep the spelling witness private to the derivation.
pub(crate) fn written_amount(amount: Value) -> Value {
    written_amount_value(&mut OwnedValues, &amount).expect("owned X operand can be marked")
}

pub(super) fn written_amount_value<S: SemanticValues>(
    values: &mut S,
    amount: &S::Item,
) -> Result<S::Item, S::Error> {
    flag(values, amount, WRITTEN_AMOUNT)
}

pub(super) fn was_written_x(amount: &Value) -> bool {
    written_x(&OwnedValues, amount)
}

pub(super) fn written_x<S: SemanticValues>(values: &S, amount: &S::Item) -> bool {
    values
        .field(amount, WRITTEN_AMOUNT)
        .and_then(|value| values.boolean(value))
        == Some(true)
}

pub(super) fn same_unmarked_amount(amount: &Value, expected: &Value) -> bool {
    amount.as_object().is_some_and(|actual| {
        expected.as_object().is_some_and(|expected| {
            actual.len() == expected.len() + 1
                && expected
                    .iter()
                    .all(|(name, value)| actual.get(name) == Some(value))
        })
    })
}

fn mark_keyword_amounts<S: SemanticValues>(
    values: &mut S,
    body: &S::Item,
) -> Result<Option<S::Item>, S::Error> {
    let edited =
        values.children_edit(body, |values, child, _| mark_keyword_amounts(values, child))?;
    let current = edited.as_ref().unwrap_or(body);
    let Some((name, amount)) =
        (matches!(values.tag(current, "kind"), Some("Keyword" | "KeywordEach")))
            .then(|| {
                values
                    .fields(values.path(current, &["args", "action"])?)?
                    .next()
            })
            .flatten()
            .filter(|(name, _)| {
                matches!(
                    *name,
                    "Earthbend" | "Amass" | "Bolster" | "Connive" | "Monstrosity"
                )
            })
            .and_then(|(name, action)| values.field(action, "amount").map(|amount| (name, amount)))
            .filter(|(_, amount)| values.tag(amount, "kind") == Some("AnnouncedX"))
            .map(|(name, amount)| (name.to_owned(), amount.clone()))
    else {
        return Ok(edited);
    };
    let amount = written_amount_value(values, &amount)?;
    values
        .replace_at(current, &["args", "action", &name, "amount"], amount)
        .map(Some)
}

pub(crate) fn define_where(body: &Value, amount: &Value, at: usize) -> Result<Value, String> {
    if super::value_snapshot::required(body, amount)? {
        return snapshot_where(body, amount, at);
    }
    inline_where(&mut OwnedValues, body, amount)
}

pub(crate) fn snapshot_where(body: &Value, amount: &Value, at: usize) -> Result<Value, String> {
    let written = mark_keyword_amounts(&mut OwnedValues, body)?;
    super::value_snapshot::snapshot(written.as_ref().unwrap_or(body), amount, at).map(definition)
}

pub(crate) fn inline_where<S: SemanticValues>(
    values: &mut S,
    body: &S::Item,
    amount: &S::Item,
) -> Result<S::Item, S::Error> {
    let written = mark_keyword_amounts(values, body)?;
    let substituted = super::substituted_value(values, written.as_ref().unwrap_or(body), amount)?;
    if unresolved_direct_payment(values, &substituted) {
        return Err(S::refused(
            "a where-definition must supply the resolution-time X payment",
        ));
    }
    definition_value(values, &substituted)
}

// The printed definition governs any direct payment in this same program.
// A cost that has a price already, or owns a separate scope, retains it.
fn unresolved_direct_payment<S: SemanticValues>(values: &S, program: &S::Item) -> bool {
    let instructions = values
        .field(program, "instructions")
        .and_then(|items| values.items(items))
        .or_else(|| values.items(program));
    instructions.is_some_and(|items| {
        items.iter().any(|item| {
            let Some(operation) = values.path(item, &["args", "operation"]) else {
                return false;
            };
            values.tag(item, "kind") == Some("Effect")
                && values.tag(operation, "kind") == Some("PayCost")
                && values
                    .path(operation, &["args", "cost", "parts"])
                    .and_then(|parts| values.items(parts))
                    .is_some_and(|parts| {
                        parts.iter().any(|part| {
                            values
                                .field(part, "Mana")
                                .and_then(|symbols| values.items(symbols))
                                .is_some_and(|symbols| {
                                    symbols.iter().any(|symbol| values.str(symbol) == Some("X"))
                                })
                        })
                    })
        })
    })
}

pub(crate) fn definition(value: Value) -> Value {
    definition_value(&mut OwnedValues, &value).expect("owned where definition can be marked")
}

fn definition_value<S: SemanticValues>(
    values: &mut S,
    value: &S::Item,
) -> Result<S::Item, S::Error> {
    if let Some(instructions) = values.field(value, "instructions").cloned() {
        if let Some(list) = mark_first(values, &instructions)? {
            return values.set_field(value, "instructions", list);
        }
        return Ok(value.clone());
    }
    if values.items(value).is_some() {
        return Ok(mark_first(values, value)?.unwrap_or_else(|| value.clone()));
    }
    flag(values, value, DEFINITION)
}

fn mark_first<S: SemanticValues>(
    values: &mut S,
    list: &S::Item,
) -> Result<Option<S::Item>, S::Error> {
    let Some(items) = values.items(list).filter(|items| {
        items
            .first()
            .is_some_and(|item| values.fields(item).is_some())
    }) else {
        return Ok(None);
    };
    let mut edited = items.iter().cloned().collect::<SmallVec<[_; 8]>>();
    edited[0] = flag(values, &edited[0], DEFINITION)?;
    values.list(edited).map(Some)
}

fn flag<S: SemanticValues>(
    values: &mut S,
    item: &S::Item,
    field: &str,
) -> Result<S::Item, S::Error> {
    if values.fields(item).is_none() {
        return Ok(item.clone());
    }
    let flag = values.flag(true)?;
    values.set_field(item, field, flag)
}

pub(crate) fn annotate(mut condition: Value) -> Result<Value, String> {
    super::branch_bounds(&condition)?;
    if condition["kind"] != "Compare" {
        return Err("a numeric condition needs its comparison".into());
    }
    condition[CONDITION] = node!(true);
    Ok(condition)
}

fn boundary(value: &Value) -> bool {
    matches!(
        crate::traverse::boundary(value),
        crate::traverse::Boundary::Ability | crate::traverse::Boundary::Mode
    ) || matches!(
        value["kind"].as_str(),
        Some("CreateDelayedTrigger" | "CreateTrigger" | "ReflexiveTrigger" | "CreateReplacement")
    )
}

fn defined(value: &Value, root: bool) -> bool {
    if !root && boundary(value) {
        return false;
    }
    if value[DEFINITION] == true {
        return true;
    }
    match value {
        Value::Object(fields) => fields.iter().any(|(key, child)| {
            !matches!(key.as_str(), "ability" | "abilities" | "cost") && defined(child, false)
        }),
        Value::Array(items) => items.iter().any(|child| defined(child, false)),
        _ => false,
    }
}

fn announced(value: &Value) -> bool {
    value["kind"] == "AnnouncedX"
        || match value {
            Value::Object(fields) => fields.values().any(announced),
            Value::Array(items) => items.iter().any(announced),
            _ => false,
        }
}

fn casting(value: &Value) -> bool {
    value["kind"] == "Casting"
        || value["kind"] == "Conditional"
            && value["args"]["then"]
                .as_array()
                .is_some_and(|abilities| !abilities.is_empty() && abilities.iter().all(casting))
}

pub(crate) fn resolve(value: &mut Value) -> Result<(), String> {
    super::branch_bounds(value)?;
    region(value, false, false, 0, &mut 65_536)
}

fn region(
    value: &mut Value,
    inherited: bool,
    inherited_definition: bool,
    depth: usize,
    work: &mut usize,
) -> Result<(), String> {
    if depth > 128 || *work == 0 {
        return Err("numeric definition scope bound".into());
    }
    let owned = match value["kind"].as_str() {
        Some("Spell" | "Casting") => true,
        Some("Activated") => crate::bind::payments::declared(&value["args"]["cost"]),
        Some("Triggered" | "Replacement" | "Static") => false,
        _ => inherited || casting(value),
    };
    let has_definition = inherited_definition || defined(value, true);
    walk(value, owned, has_definition, depth, work)
}

fn walk(
    value: &mut Value,
    owned: bool,
    has_definition: bool,
    depth: usize,
    work: &mut usize,
) -> Result<(), String> {
    if depth > 128 || *work == 0 {
        return Err("numeric definition scope bound".into());
    }
    *work -= 1;
    if value[CONDITION] == true && announced(value) && (!owned || has_definition) {
        return Err("numeric X condition needs its own choice or complete where-definition".into());
    }
    match value {
        Value::Object(fields) => {
            fields.remove(DEFINITION);
            fields.remove(CONDITION);
            fields.remove(WRITTEN_AMOUNT);
            for (key, child) in fields {
                if boundary(child) || matches!(key.as_str(), "ability" | "abilities" | "cost") {
                    region(
                        child,
                        if key == "cost" { false } else { owned },
                        if matches!(key.as_str(), "ability" | "abilities" | "cost")
                            || crate::traverse::boundary(child)
                                == crate::traverse::Boundary::Ability
                        {
                            false
                        } else {
                            has_definition
                        },
                        depth + 1,
                        work,
                    )?;
                } else {
                    walk(child, owned, has_definition, depth + 1, work)?;
                }
            }
        }
        Value::Array(items) => {
            for child in items {
                if boundary(child) {
                    let definition = crate::traverse::boundary(child)
                        != crate::traverse::Boundary::Ability
                        && has_definition;
                    region(child, owned, definition, depth + 1, work)?;
                } else {
                    walk(child, owned, has_definition, depth + 1, work)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}
