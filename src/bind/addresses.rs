//! Result addresses follow the same reading order as their operand references.
use super::{Scope, Step};
use crate::model::semantics::single_damage;
use crate::model::value::{Value, node};

/// Before any earlier action, "cards discarded this way" can name the current
/// discard batch. Keep this proof inside its direct first effect and event frame.
fn discard_event_amount(root: &Value, scope: &Scope, path: &[Step]) -> Result<Value, String> {
    let event = &root["args"]["event"]["Discard"];
    let direct_effect = matches!(path,
        [Step::Key(args), Step::Key(body), Step::Key(instructions), Step::Index(0),
         Step::Key(effect_args), Step::Key(operation), rest @ ..]
        if args == "args" && body == "body" && instructions == "instructions"
            && effect_args == "args" && operation == "operation"
            && !rest.iter().any(|step| matches!(step, Step::Key(key)
                if matches!(key.as_str(), "body" | "ability"))));
    if root["kind"] != "Triggered"
        || event["grouping"] != "Player"
        || event["kind"] != "Any"
        || event["cards"] != node!({"kind":"Any"})
        || root["args"]["body"]["instructions"][0]["kind"] != "Effect"
        || scope.results.lexical_issued() != 1
        || !direct_effect
    {
        return Err(
            "this count requires the current unfiltered discard batch's first effect".into(),
        );
    }
    Ok(node!({"kind":"EventAmount"}))
}

/// An earlier lexical instruction supersedes an event count. Generated value
/// definitions consume result addresses without becoming such antecedents.
pub(super) fn quantity(
    root: &Value,
    scope: &Scope,
    word: &str,
    path: &[Step],
) -> Result<Value, String> {
    let many = match word {
        "that_many" => true,
        "that_much" => false,
        "discard_event_amount" => return discard_event_amount(root, scope, path),
        _ => return Err("unknown quantity reference".into()),
    };
    if !many && unresolved_mana_quantity(root, path) {
        return Err(
            "that much after a mana-spent test needs its explicit numeric antecedent".into(),
        );
    }
    if let Some(quantity) = scope.event_quantity.filter(|_| {
        !many || scope.results.lexical_issued() < 2 || damage_before_self_sacrifice(root, path)
    }) {
        return Ok(quantity.expression());
    }
    let result = scope.results.back(2)?;
    if many
        && draw_result(
            root,
            &crate::model::value::to_value(result).map_err(|e| e.to_string())?,
            true,
        )
    {
        return Err("that many after drawing requires a captured requested amount".into());
    }
    let result = crate::model::value::to_value(result).map_err(|e| e.to_string())?;
    Ok(if many || linked_return_count(root, path) {
        node!({"kind":"CountObjects","args":{
            "kind":"Transition","args":{"result":result,"phase":"Before"}
        }})
    } else if produced_by(root, &result, true, &rolled) {
        // "Roll a die. If the result is 3 or less, you lose that much life."
        node!({"kind":"DieResult","args":result})
    } else {
        node!({"kind":"Performed","args":result})
    })
}

// The amount of life is the count of that exact linked-zone movement.
fn linked_return_count(root: &Value, path: &[Step]) -> bool {
    use super::card_receipt::{at, enclosing};
    let Some((sequence, index)) = enclosing(path) else {
        return false;
    };
    let Some(instructions) = at(root, sequence).and_then(Value::as_array) else {
        return false;
    };
    let Some(previous) = index.checked_sub(1).and_then(|i| instructions.get(i)) else {
        return false;
    };
    let Some(current) = instructions.get(index) else {
        return false;
    };
    let movement = &previous["args"]["operation"];
    let loss = &current["args"]["operation"];
    let mut objects = &movement["args"]["objects"];
    if super::symbol_name(objects) == Some("zone_members") {
        objects = &objects["args"][0];
    }
    let zone = &objects["args"];
    previous["kind"] == "Effect"
        && current["kind"] == "Effect"
        && movement["kind"] == "Move"
        && movement["args"]["destination"].get("OwnersHand").is_some()
        && objects["kind"] == "Zone"
        && zone["scope"]["Shared"] == "Exile"
        && zone["kind"] == "Card"
        && zone["filter"]["kind"] == "ExiledWith"
        && loss["kind"] == "LoseLife"
        && loss["args"]["players"]["kind"] == "One"
        && loss["args"]["players"]["args"]["kind"] == "AbilityController"
        && at(root, path).is_some_and(|value| std::ptr::eq(value, &loss["args"]["amount"]))
}

