//! Schema-239 consolidation of play operations, permissions and mana edits.
use super::{entry_payloads::Region, *};

pub(super) fn variant(owner: &str, value: &mut Value, path: &str) -> Result<Vec<Region>, String> {
    match owner {
        "Operation::PlayWith" => value["kind"] = node!("PlayCards"),
        "Operation::PlayCards" => {
            let fields = value["args"].as_object_mut().ok_or("play fields")?;
            let mut terms =
                crate::value::to_value(PlayTerms::default()).map_err(|e| e.to_string())?;
            terms["cost"] = fields.remove("cost").ok_or("missing play cost")?;
            terms["into_exile"] = fields
                .remove("into_exile")
                .ok_or("missing play exile flag")?;
            fields.insert("terms".into(), terms);
            fields.insert("group".into(), Value::Null);
            let source = format!("{path}/args/cost");
            return Ok(vec![Region {
                source: source.clone(),
                moves: vec![(source, format!("{path}/args/terms/cost"))],
            }]);
        }
        "PlayerRule::PlayPermission" => {
            let permission = &mut value["PlayPermission"];
            for field in ["terms", "cast_effects", "counter_payment"] {
                permission[field] = Value::Null;
            }
        }
        "PlayerRule::PlayPermissionWith"
        | "PlayerRule::PlayPermissionWithCastEffects"
        | "PlayerRule::PlayPermissionWithCounterPayment" => {
            return Ok(vec![permission(owner, value, path)?]);
        }
        "PlayerRule::LifeForManaAbility" => {
            *value = node!({"LifeForManaAction": value["LifeForManaAbility"]});
            let source = format!("{path}/LifeForManaAbility");
            return Ok(vec![Region {
                source: source.clone(),
                moves: vec![(source, format!("{path}/LifeForManaAction"))],
            }]);
        }
        "Operation::AllocateObjectPayments" => {
            value["args"]["controllers_only"] = node!(false);
        }
        "EventChange::ReplaceMana"
        | "EventChange::ReplaceColoredMana"
        | "EventChange::ReplaceManaColor" => return Ok(vec![mana(owner, value, path)]),
        _ => {}
    }
    Ok(vec![])
}

fn permission(owner: &str, value: &mut Value, path: &str) -> Result<Region, String> {
    let variant = owner.strip_prefix("PlayerRule::").unwrap();
    let source = format!("{path}/{variant}");
    let target = format!("{path}/PlayPermission");
    let old = &value[variant];
    let mut permission = old["permission"]["PlayPermission"].clone();
    if !permission.is_object() {
        return Err("play terms require an underlying play permission".into());
    }
    let mut moves = vec![(
        format!("{source}/permission/PlayPermission"),
        target.clone(),
    )];
    if variant == "PlayPermissionWithCounterPayment" {
        if !permission["counter_payment"].is_null() {
            return Err("duplicate counter payment".into());
        }
        let fields = [
            "sources",
            "counter",
            "spend_as",
            "minimum_counter_use",
            "ordinary_mana_may_supplement",
        ];
        let mut payment = crate::value::Map::new();
        for field in fields {
            payment.insert(field.into(), old[field].clone());
            moves.push((
                format!("{source}/{field}"),
                format!("{target}/counter_payment/{field}"),
            ));
        }
        permission["counter_payment"] = Value::Object(payment);
    } else {
        if !permission["terms"].is_null() {
            return Err("nested play terms cannot be combined".into());
        }
        permission["terms"] = old["terms"].clone();
        moves.push((format!("{source}/terms"), format!("{target}/terms")));
        if variant == "PlayPermissionWithCastEffects" {
            permission["cast_effects"] = old["effects"].clone();
            moves.push((
                format!("{source}/effects"),
                format!("{target}/cast_effects"),
            ));
        }
    }
    *value = node!({"PlayPermission": permission});
    Ok(Region { source, moves })
}

fn mana(owner: &str, value: &mut Value, path: &str) -> Region {
    let variant = owner.strip_prefix("EventChange::").unwrap();
    let source = format!("{path}/{variant}");
    let (units, replacement, moves) = if variant == "ReplaceManaColor" {
        (
            node!({"Color": value[variant]["from"]}),
            node!({"Color": value[variant]["to"]}),
            vec![],
        )
    } else {
        (
            node!(if variant == "ReplaceMana" {
                "All"
            } else {
                "Colored"
            }),
            node!({"Production": value[variant]}),
            vec![(
                source.clone(),
                format!("{path}/ReplaceMana/replacement/Production"),
            )],
        )
    };
    *value = node!({"ReplaceMana": {"units": units, "replacement": replacement}});
    Region { source, moves }
}
