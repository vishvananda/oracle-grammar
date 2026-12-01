//! Canonical forms for keyword actions and their object populations.
use crate::ir::Operand;
use crate::value::{Value, node};
use std::collections::HashSet;

fn objects(object: &Value, optional: Option<&HashSet<u64>>) -> Value {
    let args = &object["args"];
    let target = object["kind"] == "Target"
        && object.as_object().is_some_and(|fields| fields.len() == 2)
        && args.as_object().is_some_and(|fields| fields.len() == 2)
        && args["index"] == 0
        && super::trace::number(&args["slot"])
            .is_some_and(|slot| optional.is_some_and(|slots| slots.contains(&slot)));
    if target {
        node!({"kind":"Targets","args":args["slot"]})
    } else {
        node!({"kind":"One","args":object})
    }
}

pub(super) fn suspect(value: &mut Value, optional: Option<&HashSet<u64>>) {
    let Some(operation) = value.as_object().filter(|fields| fields.len() == 2) else {
        return;
    };
    let Some(args) = operation.get("args").and_then(Value::as_object) else {
        return;
    };
    let (Some(actor), Some(action)) = (args.get("actor"), args.get("action")) else {
        return;
    };
    if value["kind"] == "KeywordEach" {
        if args.len() == 3
            && action == "Suspect"
            && let Some(set) = args.get("objects")
            && set["kind"] == "One"
            && set.as_object().is_some_and(|fields| fields.len() == 2)
        {
            value["args"]["objects"] = objects(&set["args"], optional);
        }
        return;
    }
    if args.len() != 2 || !action.as_object().is_some_and(|fields| fields.len() == 1) {
        return;
    }
    let Some(fields) = action
        .get("Suspect")
        .and_then(Value::as_object)
        .filter(|fields| fields.len() == 1)
    else {
        return;
    };
    let Some(object) = fields.get("object") else {
        return;
    };
    // Move the same actor and object subtrees, including traced ID origins.
    // Unknown fields must remain invalid rather than disappearing in a rewrite.
    *value = node!({"kind":"KeywordEach","args":{
        "actor":actor,"action":"Suspect","objects":objects(object, optional)
    }});
}

/// Detaining the sole member of an explicit singleton detains that object once.
pub(super) fn detain_singleton(value: &mut Value) {
    let args = &value["args"];
    let objects = &args["objects"];
    if value["kind"] == "KeywordEach"
        && value.as_object().is_some_and(|fields| fields.len() == 2)
        && args.as_object().is_some_and(|fields| fields.len() == 3)
        && args["action"] == "Detain"
        && objects["kind"] == "One"
        && objects.as_object().is_some_and(|fields| fields.len() == 2)
        && let (Some(actor), Some(object)) = (args.get("actor"), objects.get("args"))
    {
        *value = node!({"kind":"Keyword","args":{
            "actor":actor,"action":{"Detain":{"object":object}}
        }});
    }
}

/// Normalize goading the one possible member of an announced slot.
/// The announcement still determines whether choosing that member is optional.
pub(super) fn goad_target(value: &mut Value, battlefield_singletons: &HashSet<u64>) {
    let args = &value["args"];
    let action = &args["action"];
    if value["kind"] != "KeywordEach"
        || !value.as_object().is_some_and(|fields| fields.len() == 2)
        || !args.as_object().is_some_and(|fields| fields.len() == 3)
        || !action.as_object().is_some_and(|fields| fields.len() == 1)
    {
        return;
    }
    let Some(goad) = action.get("Goad").and_then(Value::as_object) else {
        return;
    };
    if !(goad.is_empty() || (goad.len() == 1 && goad.get("until").is_some_and(Value::is_null))) {
        return;
    }
    let set = &args["objects"];
    if !set.as_object().is_some_and(|fields| fields.len() == 2) {
        return;
    }
    let slot = match set["kind"].as_str() {
        Some("Targets") => set.get("args"),
        Some("One") => {
            let object = &set["args"];
            let target = &object["args"];
            if object["kind"] != "Target"
                || !object.as_object().is_some_and(|fields| fields.len() == 2)
                || !target.as_object().is_some_and(|fields| fields.len() == 2)
                || target["index"] != 0
            {
                return;
            }
            target.get("slot")
        }
        _ => return,
    };
    if let (Some(actor), Some(slot)) = (args.get("actor"), slot)
        && super::trace::number(slot).is_some_and(|id| battlefield_singletons.contains(&id))
    {
        *value = node!({"kind":"Keyword","args":{
            "actor":actor,"action":{"Goad":{"object":{"kind":"Target","args":{"slot":slot,"index":0}}}}
        }});
    }
}

/// Each villainous option is one program, including the legacy single-item list.
pub(super) fn villainous_options(value: &mut Value, tracing: bool) {
    let args = &mut value["args"];
    if args["villainous"] != true {
        return;
    }
    let Some(options) = args["options"]
        .as_array_mut()
        .filter(|options| options.len() == 2)
    else {
        return;
    };
    for option in options {
        if option["kind"] != "List" {
            continue;
        }
        let Some(Operand::List(children)) = super::walk::lossless(option, tracing) else {
            continue;
        };
        if matches!(children.as_slice(), [Operand::Program(_)]) {
            *option = option["args"][0].take();
        }
    }
}