// A bare sacrifice of the damage source supplies no written count. The
// immediately joined token creation still reads the combat damage amount.
fn damage_before_self_sacrifice(root: &Value, path: &[Step]) -> bool {
    let Some((sequence, 1)) = super::card_receipt::enclosing(path) else {
        return false;
    };
    if !matches!(sequence, [Step::Key(args), Step::Key(body), Step::Key(instructions)]
        if args == "args" && body == "body" && instructions == "instructions")
    {
        return false;
    }
    let args = &root["args"];
    let event = &args["event"]["Damage"];
    let event_source = &event["sources"];
    let Some([first, second]) = args["body"]["instructions"].as_array().map(Vec::as_slice) else {
        return false;
    };
    let mut sacrifice = &first["args"]["operation"];
    if super::symbol_name(sacrifice) == Some("sacrificed_result") {
        sacrifice = &sacrifice["args"][0];
    }
    let mut create = &second["args"]["operation"];
    if super::symbol_name(create) == Some("created_result") {
        create = &create["args"][0];
    }
    let Some([token]) = create["args"]["tokens"].as_array().map(Vec::as_slice) else {
        return false;
    };
    let objects = &sacrifice["args"]["objects"];
    root["kind"] == "Triggered"
        && event["kind"] == "Combat"
        && event_source["kind"] == "SameObject"
        && (event_source["args"]["kind"] == "Source"
            || matches!(
                super::symbol_name(&event_source["args"]),
                Some("named_source" | "self")
            ))
        && first["kind"] == "Effect"
        && second["kind"] == "Effect"
        && sacrifice["kind"] == "Sacrifice"
        && objects["kind"] == "One"
        && (matches!(
            objects["args"]["kind"].as_str(),
            Some("Source" | "EventSubject")
        ) || objects["args"]["kind"] == "Damage" && objects["args"]["args"] == "Source")
        && create["kind"] == "CreateTokens"
        && super::card_receipt::at(root, path)
            .is_some_and(|value| std::ptr::eq(value, &token["amount"]))
}

/// "The result" names the latest die roll in this result address space, so a
/// "when you do" trigger after the roll reads the same die.
fn die_roll(scope: &Scope) -> Result<Value, String> {
    scope
        .results
        .roll()
        .map(|result| node!(result))
        .ok_or_else(|| "no die roll for the result".into())
}

/// The roll's own result address, once its effect allocates one.
pub(super) fn record_roll(operation: &Value, value: &Value, scope: &mut Scope) {
    if rolled(operation)
        && let Some(result) = value.as_u64()
    {
        scope.results.record_roll(result);
    }
}

fn rolled(operation: &Value) -> bool {
    operation["kind"] == "Keyword" && operation["args"]["action"].get("RollDie").is_some()
}

fn outside(value: &Value) -> bool {
    use crate::traverse::{Boundary, boundary};
    matches!(
        boundary(value),
        Boundary::Ability | Boundary::Holder | Boundary::Lexical | Boundary::Reflexive
    )
}

