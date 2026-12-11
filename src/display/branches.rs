//! Preserve occurrences when binding specializes one written spell into two
//! cast outcomes.
use super::address::{at, bound_path, child, target_move, unwrap_markers};
use super::path::{WireStep, wrapped_operand};
use crate::bind::branches::selected_condition;
use crate::functions::{Choice, casting_branch};
use crate::model::value::Value;
use smallvec::SmallVec;

pub(super) fn operands<'a>(
    raw: &'a Value,
    bound: &Value,
    wire: &[WireStep],
) -> SmallVec<[(&'a Value, Vec<WireStep>); 2]> {
    let mut result = SmallVec::new();
    let mut current = raw;
    for (depth, step) in wire.iter().enumerate() {
        if let Some(symbol) = current["$sym"]
            .as_str()
            .filter(|symbol| casting_branch(symbol))
            && let Some((_, path)) = bound_path(raw, bound, &wire[..depth])
            && let Some(target) = at(bound, &path)
        {
            let choice = Choice::of(symbol);
            let keys = if choice == Some(Choice::Gift) && target["kind"] == "Gift" {
                ["unpromised", "promised"]
            } else if target["kind"] == "CostBranch"
                && target["args"]["keyword"] == choice.map_or("Overload", Choice::keyword)
            {
                ["unpaid", "paid"]
            } else {
                return result;
            };
            for (paid, key) in keys.into_iter().enumerate() {
                let side = Side {
                    choice,
                    paid: paid == 1,
                };
                if let Some((source, suffix)) =
                    spell(current, &target["args"][key], &wire[depth..], side)
                {
                    let mut mapped = path.clone();
                    mapped.extend([WireStep::Field("args".into()), WireStep::Field(key.into())]);
                    mapped.extend(suffix);
                    result.push((source, mapped));
                }
            }
            return result;
        }
        let Some(next) = child(current, step) else {
            break;
        };
        current = next;
    }
    result
}

#[derive(Clone, Copy)]
struct Side {
    choice: Option<Choice>,
    paid: bool,
}

impl Side {
    fn branch(self, instruction: &Value) -> Option<&'static str> {
        let choice = self.choice?;
        match instruction["kind"].as_str()? {
            "Group" => Some("args"),
            "If" => selected_condition(&instruction["args"]["condition"], self.paid, choice)
                .map(|taken| if taken { "then" } else { "otherwise" }),
            _ => None,
        }
    }

    fn instructions<'a>(
        self,
        entries: &'a [Value],
        work: &mut usize,
        depth: usize,
        result: &mut SmallVec<[&'a Value; 8]>,
    ) -> Option<()> {
        if depth >= 32 {
            return None;
        }
        for original in entries {
            *work = work.checked_sub(1)?;
            let value = unwrap_markers(original);
            if let Some(taken) = self.branch(value) {
                let program = if value["kind"] == "Group" {
                    &value["args"]
                } else {
                    &value["args"][taken]
                };
                self.instructions(program["instructions"].as_array()?, work, depth + 1, result)?;
            } else {
                result.push(original);
            }
        }
        Some(())
    }
}

fn spell<'a>(
    raw: &'a Value,
    bound: &Value,
    wire: &[WireStep],
    side: Side,
) -> Option<(&'a Value, Vec<WireStep>)> {
    let [
        WireStep::Field(a),
        WireStep::Index(1),
        WireStep::Field(b),
        WireStep::Field(body),
        rest @ ..,
    ] = wire
    else {
        return None;
    };
    if a != "args" || b != "args" || body != "body" || bound["kind"] != "Spell" {
        return None;
    }
    let spell = &raw["args"][1];
    let program = &spell["args"]["body"];
    let mut projected = SmallVec::<[&Value; 8]>::new();
    side.instructions(
        program["instructions"].as_array()?,
        &mut 4096,
        0,
        &mut projected,
    )?;
    let instructions = bound["args"]["body"]["instructions"].as_array()?;
    if projected.len() != instructions.len()
        || !projected
            .iter()
            .zip(instructions)
            .all(|(raw, bound)| unwrap_markers(raw)["kind"] == bound["kind"])
    {
        return None;
    }
    let (instruction, rest) = written_instruction(program, rest, side, 0)?;
    if let Some((source, path)) = target_move(spell, bound, &wire[2..]) {
        return Some((source, path));
    }
    let mut matches = projected
        .iter()
        .enumerate()
        .filter(|(_, item)| std::ptr::eq(**item, instruction));
    let (offset, _) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let (source, suffix) = bound_path(instruction, &instructions[offset], rest)?;
    let mut path = vec![
        WireStep::Field("args".into()),
        WireStep::Field("body".into()),
        WireStep::Field("instructions".into()),
        WireStep::Index(offset),
    ];
    path.extend(suffix);
    Some((source, path))
}

fn written_instruction<'a, 'w>(
    program: &'a Value,
    wire: &'w [WireStep],
    side: Side,
    depth: usize,
) -> Option<(&'a Value, &'w [WireStep])> {
    if depth >= 32 {
        return None;
    }
    let [WireStep::Field(field), WireStep::Index(index), rest @ ..] = wire else {
        return None;
    };
    if field != "instructions" {
        return None;
    }
    let item = program["instructions"].get(*index)?;
    let instruction = unwrap_markers(item);
    let Some(taken) = side.branch(instruction) else {
        return Some((item, rest));
    };
    let rest = inner_address(item, rest)?;
    let [WireStep::Field(args), tail @ ..] = rest else {
        return None;
    };
    if args != "args" {
        return None;
    }
    let (program, tail) = if instruction["kind"] == "Group" {
        (&instruction["args"], tail)
    } else {
        let [WireStep::Field(arm), tail @ ..] = tail else {
            return None;
        };
        if arm != taken {
            return None;
        }
        (&instruction["args"][taken], tail)
    };
    written_instruction(program, tail, side, depth + 1)
}

fn inner_address<'w>(mut value: &Value, mut wire: &'w [WireStep]) -> Option<&'w [WireStep]> {
    while let Some(inner) = wrapped_operand(value) {
        let [WireStep::Field(field), WireStep::Index(0), rest @ ..] = wire else {
            return None;
        };
        if field != "args" {
            return None;
        }
        value = inner;
        wire = rest;
    }
    Some(wire)
}
