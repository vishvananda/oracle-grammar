//! Simultaneous equal damage has one amount for disjoint recipient domains.
use crate::value::{Value, node};

fn same_snapshot(value: &Value) -> bool {
    if value["kind"] == "Constant" {
        return value["args"].is_i64();
    }
    let population = &value["args"];
    let zone = &population["args"];
    value["kind"] == "CountObjects"
        && population["kind"] == "Zone"
        && zone["scope"]["Shared"] == "Battlefield"
        && zone["kind"] == "Permanent"
        && matches!(
            zone["filter"]["kind"].as_str(),
            Some("Subtype" | "CardType")
        )
        && zone["filter"]["args"].is_string()
}

pub(super) fn equal_amounts(value: &mut Value) {
    let args = &value["args"];
    let Some([second]) = args["additional"].as_array().map(Vec::as_slice) else {
        return;
    };
    let amount = &args["amount"];
    if !args["rider"].is_null()
        || !second["rider"].is_null()
        || amount != &second["amount"]
        || !same_snapshot(amount)
    {
        return;
    }
    let (objects, players) = match (
        args["recipients"]["kind"].as_str(),
        second["recipients"]["kind"].as_str(),
    ) {
        (Some("Objects"), Some("Players")) => (&args["recipients"], &second["recipients"]),
        (Some("Players"), Some("Objects")) => (&second["recipients"], &args["recipients"]),
        _ => return,
    };
    if players["args"]["kind"] != "One" || players["args"]["args"]["kind"] != "AbilityController" {
        return;
    }
    *value = node!({"kind":"DealDamage","args":{
        "source":args["source"], "amount":amount, "rider":null, "additional":[], "preventable":args["preventable"],
        "recipients":{"kind":"Union","args":[objects,players]}
    }});
}