// A one-object sacrifice supplies no lexical amount for `that much`. In this
// immediate branch the written numeric antecedent is the mana-spent predicate.
// Decline the unsupported implicit recipe instead of guessing Performed(1).
// Explicit ManaSpent expressions and every unrelated quantity keep their route.
fn unresolved_mana_quantity(root: &Value, path: &[Step]) -> bool {
    let Some(at) = path.len().checked_sub(8) else {
        return false;
    };
    let suffix = &path[at..];
    let expected = [
        "args",
        "then",
        "instructions",
        "",
        "args",
        "operation",
        "args",
        "amount",
    ];
    if !suffix
        .iter()
        .zip(expected)
        .enumerate()
        .all(|(i, (step, key))| {
            if i == 3 {
                matches!(step, Step::Index(1))
            } else {
                matches!(step, Step::Key(found) if found == key)
            }
        })
    {
        return false;
    }
    let Some(branch) = path[..at].iter().try_fold(root, |node, step| match step {
        Step::Key(key) => node.get(key),
        Step::Index(index) => node.get(*index),
    }) else {
        return false;
    };
    let args = &branch["args"];
    let condition = &args["condition"];
    let wrapped =
        condition["kind"] == "ObjectMatches" && condition["args"]["filter"]["kind"] == "Condition";
    let comparison = if wrapped {
        &condition["args"]["filter"]["args"]
    } else {
        condition
    };
    let mana = &comparison["args"]["left"];
    let cast = &root["args"]["event"]["Spell"];
    let mana_source = &mana["args"]["object"];
    let tested_event_mana = root["kind"] == "Triggered"
        && cast["event"] == "Cast"
        && (mana_source["kind"] == "EventSubject"
            || super::symbol_name(mana_source) == Some("named_spell"));
    let Some([sacrifice, damage]) = args["then"]["instructions"].as_array().map(Vec::as_slice)
    else {
        return false;
    };
    let mut sacrifice = &sacrifice["args"]["operation"];
    if super::symbol_name(sacrifice) == Some("sacrificed_result") {
        let Some([inner]) = sacrifice["args"].as_array().map(Vec::as_slice) else {
            return false;
        };
        sacrifice = inner;
    }
    let damage = &damage["args"]["operation"];
    branch["kind"] == "If"
        && args["otherwise"]["instructions"]
            .as_array()
            .is_some_and(Vec::is_empty)
        && comparison["kind"] == "Compare"
        && comparison["args"]["test"]["args"]["comparison"] == "GreaterOrEqual"
        && comparison["args"]["test"]["args"]["value"]["kind"] == "Constant"
        && comparison["args"]["test"]["args"]["value"]["args"]
            .as_i64()
            .is_some()
        && mana["kind"] == "ManaSpent"
        && ((wrapped && mana_source["kind"] == "Candidate") || tested_event_mana)
        && mana["args"]["aggregation"] == "Count"
        && sacrifice["kind"] == "Sacrifice"
        && sacrifice["args"]["players"] == node!({"kind":"One","args":{"kind":"AbilityController"}})
        && sacrifice["args"]["objects"]["kind"] == "One"
        && (sacrifice["args"]["objects"]["args"]["kind"] == "Source"
            || super::symbol_name(&sacrifice["args"]["objects"]["args"]) == Some("named_source"))
        && sacrifice["args"]["choose"].is_null()
        && single_damage(damage)
}

pub(super) fn result(name: &str, node: &Value, scope: &mut Scope) -> Result<Value, String> {
    Ok(match name {
        "next" => {
            node!(scope.results.allocate()?)
        }
        // A result later instructions keep naming, however many follow it.
        "mark" | "choice_mark" => {
            if name == "choice_mark"
                && (scope.defined_x || scope.possible_announced_x || scope.snapshot_payment)
            {
                return Err("X is already defined before this resolving choice".into());
            }
            let result = scope.results.allocate()?;
            scope.marked = Some(result);
            node!(result)
        }
        "marked" => node!(scope.marked.ok_or("nothing was chosen earlier")?),
        // A result counted back from the one being written.
        "back" => {
            let back = node["args"][0].as_u64().ok_or("how far back")?;
            node!(scope.results.back(back)?)
        }
        // The instruction before the one this mention sits in.
        "prior" => node!(scope.results.back(2)?),
        // The instruction just finished, from a sibling that makes no result.
        "last_result" => node!(scope.results.back(1)?),
        "die_roll" => die_roll(scope)?,
        _ => return Err(format!("unknown result symbol {name}")),
    })
}

// Distinguish a requested draw quantity from actual moved-card receipts.
// A nested independent ability cannot supply this scope's antecedent.
pub(super) fn draw_result(value: &Value, result: &Value, root: bool) -> bool {
    produced_by(value, result, root, &|operation| {
        operation["kind"] == "Draw"
    })
}

