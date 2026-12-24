//! Cards that may be played from exile were put there.
use crate::model::value::Value;
use std::collections::BTreeMap;

/// "Put the top two cards of your library into your graveyard. You may play those cards": the
/// permission reaches into exile, and the step it points at left the cards in another zone.
pub(super) fn reaches_elsewhere(ability: &Value) -> bool {
    let mut left = BTreeMap::new();
    where_left(ability, &mut left);
    points_at(ability, &left)
}

/// For each result, whether the step with that number left cards in exile, or somewhere unsaid.
fn where_left(value: &Value, left: &mut BTreeMap<u64, bool>) {
    if value["kind"] == "Effect"
        && let Some(result) = value["args"]["result"].as_u64()
    {
        let operation = &value["args"]["operation"];
        let zone = match operation["kind"].as_str() {
            Some("Move") => super::movement::zone(&operation["args"]["destination"]),
            Some("Discard") => Some("Graveyard"),
            _ => None,
        };
        *left.entry(result).or_default() |= zone.is_none_or(|zone| zone == "Exile");
    }
    for child in children(value).filter(|child| !numbers_its_own(child)) {
        where_left(child, left);
    }
}

fn points_at(value: &Value, left: &BTreeMap<u64, bool>) -> bool {
    let permission = &value["PlayPermission"];
    let cards = &permission["cards"];
    let elsewhere = cards["kind"] == "Transition"
        && permission["origins"]
            .as_array()
            .is_some_and(|zones| zones.iter().all(|zone| zone == "Exile"))
        && cards["args"]["result"]
            .as_u64()
            .is_some_and(|result| left.get(&result) == Some(&false));
    elsewhere
        || children(value).any(|child| {
            if numbers_its_own(child) {
                reaches_elsewhere(child)
            } else {
                points_at(child, left)
            }
        })
}

/// A quoted ability counts its own steps from the first.
fn numbers_its_own(value: &Value) -> bool {
    matches!(
        value["kind"].as_str(),
        Some("Spell" | "Activated" | "Triggered")
    )
}

fn children(value: &Value) -> Box<dyn Iterator<Item = &Value> + '_> {
    match value {
        Value::Object(object) => Box::new(object.values()),
        Value::Array(items) => Box::new(items.iter()),
        _ => Box::new(std::iter::empty()),
    }
}