/// A lone conditional static granting Flash to its own source spells exactly
/// that source's conditional Flash. Other affected objects and changes retain
/// the ordinary conditional static, including explicitly named creators.
pub(super) fn conditional_flash(value: &mut Value) {
    if value["kind"] != "Conditional"
        || !value.as_object().is_some_and(|fields| fields.len() == 2)
        || !value["args"]
            .as_object()
            .is_some_and(|args| args.len() == 3)
        || value["args"]["otherwise"] != node!([])
        || value["args"]["condition"].is_null()
        || value["args"]["then"]
            != node!([{ "kind":"Static", "args":{
                "kind":"Ordinary", "affected":{"Objects":{"kind":"One","args":{"kind":"Source"}}},
                "changes":[{"kind":"GrantKeyword","args":{"kind":"Flash"}}]
            }}])
    {
        return;
    }
    let condition = value["args"]["condition"].take();
    *value = node!({"kind":"FlashIf","args":condition});
}

/// A coordinated list of unqualified card types names the same source
/// restrictions as each of its alternatives. Keep the list representation
/// so other lists, such as "hexproof from each color" (CR 702.11g), retain
/// their independently declared qualities.
pub(super) fn hexproof_object_qualities(value: &mut Value, tracing: bool) {
    let card_type = |filter: &Value| {
        filter["kind"] == "CardType"
            && filter["args"].is_string()
            && filter.as_object().is_some_and(|fields| fields.len() == 2)
    };
    let unqualified = |objects: &Value| {
        objects["kind"] == "Any" && objects.as_object().is_some_and(|fields| fields.len() == 2)
    };
    let mut filters = if let Some(qualities) = value["args"]["Each"].as_array() {
        if !(2..=64).contains(&qualities.len())
            || !qualities.iter().all(|quality| {
                quality.as_object().is_some_and(|fields| fields.len() == 1)
                    && unqualified(&quality["Objects"])
                    && card_type(&quality["Objects"]["filter"])
            })
        {
            return;
        }
        qualities
            .iter()
            .map(|quality| quality["Objects"]["filter"].clone())
            .collect::<Vec<_>>()
    } else {
        let source = &value["args"]["Objects"];
        let filter = &source["filter"];
        let Some(filters) = filter["args"]
            .as_array()
            .filter(|filters| (2..=64).contains(&filters.len()))
        else {
            return;
        };
        if !unqualified(source) || filter["kind"] != "AnyOf" || !filters.iter().all(card_type) {
            return;
        }
        filters.clone()
    };
    filters.sort_by(|a, b| super::trace::compare(a, b, tracing));
    if filters
        .windows(2)
        .any(|pair| super::trace::same(&pair[0], &pair[1], tracing))
    {
        return;
    }
    value["args"] = node!({"Each": filters.into_iter().map(|part| {
        node!({"Objects":{"kind":"Any","filter":part}})
    }).collect::<Vec<_>>()});
}

/// A singleton activated-ability selector is one kind. The top-card population
/// stays a live query owned by the same static condition.
pub(super) fn top_ability_kinds(value: &mut Value) {
    if !super::observed_top::one_library_top(&value["args"]["objects"]) {
        return;
    }
    let kinds = &mut value["args"]["kinds"];
    if kinds["kind"] != "List" {
        return;
    }
    let Some([only]) = kinds["args"].as_array_mut().map(Vec::as_mut_slice) else {
        return;
    };
    if only
        == &node!({"kind":"Term","args":{
            "family":"CheckHasable","form":"ActivatedAbility","operands":[]
        }})
    {
        *kinds = only.take();
    }
}

/// Turn the one card named by a linked exile query face up once.
pub(super) fn turn_linked_face_up(value: &mut Value) {
    let args = &value["args"];
    let Some(object) = args["action"]
        .get("TurnFaceUp")
        .and_then(|action| action.get("object"))
    else {
        return;
    };
    if value
        != &node!({"kind":"Keyword","args":{
            "actor":{"kind":"One","args":{"kind":"AbilityController"}},
            "action":{"TurnFaceUp":{"object":object}}
        }})
        || object
            != &node!({
                "kind":"Query",
                "args":{"index":0,"objects":{
                    "kind":"Zone",
                    "args":{"scope":{"Shared":"Exile"},"kind":"Card","filter":{
                        "kind":"ExiledWith","args":{"kind":"Source"}
                    }}
                }}
            })
    {
        return;
    }
    *value = node!({"kind":"KeywordEach","args":{
        "actor":args["actor"],"action":"TurnFaceUp","objects":{"kind":"One","args":object}
    }});
}

/// A test of the same status is redundant when its sole action removes it.
/// Other tests, actions, and branches retain their timing and subjects.
pub(super) fn guarded_unsuspect(value: &mut Value, tracing: bool) -> bool {
    let args = &value["args"];
    let test = &args["condition"];
    let Some([effect]) = args["then"]["instructions"].as_array().map(Vec::as_slice) else {
        return false;
    };
    let operation = &effect["args"]["operation"];
    let objects = &operation["args"]["objects"];
    if value["kind"] != "If"
        || test["kind"] != "ObjectMatches"
        || test["args"]["filter"] != node!({"kind":"State","args":"Suspected"})
        || args["otherwise"]["instructions"] != node!([])
        || effect["kind"] != "Effect"
        || operation["kind"] != "KeywordEach"
        || operation["args"]["action"] != "Unsuspect"
        || objects["kind"] != "One"
        || !super::trace::same(&test["args"]["object"], &objects["args"], tracing)
        || super::walk::lossless::<crate::ir::Instruction>(value, tracing).is_none()
    {
        return false;
    }
    *value = value["args"]["then"]["instructions"][0].take();
    true
}
