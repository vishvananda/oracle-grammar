//! Chosen payment X names an actual result in its lexical program, in both directions.
use super::{Scope, Step, at_path};
use crate::model::value::{Value, node};

pub(super) fn marker(
    root: &mut Value,
    scope: &Scope,
    path: &[Step],
    name: &str,
) -> Result<bool, String> {
    if name == "announced_x" {
        let value = at_path(root, path).ok_or("announced cost part path")?;
        *value = value["args"][0].take();
        return Ok(true);
    }
    if !matches!(name, "payment_cost" | "announced_cost") {
        return Ok(false);
    }
    let value = at_path(root, path).ok_or("payment cost path")?;
    let definition = &value["args"][1];
    let cost = &value["args"][0];
    let variable = declared(cost);
    if name == "announced_cost" {
        if variable
            && (!crate::functions::is_x(definition)
                || !(scope.defined_x || scope.possible_announced_x))
        {
            return Err("this payment has no announced X".into());
        }
        *value = cost.clone();
    } else {
        if variable && scope.defined_x && crate::functions::is_x(definition) {
            return Err("X is already defined in this scope".into());
        }
        *value = crate::functions::payment::resolve(
            cost,
            (!crate::functions::is_x(definition)).then_some(definition),
        )?;
    }
    Ok(true)
}

/// The first action under an immediate payment test can refer back to
/// the player just offered that payment. Only the positive branch has
/// a performer. A declined offer still has its stated controller.
pub(super) fn controller_followup(root: &Value, path: &[Step]) -> Option<Value> {
    if path.len() > 128 {
        return None;
    }
    let (action_path, recipient) = match path {
        [action @ .., Step::Key(k), Step::Key(a)] if k == "players" && a == "args" => {
            (action, false)
        }
        [action @ .., Step::Key(k), Step::Key(a), Step::Key(b)]
            if k == "recipients" && a == "args" && b == "args" =>
        {
            (action, true)
        }
        _ => return None,
    };
    let prefix = action_path.len().checked_sub(8)?;
    let [Step::Index(branch), a, b, c, Step::Index(0), d, e, f] = &action_path[prefix..] else {
        return None;
    };
    if ![a, b, c, d, e, f]
        .into_iter()
        .zip(["args", "then", "instructions", "args", "operation", "args"])
        .all(|(step, expected)| matches!(step, Step::Key(key) if key == expected))
    {
        return None;
    }
    let mut node = root;
    for step in &path[..prefix] {
        node = match step {
            Step::Key(key) => node.get(key)?,
            Step::Index(index) => node.get(index)?,
        };
    }
    let payment = node.get(branch.checked_sub(1)?)?;
    controller_reference(payment, node.get(*branch)?, recipient)
}

fn controller_reference(payment: &Value, branch: &Value, recipient: bool) -> Option<Value> {
    let pay = &payment["args"]["operation"];
    let payer = &pay["args"]["player"];
    let action = &branch["args"]["then"]["instructions"][0]["args"]["operation"];
    let id = payment["args"]["result"].as_u64()?;
    if payment["kind"] != "Effect"
        || pay["kind"] != "PayCost"
        || pay["args"]["optional"] != true
        || payer["kind"] != "ControllerOf"
        || branch["kind"] != "If"
    {
        return None;
    }
    let condition = &branch["args"]["condition"];
    let chosen = node!({"kind":"PaymentChosen","args":id});
    if recipient {
        let recipients = &action["args"]["recipients"];
        return (condition["kind"] == "Not"
            && condition["args"] == chosen
            && crate::model::semantics::single_damage(action)
            && recipients["kind"] == "Players"
            && recipients["args"]["kind"] == "One"
            && payer["args"]["kind"] == "Target")
            .then(|| payer.clone());
    }
    let damage_controller = matches!(
        payer["args"]["kind"].as_str(),
        Some("EventSubject" | "Damage")
    ) || super::symbol_name(&payer["args"])
        == Some("damage_relative_object");
    (damage_controller
        && *condition == chosen
        && action["kind"] == "Draw"
        && action["args"]["players"]["kind"] == "One")
        .then(|| node!({"kind":"Performer","args":id}))
}

/// Only the grammar's native variable resolution costs introduce this binding.
pub(super) fn bind(value: &mut Value) -> Result<(), String> {
    transform(value, false)
}
pub(super) fn surface(value: &mut Value) -> Result<(), String> {
    transform(value, true)?;
    // A controller named by the preceding offer supplies “that player”.
    // A permanent target may have no more specific noun. Use the same
    // payment and branch proof as the forward binding, then check that
    // an edit has not changed the recipient independently of the payer.
    let Some(items) = value
        .pointer_mut("/args/body/instructions")
        .and_then(Value::as_array_mut)
    else {
        return Ok(());
    };
    for i in 1..items.len() {
        if let Some(payer) = controller_reference(&items[i - 1], &items[i], true) {
            let damage =
                &mut items[i]["args"]["then"]["instructions"][0]["args"]["operation"]["args"];
            // A target dealing damage to its own controller can name
            // the target first and ask for payment in an unless clause.
            if damage["source"] == payer["args"] {
                continue;
            }
            let recipient = &mut damage["recipients"]["args"]["args"];
            if *recipient == payer {
                *recipient = node!({"$sym":"that_player_literal","args":[]});
            }
        }
    }
    Ok(())
}

fn transform(value: &mut Value, inverse: bool) -> Result<(), String> {
    if has_variable_payment(value) {
        crate::functions::branch_bounds(value)?;
        walk(value, None, inverse);
    }
    Ok(())
}

