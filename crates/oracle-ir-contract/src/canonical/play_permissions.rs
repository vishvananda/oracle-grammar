//! A permission to play a set of cards includes both spells and lands.
use super::{trace, walk::lossless};
use crate::ir::Operation;
use crate::value::{Value, node};

fn permission(change: &Value) -> Option<&Value> {
    (change["kind"] == "PlayerRule")
        .then(|| change["args"].get("PlayPermission"))
        .flatten()
        .filter(|permission| plain(permission))
}

pub(super) fn plain(permission: &Value) -> bool {
    permission["terms"].is_null()
        && permission["cast_effects"].is_null()
        && permission["counter_payment"].is_null()
}

pub(super) fn join(effect: &mut Value, tracing: bool) {
    let args = &effect["args"];
    if args["affected"].get("Players").is_none() || args["evaluation"] != "LiveObjects" {
        return;
    }
    let Some([first, second]) = args["changes"].as_array().map(Vec::as_slice) else {
        return;
    };
    let (Some(land), Some(spell)) = (permission(first), permission(second)) else {
        return;
    };
    let pair = (land["action"].as_str(), spell["action"].as_str());
    if !matches!(
        pair,
        (Some("PlayLand"), Some("CastSpell")) | (Some("CastSpell"), Some("PlayLand"))
    ) || land["origins"] != node!(["Exile"])
        || spell["origins"] != node!(["Exile"])
        || land["filter"] != node!({"kind":"Any"})
        || spell["filter"] != land["filter"]
        || land["cards"]["kind"] != "Transition"
        || land["cards"]["args"]["phase"] != "After"
        || !trace::same(&land["cards"], &spell["cards"], tracing)
        || lossless::<Operation>(effect, tracing).is_none()
    {
        return;
    }
    let mut play = first.clone();
    let joined = &mut play["args"]["PlayPermission"];
    joined["action"] = node!("Either");
    trace::merge(&mut joined["cards"], &spell["cards"]);
    effect["args"]["changes"] = node!([play]);
}
