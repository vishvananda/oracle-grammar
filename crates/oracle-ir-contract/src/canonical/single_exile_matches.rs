//! A cast can read the complete matching receipt of one adjacent count-one stop.
use super::{trace, walk::lossless};
use crate::ir::{ExileLibraryStop, Expr, ObjectSet, Operation};
use crate::value::{Value, node};

pub(super) fn program(program: &mut Value, tracing: bool) -> bool {
    rewrite(program, tracing, false)
}

pub(super) fn print_program(program: &mut Value) -> bool {
    rewrite(program, false, true)
}

pub(super) fn may_print(items: &[Value]) -> bool {
    items.windows(2).any(|pair| {
        producer_id(&pair[0])
            .is_some_and(|id| cast_population(&pair[1]).is_some_and(|cards| is_receipt(cards, id)))
    })
}

fn rewrite(program: &mut Value, tracing: bool, inverse: bool) -> bool {
    let Some(items) = program
        .get_mut("instructions")
        .and_then(Value::as_array_mut)
    else {
        return false;
    };
    let mut changed = false;
    for index in 1..items.len() {
        let (before, after) = items.split_at_mut(index);
        let producer = &before[index - 1];
        let Some(id) = producer_id(producer) else {
            continue;
        };
        let Some(cards) = cast_population_mut(&mut after[0]) else {
            continue;
        };
        let eligible = if inverse {
            is_receipt(cards, id)
        } else {
            let card = &cards["args"];
            cards["kind"] == "One"
                && card["kind"] == "Query"
                && card["args"]["index"] == 0
                && is_receipt(&card["args"]["objects"], id)
        };
        if !eligible
            || lossless::<ObjectSet>(cards, tracing).is_none()
            || !matches!(
                lossless::<Operation>(&producer["args"]["operation"], tracing),
                Some(Operation::ExileLibraryUntil {
                    stop: ExileLibraryStop::Matching {
                        count: Expr::Constant(1),
                        ..
                    },
                    ..
                })
            )
        {
            continue;
        }
        *cards = if inverse {
            node!({"kind":"One","args":{"kind":"Query","args":{"objects":cards.take(),"index":0}}})
        } else {
            cards["args"]["args"]["objects"].take()
        };
        changed = true;
    }
    changed
}

fn producer_id(instruction: &Value) -> Option<u64> {
    let args = &instruction["args"];
    let operation = &args["operation"];
    if instruction["kind"] != "Effect"
        || operation["kind"] != "ExileLibraryUntil"
        || operation["args"]["stop"]["Matching"]["count"]["args"] != 1
    {
        return None;
    }
    trace::number(&args["result"])
}

fn is_receipt(cards: &Value, id: u64) -> bool {
    cards["kind"] == "ExileUntilMatches" && trace::number(&cards["args"]) == Some(id)
}

// Only the immediate continuation is in scope. An earlier player loop can
// contribute multiple matches even when each execution stops on one card.
fn cast_path(instruction: &Value) -> Option<&'static str> {
    let mut step = instruction;
    let conditional = step["kind"] == "If";
    if conditional {
        step = step.pointer("/args/then/instructions/0")?;
    }
    let optional = step["kind"] == "Optional";
    if optional {
        step = step.pointer("/args/body/instructions/0")?;
    }
    if step["kind"] != "Effect" || step["args"]["operation"]["kind"] != "PlayCards" {
        return None;
    }
    match (conditional, optional) {
        (true, true) => {
            Some("/args/then/instructions/0/args/body/instructions/0/args/operation/args/cards")
        }
        (true, false) => Some("/args/then/instructions/0/args/operation/args/cards"),
        (false, true) => Some("/args/body/instructions/0/args/operation/args/cards"),
        (false, false) => Some("/args/operation/args/cards"),
    }
}

fn cast_population(instruction: &Value) -> Option<&Value> {
    let cards = instruction.pointer(cast_path(instruction)?)?;
    if cards["kind"] == "Matching" {
        cards.pointer("/args/objects")
    } else {
        Some(cards)
    }
}

fn cast_population_mut(instruction: &mut Value) -> Option<&mut Value> {
    let cards = instruction.pointer_mut(cast_path(instruction)?)?;
    if cards["kind"] == "Matching" {
        cards.pointer_mut("/args/objects")
    } else {
        Some(cards)
    }
}
