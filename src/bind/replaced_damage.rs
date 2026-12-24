//! What the damage a static ability replaces makes available to the words after it.

use super::events::inner;
use super::{Scope, node};
use crate::model::value::Value;

/// `It` and `that creature` name the object the damage would be dealt to, or else the
/// permanent that would deal it. Where either could be meant, or neither is there, those
/// words have nothing to name. They never fall back to the ability's own card, which has its
/// own words, nor does "that artifact" name what the event calls a creature.
pub(super) fn referents(event: &Value, scope: &mut Scope) {
    if let Some(inner) = inner(event) {
        return referents(inner, scope);
    }
    let damage = &event["Damage"];
    if damage.is_null() {
        return;
    }
    let subject = node!({"kind": "EventSubject"});
    if damage_to_self(event) {
        // `If damage would be dealt to this creature, put that many counters on it
        // instead`: the pronoun names the event's recipient; card words stay the card.
        scope.pronoun = Some(subject);
        return;
    }
    let sources = &damage["sources"];
    let recipients = damage["recipients"].get("Objects");
    if recipients.or(Some(sources)).is_some_and(is_source) {
        // Its own damage, to a player or from others: `by creatures blocking it`.
        return;
    }
    let recipients = recipients.filter(|_| damage["subject"] == "Recipient");
    let dealer = (damage["source_kind"] == "Permanent" && sources["kind"] != "Any")
        .then(|| node!({"kind": "Damage", "args": "Source"}));
    let named = match (recipients, dealer) {
        (Some(objects), None) => Some((subject, objects)),
        (Some(objects), Some(_)) if is_source(sources) => {
            scope.pronoun = Some(node!({"kind": "Source"}));
            Some((subject, objects))
        }
        (None, Some(dealer)) => Some((dealer, sources)),
        _ => None,
    };
    scope.objects.clear();
    if let Some((reference, filter)) = named {
        scope.objects.push(reference.clone());
        scope
            .references
            .push(super::qualified::event(reference, filter, false, false));
    }
    scope.named_object = scope.object();
    scope.only_said_nouns = true;
}

/// Damage from any source this object is dealt, with the recipient as the event's
/// subject. A source filter such as "by creatures blocking it" names this object.
fn damage_to_self(event: &Value) -> bool {
    if let Some(inner) = inner(event) {
        return damage_to_self(inner);
    }
    let damage = &event["Damage"];
    damage["subject"] == "Recipient"
        && damage["sources"]["kind"] == "Any"
        && is_source(&damage["recipients"]["Objects"])
}

/// Whether this is the ability's own card. Nothing comes before the event, so "it" and "that
/// creature" within it can only be that card too. The object it is attached to is not.
fn is_source(objects: &Value) -> bool {
    let object = &objects["args"];
    let refers_back = !object["$sym"].is_null() && object["args"][0]["kind"] != "AttachedTo";
    objects["kind"] == "SameObject" && (object["kind"] == "Source" || refers_back)
}