fn produced_by(value: &Value, result: &Value, root: bool, made: &dyn Fn(&Value) -> bool) -> bool {
    if !root && outside(value) {
        return false;
    }
    if value["kind"] == "Effect"
        && value["args"]["result"] == *result
        && made(&value["args"]["operation"])
    {
        return true;
    }
    match value {
        Value::Object(fields) => fields.values().any(|v| produced_by(v, result, false, made)),
        Value::Array(items) => items.iter().any(|v| produced_by(v, result, false, made)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch() -> Value {
        node!({"kind":"If","args":{"condition":{"kind":"ObjectMatches","args":{"object":{"kind":"EventSubject"},"filter":{"kind":"Condition","args":{"kind":"Compare","args":{"left":{"kind":"ManaSpent","args":{"object":{"kind":"Candidate"},"filter":{"colors":null,"snow":false},"aggregation":"Count"}},"test":{"kind":"Compare","args":{"comparison":"GreaterOrEqual","value":{"kind":"Constant","args":8}}}}}}}},"then":{"instructions":[
                {"kind":"Effect","args":{"result":0,"operation":{"$sym":"sacrificed_result","args":[{"kind":"Sacrifice","args":{"players":{"kind":"One","args":{"kind":"AbilityController"}},"objects":{"kind":"One","args":{"kind":"Source"}},"choose":null}}],"at":20}}},
                {"kind":"Effect","args":{"result":1,"operation":{"kind":"DealDamage","args":{"rider":null,"additional":[],"source":{"$sym":"member_count_it","args":[{"kind":"Source"}],"at":24},"recipients":{"kind":"Players","args":{"kind":"OpponentsOf","args":{"kind":"AbilityController"}}},"amount":{"$sym":"that_much","args":[],"at":27},"preventable":true}}}}
            ]},"otherwise":{"instructions":[]}}})
    }

    fn amount_path() -> Vec<Step> {
        [
            "args",
            "then",
            "instructions",
            "",
            "args",
            "operation",
            "args",
            "amount",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, key)| {
            if i == 3 {
                Step::Index(1)
            } else {
                Step::Key(key.into())
            }
        })
        .collect()
    }

    #[test]
    fn mana_threshold_cannot_make_self_sacrifice_the_implicit_damage_amount() {
        let value = branch();
        assert!(unresolved_mana_quantity(&value, &amount_path()));
        assert!(quantity(&value, &Scope::default(), "that_much", &amount_path()).is_err());
        let mut nested = node!({"kind":"If","args":{"then":{"instructions":[value]}}});
        let mut path = vec![
            Step::Key("args".into()),
            Step::Key("then".into()),
            Step::Key("instructions".into()),
            Step::Index(0),
        ];
        path.extend(amount_path());
        assert!(unresolved_mana_quantity(&nested, &path));
        nested["args"]["then"]["instructions"][0]["args"]["then"]["instructions"][0]["args"]["operation"] =
            node!({"kind":"Draw"});
        assert!(!unresolved_mana_quantity(&nested, &path));
    }

    #[test]
    fn unrelated_conditions_plural_counts_and_nested_callbacks_keep_old_routes() {
        let mut value = branch();
        value["args"]["condition"]["args"]["filter"]["args"]["args"]["left"]["kind"] =
            node!("Constant");
        assert!(!unresolved_mana_quantity(&value, &amount_path()));
        let mut value = branch();
        value["args"]["then"]["instructions"][0]["args"]["operation"]["args"][0]["args"]["choose"] =
            node!({"AnyNumber":null});
        assert!(!unresolved_mana_quantity(&value, &amount_path()));
        let value = branch();
        let mut scope = Scope::default();
        scope.results.allocate().unwrap();
        scope.results.allocate().unwrap();
        assert!(quantity(&value, &scope, "that_many", &amount_path()).is_ok());
        let mut path = amount_path();
        path.extend([Step::Key("args".into()), Step::Index(0)]);
        assert!(!unresolved_mana_quantity(&value, &path));
    }
}
