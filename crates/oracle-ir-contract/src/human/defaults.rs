//! Semantic defaults shared by the readable codec and the block editor.
use crate::value::{Value, node};
use crate::{ir::*, ir_schema::Ty};
pub fn type_value(name: &str) -> Option<Value> {
    Some(match name {
        "CoinProtocol" => node!("Called"),
        "CoinCountSource" => node!("Latest"),
        "ModeCount" => {
            node!({"minimum":{"kind":"Constant","args":1},"maximum":{"kind":"Constant","args":1}})
        }
        "ModeRules" => {
            node!({"repetition":"OnceEach","availability":"Any","surcharge":null,"targets":"MayShare","acceptance":"Required"})
        }
        "ModeMechanism" => node!({"Announced":{"chooser":"Controller","method":"PlayerChoice"}}),
        "ModeChooser" => node!("Controller"),
        "ModePicking" => node!("PlayerChoice"),
        "ModeRepetition" => node!("OnceEach"),
        "ModeAvailability" => node!("Any"),
        "ModeTargetPolicy" => node!("MayShare"),
        "ModeAcceptance" => node!("Required"),
        "Announcement" => node!({"targets":[],"modes":null}),
        "ActivationLimits" => crate::value::to_value(ActivationLimits::unrestricted()).unwrap(),
        "TriggerLimits" => node!({"per_turn":null,"total":null}),
        "EntrySpec" => {
            crate::value::to_value(crate::movement::legacy::EntrySpec::default()).unwrap()
        }
        "BattlefieldArrival" => crate::value::to_value(BattlefieldArrival::default()).unwrap(),
        "ExileArrival" => crate::value::to_value(ExileArrival::default()).unwrap(),
        "CardArrival" => crate::value::to_value(CardArrival::default()).unwrap(),
        "LibraryChooser" => node!("Owners"),
        "ExileVisibility" => node!("FaceUp"),
        "ConjurePosition" => node!("Random"),
        "MovementOrder" => node!("DestinationDefault"),
        "MovementTerms" => crate::value::to_value(MovementTerms::default()).unwrap(),
        _ => return None,
    })
}
pub fn field(owner: &str, key: &str, ty: &Ty) -> Option<Value> {
    if owner == "Expr::ObjectProperty" && key == "information" {
        return Some(node!("CurrentOrLastKnown"));
    }
    if owner == "Operation::Counter" && key == "destination" {
        return Some(
            crate::value::to_value(MovementDestination::OwnersGraveyard(CardArrival::default()))
                .unwrap(),
        );
    }
    if owner == "KeywordAction::Amass" && key == "creature_type" {
        return Some(node!("Zombie"));
    }
    if key == "schema_version" && matches!(owner, "Card" | "UnifiedCard") {
        return Some(node!(SCHEMA_VERSION));
    }
    if owner == "UnifiedCard" && key == "layout" {
        return Some(node!("Card"));
    }
    if owner == "TargetSpec" && key == "count" {
        return Some(node!({"Exactly":{"kind":"Constant","args":1}}));
    }
    if matches!(
        owner,
        "EntryState::Optional"
            | "BattlefieldState::Optional"
            | "ExileState::Optional"
            | "CardArrivalState::Optional"
    ) && key == "decider"
    {
        return Some(node!({"kind":"AbilityController"}));
    }
    if owner == "FaceDownAs" && key == "artifact" {
        return Some(node!(false));
    }
    if key == "preventable" {
        return Some(node!(true));
    }
    if key == "regeneration" && owner == "Operation::Destroy" {
        return Some(node!(true));
    }
    if ty == &Ty::Named("bool".into())
        && (matches!(owner, "EntrySpec" | "BattlefieldArrival")
            || owner == "ActivationLimits"
            || matches!(key, "face_down" | "random" | "into_exile"))
    {
        return Some(node!(false));
    }
    match ty {
        Ty::Vec(_) => Some(node!([])),
        Ty::Option(_) => Some(Value::Null),
        Ty::Named(n) => type_value(n),
        _ => None,
    }
}
