//! A hole a pattern names twice holds one value. Canonical IR gives each
//! definition nobody reads its own id, counting down from `u32::MAX`, so two
//! copies of one captured program differ in exactly those ids. They are still
//! the same capture; reparse proves whatever text prints from the first.
//! One sentence written for two triggers also binds its card per trigger: the
//! card each departure put in its own zone, or the discarded card where the
//! other trigger names the source itself. Those copies are the same capture too.

use crate::model::value::Value;

/// How deep two held values are compared before they count as different.
const DEPTH: usize = 128;

/// Whether `held` and `again` differ at most in the ids of unread results.
pub(super) fn same(held: &Value, again: &Value) -> bool {
    alike(held, again, DEPTH)
}

fn alike(held: &Value, again: &Value, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    if let (Some(left), Some(right)) = (incarnation(held), incarnation(again)) {
        return left == right;
    }
    match (held, again) {
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left.iter().all(|(key, value)| {
                    right.get(key).is_some_and(|other| {
                        key == "result" && unread(value) && unread(other)
                            || alike(value, other, depth)
                    })
                })
        }
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(value, other)| alike(value, other, depth))
        }
        _ => held == again,
    }
}

/// Which written card a per-trigger binding stands for: the card a departure
/// put into some zone, or this card, named as discarded or as the source.
fn incarnation(value: &Value) -> Option<u8> {
    let objects = &value["args"]["objects"];
    if value["kind"] == "Query"
        && value["args"]["index"] == 0
        && objects["kind"] == "InZone"
        && objects["args"]["objects"]["kind"] == "One"
        && objects["args"]["objects"]["args"]["kind"] == "EventDestination"
    {
        return Some(0);
    }
    match value.as_object()?.len() {
        1 if matches!(value["kind"].as_str(), Some("Source" | "Discarded")) => Some(1),
        _ => None,
    }
}

/// An id the canonical form gives a result nothing reads.
fn unread(id: &Value) -> bool {
    id.as_u64()
        .is_some_and(|id| id > u64::from(u32::MAX / 2) && id <= u64::from(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::value::node;

    fn draw(result: u64) -> Value {
        node!({"instructions":[{"kind":"Effect","args":{"result":result,
            "operation":{"kind":"Draw","args":{"amount":{"kind":"Constant","args":1}}}}}]})
    }

    #[test]
    fn copies_of_one_program_differ_only_in_unread_result_ids() {
        assert!(same(&draw(4_294_967_294), &draw(4_294_967_293)));
        assert!(!same(&draw(0), &draw(1)));
        assert!(!same(&draw(4_294_967_294), &draw(2)));
        let mut other = draw(4_294_967_293);
        other["instructions"][0]["args"]["operation"]["args"]["amount"]["args"] = node!(2);
        assert!(!same(&draw(4_294_967_294), &other));
    }

    #[test]
    fn per_trigger_bindings_of_one_card_are_one_capture() {
        let landed = |zone: &str| {
            node!({"kind":"Query","args":{"objects":{"kind":"InZone","args":{
                "objects":{"kind":"One","args":{"kind":"EventDestination"}},"zone":zone}},"index":0}})
        };
        assert!(same(&landed("Graveyard"), &landed("Exile")));
        assert!(same(
            &node!({"kind":"Discarded"}),
            &node!({"kind":"Source"})
        ));
        assert!(!same(&landed("Graveyard"), &node!({"kind":"Source"})));
        assert!(!same(
            &node!({"kind":"Source"}),
            &node!({"kind":"EventSubject"})
        ));
    }

    #[test]
    fn comparison_stops_at_its_depth_bound() {
        let mut deep = node!(1);
        for _ in 0..DEPTH {
            deep = node!([deep]);
        }
        assert!(!same(&deep, &deep.clone()));
    }
}
