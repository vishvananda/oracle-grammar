//! Schema-238 upgrades for creature subtype edits, base stats and damage.
use super::{entry_payloads::Region, *};

pub(super) fn variant(owner: &str, value: &mut Value, path: &str) -> Result<Vec<Region>, String> {
    match owner {
        "Change::CreatureTypes" => {
            let args = &value["args"];
            let types = &args["types"];
            *value = if types == "All" {
                node!({"kind":"AllCreatureTypes"})
            } else if args["mode"] == "Add" {
                node!({"kind":"Subtypes","args":{"Add":types["Listed"]}})
            } else {
                node!({"kind":"Subtypes","args":{"Replace":{"Creature":types["Listed"]}}})
            };
        }
        "Change::SetPower" | "Change::SetToughness" => {
            let stat = value["args"].take();
            let field = if owner == "Change::SetPower" {
                "power"
            } else {
                "toughness"
            };
            *value = node!({"kind":"SetBasePowerToughness","args":{"power":null,"toughness":null}});
            value["args"][field] = stat;
            let source = format!("{path}/args");
            return Ok(vec![Region {
                moves: vec![(source.clone(), format!("{source}/{field}"))],
                source,
            }]);
        }
        "EventChange::PreventDamage" => *value = node!({"PreventDamage":"All"}),
        "EventChange::PreventSomeDamage" => {
            return Ok(limited(value, path, "PreventSomeDamage", "UpTo"));
        }
        "EventChange::PreventAllButDamage" => {
            return Ok(limited(value, path, "PreventAllButDamage", "AllBut"));
        }
        "EventChange::RedirectDamage" | "EventChange::RedirectSomeDamage" => {
            return Ok(redirect(
                value,
                path,
                owner == "EventChange::RedirectSomeDamage",
            ));
        }
        "Operation::DealDamage" => {
            value["args"]["additional"] = node!([]);
            value["args"]["rider"] = Value::Null;
        }
        "Operation::DealDamageWith" => {
            value["kind"] = node!("DealDamage");
            value["args"]["additional"] = node!([]);
            value["args"]["preventable"] = node!(true);
        }
        "Operation::DealDamageParts" => return multipart(value, path),
        _ => {}
    }
    Ok(vec![])
}

fn limited(value: &mut Value, path: &str, old: &str, mode: &str) -> Vec<Region> {
    let amount = value[old].take();
    *value = node!({"PreventDamage":{}});
    value["PreventDamage"][mode] = amount;
    let source = format!("{path}/{old}");
    vec![Region {
        moves: vec![(source.clone(), format!("{path}/PreventDamage/{mode}"))],
        source,
    }]
}

fn redirect(value: &mut Value, path: &str, partial: bool) -> Vec<Region> {
    let key = if partial {
        "RedirectSomeDamage"
    } else {
        "RedirectDamage"
    };
    let source = format!("{path}/{key}");
    let output = format!("{path}/RedirectDamage");
    let args = &value[key];
    let recipients = format!("{output}/recipients");
    let moves = if partial {
        let amount = format!("{output}/amount/UpTo");
        *value = node!({"RedirectDamage":{"recipients":args[1],"amount":{"UpTo":args[0]}}});
        vec![
            (format!("{source}/0"), amount),
            (format!("{source}/1"), recipients),
        ]
    } else {
        *value = node!({"RedirectDamage":{"recipients":args,"amount":"All"}});
        vec![(source.clone(), recipients)]
    };
    vec![Region { source, moves }]
}

fn multipart(value: &mut Value, path: &str) -> Result<Vec<Region>, String> {
    let args = &mut value["args"];
    let Value::Array(parts) = args["parts"].take() else {
        return Err("expected legacy damage parts".into());
    };
    let mut parts = parts.into_iter();
    let first = parts
        .next()
        .ok_or("legacy damage requires at least one part")?;
    let additional: Vec<_> = parts
        .map(|mut part| {
            if part.get("rider").is_none() {
                part["rider"] = Value::Null;
            }
            part
        })
        .collect();
    let source = format!("{path}/args/parts");
    let mut moves: Vec<_> = ["recipients", "amount"]
        .into_iter()
        .map(|field| {
            (
                format!("{source}/0/{field}"),
                format!("{path}/args/{field}"),
            )
        })
        .collect();
    moves.extend((0..additional.len()).map(|i| {
        (
            format!("{source}/{}", i + 1),
            format!("{path}/args/additional/{i}"),
        )
    }));
    *value = node!({"kind":"DealDamage","args":{
        "source":args["source"], "recipients":first["recipients"], "amount":first["amount"],
        "rider":first["rider"], "additional":additional, "preventable":args["preventable"]
    }});
    Ok(vec![Region { source, moves }])
}
