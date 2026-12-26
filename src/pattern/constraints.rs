//! Which bound references can satisfy a symbolic spelling operand.
use super::Pattern;
use crate::model::value::Value;

/// The targeting stack object is eligible only for a declared spell noun.
/// Other reference spellings keep their existing constraints and reparse guard.
pub(super) fn qualified_reference(args: &[Pattern], value: &Value) -> bool {
    refers_to("named_object", value)
        || value["kind"] == "EventStackObject"
            && matches!(args.first(), Some(Pattern::Value(Value::String(kind))) if kind == "Spell")
}

/// Symbols the pattern side does not constrain. The binder fills them going
/// forward. Going backward a wrong guess fails the reparse check.
pub(super) fn unconstrained(name: &str) -> bool {
    matches!(
        name,
        "next"
            | "coin_protocol"
            | "coin_receipt"
            | "slot"
            | "prior"
            | "mark"
            | "choice_mark"
            | "marked"
            | "back"
            | "announcement"
            | "share"
            | "cost_index"
            | "length"
            | "next_slot"
            | "last_slot"
            | "last_result"
            | "die_roll"
    )
}

/// Whether a word that refers back could stand for this value. Reparsing
/// decides between the ones that could. The mention that introduces a target
/// is not a reference: it has to print as the target.
pub(super) fn refers_to(name: &str, value: &Value) -> bool {
    let kind = value
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let introducing = value["args"]["slot"].get("$sym").is_some();
    match name {
        "self" => kind == "Source",
        // Naming a captured event can replace EventSubject with its known object.
        // The complete reparse proves that the candidate has that same event.
        "event_subject" => matches!(
            kind,
            "EventSubject" | "Source" | "GrantingObject" | "Target" | "Query" | "Result" | "Bound"
        ),
        "exiled_card_reference" => {
            let objects = &value["args"]["objects"];
            let exiled = &objects["args"]["objects"];
            match kind {
                "Result" => {
                    value["args"]["phase"] == "After"
                        && value["args"]["index"] == 0
                        && value["args"]["result"].is_u64()
                }
                // The card an exile-until stopped on; reparsing proves the producer.
                "Query" => {
                    value["args"]["index"] == 0
                        && match objects["kind"].as_str() {
                            Some("ExileUntilMatches") => objects["args"].is_u64(),
                            Some("Matching") => {
                                exiled["kind"] == "Transition"
                                    && exiled["args"]["phase"] == "After"
                                    && exiled["args"]["result"].is_u64()
                            }
                            _ => false,
                        }
                }
                _ => false,
            }
        }
        // The receipts `card_receipt` reads; reparsing proves the producer.
        "card_receipt" | "revealed_card_receipt" | "discarded_card_receipt" => {
            let objects = &value["args"]["objects"];
            let phase = &objects["args"]["phase"];
            let any = name == "card_receipt";
            match kind {
                "Target" => any && !introducing,
                "Result" if any => {
                    value["args"]["phase"] == "After"
                        && value["args"]["index"] == 0
                        && value["args"]["result"].is_u64()
                }
                "Query" => {
                    value["args"]["index"] == 0
                        && match objects["kind"].as_str() {
                            Some("Observed") => {
                                name != "discarded_card_receipt" && objects["args"].is_u64()
                            }
                            Some("Transition") => {
                                name != "revealed_card_receipt" && phase == "Before"
                            }
                            Some("CostObjects") => {
                                phase == "Before"
                                    && objects["args"]["view"] == "Inputs"
                                    && objects["args"]["payment"].get("Resolution").is_some()
                            }
                            _ => false,
                        }
                }
                _ => false,
            }
        }
        "drafted_reference" | "drafted_reference_explicit" => {
            kind == "Transition"
                && value["args"]["phase"] == "After"
                && value["args"]["result"].is_u64()
        }
        "control_other_count" => !introducing && matches!(kind, "Source" | "EventSubject"),
        "other_reference" | "another_target_reference" => {
            !introducing
                && matches!(
                    kind,
                    "Source"
                        | "Target"
                        | "EventSubject"
                        | "EventDestination"
                        | "Result"
                        | "Query"
                        | "Affected"
                        | "AttachedTo"
                )
        }
        "named_source" => matches!(kind, "Source" | "GrantingObject"),
        "sacrificed_object" => {
            let objects = &value["args"]["objects"];
            kind == "Query"
                && value["args"]["index"] == 0
                && objects["args"]["phase"] == "Before"
                && (objects["kind"] == "Transition"
                    || objects["kind"] == "CostObjects"
                        && objects["args"]["view"] == "Inputs"
                        && objects["args"]["payment"].get("Resolution").is_some())
        }
        "defending" => kind == "DefendingPlayerOf",
        "other_party" => matches!(kind, "AbilityController" | "EventSubject"),
        // "You" is never a player mentioned before, so no text could verify.
        "that_opponent" | "that_player_literal" if kind == "AbilityController" => false,
        // Only "that opponent" binds the opponent named by the target at
        // announcement after this spell has changed the target's controller.
        "that_player_literal" if kind == "AsOf" && value["args"]["moment"] == "ThisSpellCast" => {
            false
        }
        "that_opponent" | "that_player_literal" => {
            !introducing
                && crate::model::value::from_value::<crate::model::ir::PlayerRef>(&value).is_ok()
        }
        "that_player" if kind == "Acting" => true,
        "it" | "current_it" if kind == "Candidate" => true,
        "it" | "current_it" | "that_object" | "named_object" | "current_named_object"
            if kind == "AttachedTo" =>
        {
            true
        }
        "it"
        | "current_it"
        | "that_object"
        | "named_object"
        | "current_named_object"
        | "that_player" => {
            !introducing
                && matches!(
                    kind,
                    "Target"
                        | "EventSubject"
                        | "Source"
                        | "AbilityController"
                        | "DefendingPlayerOf"
                        | "Bound"
                        | "Result"
                        | "Query"
                        | "EventDestination"
                        | "Discarded"
                        | "Damage"
                        | "BlockPair"
                        | "ControllerOf"
                        | "OwnerOf"
                )
        }
        _ => false,
    }
}