fn chosen_payment(instruction: &Value) -> Option<u64> {
    let operation = &instruction["args"]["operation"];
    if instruction["kind"] != "Effect" || operation["kind"] != "PayCost" {
        return None;
    }
    operation["args"]["cost"]["parts"]
        .as_array()?
        .iter()
        .any(|p| p.get("ManaWithX").is_some_and(|x| x["x"].is_null()))
        .then(|| instruction["args"]["result"].as_u64())
        .flatten()
}

fn has_variable_payment(value: &Value) -> bool {
    chosen_payment(value).is_some()
        || match value {
            Value::Object(fields) => fields.values().any(has_variable_payment),
            Value::Array(items) => items.iter().any(has_variable_payment),
            _ => false,
        }
}

fn instructions(items: &mut [Value], mut active: Option<u64>, inverse: bool) -> Option<u64> {
    for item in items {
        if item["kind"] == "Group" {
            if let Some(group) = item["args"]["instructions"].as_array_mut() {
                active = instructions(group, active, inverse);
            }
        } else {
            walk(item, active, inverse);
            if let Some(result) = chosen_payment(item) {
                active = Some(result);
            }
        }
    }
    active
}

fn walk(value: &mut Value, active: Option<u64>, inverse: bool) {
    if let Some(result) = active {
        if !inverse && value["kind"] == "AnnouncedX" {
            *value = node!({"kind":"BoundValue","args":result});
            return;
        }
        if inverse && value["kind"] == "BoundValue" && value["args"].as_u64() == Some(result) {
            *value = node!({"kind":"AnnouncedX"});
            return;
        }
    }
    let fresh = matches!(
        crate::traverse::boundary(value),
        crate::traverse::Boundary::Ability | crate::traverse::Boundary::Mode
    );
    let active = if fresh { None } else { active };
    if let Some(items) = value.get_mut("instructions").and_then(Value::as_array_mut) {
        instructions(items, active, inverse);
        return;
    }
    crate::traverse::children(value, |child| walk(child, active, inverse));
}

/// An activation's declared X is already fixed before its body resolves.
pub(crate) fn declared(value: &Value) -> bool {
    if value["$sym"] == "announced_x" || value["kind"] == "AnnouncedX" {
        return true;
    }
    if value
        .get("Mana")
        .and_then(Value::as_array)
        .is_some_and(|mana| mana.iter().any(|s| s == "X"))
    {
        return true;
    }
    if value
        .get("ManaWithX")
        .and_then(|v| v["mana"].as_array())
        .is_some_and(|mana| mana.iter().any(|s| s == "X"))
    {
        return true;
    }
    match value {
        Value::Object(fields) => fields.values().any(declared),
        Value::Array(items) => items.iter().any(declared),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pay(result: u64) -> Value {
        node!({"kind":"Effect","args":{"result":result,"operation":{"kind":"PayCost","args":{"player":{"kind":"AbilityController"},"cost":{"parts":[{"ManaWithX":{"mana":["X"],"x":null}}]},"optional":true}}}})
    }
    fn amount(value: Value) -> Value {
        node!({"kind":"Effect","args":{"result":200,"operation":{"kind":"Draw","args":{"players":{"kind":"One","args":{"kind":"AbilityController"}},"amount":value}}}})
    }

    #[test]
    fn result_ids_groups_and_independent_payments_roundtrip() {
        let x = node!({"kind":"AnnouncedX"});
        let mut program = node!({"instructions":[amount(x.clone()),{"kind":"Group","args":{"instructions":[pay(70)]}},amount(x.clone()),pay(91),amount(x.clone()),amount(node!({"kind":"BoundValue","args":55}))]});
        let original = program.clone();
        bind(&mut program).unwrap();
        assert_eq!(
            program["instructions"][0]["args"]["operation"]["args"]["amount"],
            x
        );
        assert_eq!(
            program["instructions"][2]["args"]["operation"]["args"]["amount"],
            node!({"kind":"BoundValue","args":70})
        );
        assert_eq!(
            program["instructions"][4]["args"]["operation"]["args"]["amount"],
            node!({"kind":"BoundValue","args":91})
        );
        surface(&mut program).unwrap();
        assert_eq!(program, original);
    }

    #[test]
    fn branch_choices_do_not_escape_and_new_holders_keep_their_own_x() {
        let x = node!({"kind":"AnnouncedX"});
        let inner = node!({"kind":"Activated","args":{"cost":{"parts":[{"Mana":["X"]}]},"body":{"instructions":[amount(x.clone())]}}});
        let mut value = node!({"instructions":[{"kind":"If","args":{"then":{"instructions":[pay(71),amount(x.clone())]},"otherwise":{"instructions":[]}}},amount(x.clone()),pay(92),{"kind":"GrantAbility","args":inner}]});
        bind(&mut value).unwrap();
        assert_eq!(
            value["instructions"][0]["args"]["then"]["instructions"][1]["args"]["operation"]["args"]
                ["amount"],
            node!({"kind":"BoundValue","args":71})
        );
        assert_eq!(
            value["instructions"][1]["args"]["operation"]["args"]["amount"],
            x
        );
        assert_eq!(
            value["instructions"][3]["args"]["args"]["body"]["instructions"][0]["args"]["operation"]
                ["args"]["amount"],
            x
        );
    }

    #[test]
    fn only_cost_variables_declare_an_announced_x() {
        assert!(declared(&node!({"parts":[{"Mana":["X"]}]})));
        assert!(declared(
            &node!({"parts":[{"ManaWithX":{"mana":["X"],"x":null}}]})
        ));
        assert!(!declared(
            &node!({"parts":[{"Sacrifice":{"objects":{"kind":"Zone","args":{"scope":{"Shared":"Battlefield"},"kind":"Permanent","filter":{"kind":"Name","args":"X"}}}}}]})
        ));
    }
}
