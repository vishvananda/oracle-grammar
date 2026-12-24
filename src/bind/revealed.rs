//! What "that card" and "that permanent" can mean beside cards revealed from a library.
use crate::model::value::Value;

/// "When this creature enters, reveal cards until you reveal a Shrine card. You may put that card
/// onto the battlefield": the creature that entered is there already. And whatever such a reveal
/// is followed by, "it" and "that card" are the card revealed, never the object telling of it.
pub(super) fn moves_the_arrival(value: &Value) -> bool {
    let own = arrival_moved(value, true)
        || value["instructions"].as_array().is_some_and(|run| {
            run.windows(2).any(|pair| {
                pair[0]["args"]["operation"]["kind"] == "RevealUntil"
                    && finds(&pair[1], &|part| {
                        arrival_moved(part, false) || another_moved(part)
                    })
            })
        });
    own || match value {
        Value::Object(object) => object.values().any(moves_the_arrival),
        Value::Array(items) => items.iter().any(moves_the_arrival),
        _ => false,
    }
}

/// Whether this moves the permanent whose arrival triggered the ability, from the battlefield
/// and, when `back` is set, onto it.
fn arrival_moved(value: &Value, back: bool) -> bool {
    let args = &value["args"];
    let found = &args["objects"]["args"]["args"]["objects"];
    value["kind"] == "Move"
        && args["objects"]["kind"] == "One"
        && found["kind"] == "InZone"
        && found["args"]["zone"] == "Battlefield"
        && found["args"]["objects"]["args"]["kind"] == "EventDestination"
        && (!back || args["destination"].get("Battlefield").is_some())
}

/// Whether this moves the source or what its trigger saw, or puts the top card of a library into a graveyard. The cards
/// just revealed are still on top, so that would be one of them and not a card of its own.
fn another_moved(value: &Value) -> bool {
    let args = &value["args"];
    let objects = &args["objects"];
    value["kind"] == "Move"
        && match objects["kind"].as_str() {
            Some("One") => matches!(
                objects["args"]["kind"].as_str(),
                Some("Source" | "EventSubject")
            ),
            Some("Take") => {
                objects["args"]["from"] == "Top"
                    && args["destination"].get("OwnersGraveyard").is_some()
            }
            _ => false,
        }
}

/// "Reveal cards until you reveal a card that shares a card type with that permanent", in a spell
/// that has named no permanent: the spell is not one.
pub(super) fn compares_with_the_spell(ability: &Value) -> bool {
    ability["kind"] == "Spell"
        && finds(&ability["args"]["body"], &|part| {
            part["kind"] == "RevealUntil"
                && finds(&part["args"]["filter"], &|filter| {
                    filter["kind"] == "Shares" && filter["args"]["with"]["kind"] == "Source"
                })
        })
}

fn finds(value: &Value, wanted: &dyn Fn(&Value) -> bool) -> bool {
    wanted(value)
        || match value {
            Value::Object(object) => object.values().any(|value| finds(value, wanted)),
            Value::Array(items) => items.iter().any(|value| finds(value, wanted)),
            _ => false,
        }
}
