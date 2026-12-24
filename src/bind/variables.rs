//! Entry X and independent ability definitions are distinct lexical values.
use super::{ability_kind, events, holder, payments};
use crate::model::ir::EventSpec;
use crate::model::value::{Value, node};
use crate::traverse::{Boundary, Visit, boundary, rewrite};

pub(super) fn entry(mut ability: &Value) -> bool {
    while matches!(ability_kind(ability), Some("Scoped" | "WithPresentation")) {
        ability = &ability["args"]["ability"];
    }
    if ability["args"]["active"] == "SourceEntering" {
        return true;
    }
    if ability_kind(ability) != Some("Triggered") {
        return false;
    }
    let mut event = &ability["args"]["event"];
    while let Some(inner) = events::inner(event) {
        event = inner;
    }
    event["ZoneChange"]["to"] == "Battlefield" && holder::self_event(event, 0)
}

/// A standalone choice to pay X in an entry trigger can inherit a cast
/// amount only when the source supplies one (CR 107.3f, 107.3m). Keep the
/// external-characteristics case and printed casting alternatives available.
pub(crate) fn validate_source_payments(
    abilities: &Value,
    mana: Option<&[crate::model::ir::ManaSymbol]>,
) -> Result<(), String> {
    if mana.is_none_or(|cost| {
        cost.iter()
            .any(|symbol| matches!(symbol, crate::model::ir::ManaSymbol::X))
    }) {
        return Ok(());
    }
    let Some(abilities) = abilities.as_array() else {
        return Ok(());
    };
    let core = abilities.iter().map(super::presentation::core);
    if core.clone().any(|ability| {
        matches!(
            ability_kind(ability),
            Some("Casting" | "CostBranch" | "CostOptions" | "Spree" | "Prototype" | "Conditional")
        ) || ability["kind"] == "Mechanic" && payments::declared(&ability["args"]["cost"])
    }) {
        return Ok(());
    }
    if core.filter(|ability| entry(ability)).any(inherited_choice) {
        return Err("the source has no announced cast X for this optional payment".into());
    }
    Ok(())
}

fn inherited_choice(ability: &Value) -> bool {
    let instructions = &ability["args"]["body"]["instructions"];
    instructions.as_array().is_some_and(|items| {
        items.windows(2).any(|pair| {
            let effect = &pair[0]["args"];
            let operation = &effect["operation"];
            pair[0]["kind"] == "Effect"
                && operation["kind"] == "PayCost"
                && operation["args"]["optional"] == true
                && pair[1]["kind"] == "If"
                && pair[1]["args"]["condition"]["kind"] == "PaymentChosen"
                && pair[1]["args"]["condition"]["args"] == effect["result"]
                && operation["args"]["cost"]["parts"]
                    .as_array()
                    .is_some_and(|parts| {
                        parts.iter().any(|part| {
                            let x = &part["ManaWithX"]["x"];
                            x["kind"] == "CastX" && x["args"]["kind"] == "Source"
                        })
                    })
        })
    })
}

/// Published event binding semantics prove that every matched event exposes
/// the X chosen for its cycling activation. Unknown/mixed events do not prove it.
pub(super) fn activation(ability: &Value) -> bool {
    let mut ability = ability;
    while matches!(ability_kind(ability), Some("Scoped" | "WithPresentation")) {
        ability = &ability["args"]["ability"];
    }
    if ability_kind(ability) != Some("Triggered") {
        return false;
    }
    let event = &ability["args"]["event"];
    if crate::functions::branch_bounds(event).is_err() {
        return false;
    }
    crate::model::value::from_value::<EventSpec>(&event)
        .is_ok_and(|event| crate::model::semantics::event_bindings(&event).activation_x)
}

pub(super) fn bind(ability: &mut Value) -> Result<(), String> {
    cast_spell_counter_amount(ability);
    transform(ability, false)
}

// CR 107.3e: the only X in this one counter instruction is the one
// defined by the triggering spell's explicitly matched mana cost.
fn cast_spell_counter_amount(ability: &mut Value) {
    if ability["kind"] != "Triggered" {
        return;
    }
    let args = &mut ability["args"];
    let event = &args["event"]["NthEachTurn"]["event"]["Spell"];
    if event["event"] != "Cast"
        || event["spells"]["kind"] != "State"
        || event["spells"]["args"] != "HasX"
    {
        return;
    }
    let Some([effect]) = args["body"]["instructions"]
        .as_array_mut()
        .map(Vec::as_mut_slice)
    else {
        return;
    };
    if effect["kind"] != "Effect" {
        return;
    }
    let operation = &mut effect["args"]["operation"];
    if operation["kind"] != "PutCounters" {
        return;
    }
    let Some([placement]) = operation["args"]["placements"]
        .as_array_mut()
        .map(Vec::as_mut_slice)
    else {
        return;
    };
    let recipients = &placement["recipients"];
    if recipients["kind"] == "Objects"
        && recipients["args"]["kind"] == "One"
        && recipients["args"]["args"]["kind"] == "Source"
        && crate::functions::is_x(&placement["amount"])
    {
        placement["amount"] = node!({"kind":"ObjectProperty","args":{
            "object":{"kind":"EventSubject"}, "property":"SpellX", "information":"CurrentOrLastKnown"
        }});
    }
}

pub(super) fn surface(ability: &mut Value) -> Result<(), String> {
    transform(ability, true)
}

/// A self-entry trigger may name its source's cast X as the entering event's
/// subject's, since that subject is the source. This surface names it as the
/// source's in the announcement and body, up to any trigger the body creates
/// with an event of its own, or is `None` when neither names such an X.
pub(super) fn subject_x_surface(ability: &Value) -> Option<Value> {
    if ability_kind(ability) != Some("Triggered") || !entry(ability) {
        return None;
    }
    let subject_x = node!({"kind": "CastX", "args": {"kind": "EventSubject"}});
    let source_x = node!({"kind": "CastX", "args": {"kind": "Source"}});
    let mut view = ability.clone();
    let mut changed = false;
    for part in ["announcement", "body"] {
        rewrite(&mut view["args"][part], &mut |node| {
            if *node == subject_x {
                node.clone_from(&source_x);
                changed = true;
                return Visit::Skip;
            }
            let creates = matches!(
                ability_kind(node),
                Some("CreateTrigger" | "CreateDelayedTrigger")
            );
            if creates || boundary(node) == Boundary::Ability {
                Visit::Skip
            } else {
                Visit::Children
            }
        });
    }
    if !changed {
        return None;
    }
    surface(&mut view).ok()?;
    Some(view)
}

/// "When you cast this spell": the X in its effect is the X of that spell.
fn own_cast(mut ability: &Value) -> bool {
    while matches!(ability_kind(ability), Some("Scoped" | "WithPresentation")) {
        ability = &ability["args"]["ability"];
    }
    let spell = &ability["args"]["event"]["Spell"];
    ability_kind(ability) == Some("Triggered")
        && spell["event"] == "Cast"
        && spell["spells"] == node!({"kind":"SameObject", "args":{"kind":"Source"}})
}

fn own_spell_x() -> Value {
    node!({"kind":"ObjectProperty", "args":{
        "object":{"kind":"Source"}, "property":"SpellX", "information":"CurrentOrLastKnown"
    }})
}

/// The same trigger with its spell's X spelled as a plain X, or `None` when it names none.
/// "Half X" keeps its own words: a plain X there would read "X, where X is half X".
pub(super) fn own_cast_x_surface(ability: &Value) -> Option<Value> {
    if !own_cast(ability) {
        return None;
    }
    let own = own_spell_x();
    let mut view = ability.clone();
    let mut changed = false;
    rewrite(&mut view, &mut |node| {
        if *node == own {
            *node = node!({"kind":"AnnouncedX"});
            changed = true;
            return Visit::Skip;
        }
        if ability_kind(node) == Some("Divide") {
            return Visit::Skip;
        }
        Visit::Children
    });
    changed.then_some(view)
}

fn transform(ability: &mut Value, inverse: bool) -> Result<(), String> {
    let origin = if entry(ability) {
        Origin::Cast
    } else if own_cast(ability) {
        Origin::OwnCast
    } else {
        Origin::Unbound
    };
    walk(
        ability,
        Context {
            origin,
            abilities: false,
            activation_x: false,
        },
        inverse,
    )
}

#[derive(Clone, Copy)]
enum Origin {
    Unbound,
    Cast,
    /// The trigger resolves while its own spell is still on the stack.
    OwnCast,
    /// CR 107.3j: gained abilities define their own X, otherwise it is zero.
    Gained,
}

#[derive(Clone, Copy)]
struct Context {
    origin: Origin,
    /// The nearest independently matched event owns this activation value.
    activation_x: bool,
    /// This object is the payload of a token recipe or CreateEmblem.
    abilities: bool,
}

fn number(origin: Origin) -> Option<Value> {
    match origin {
        Origin::Unbound => None,
        Origin::Cast => Some(node!({"kind":"CastX", "args":{"kind":"Source"}})),
        Origin::OwnCast => Some(own_spell_x()),
        Origin::Gained => Some(node!({"kind":"Constant", "args":0})),
    }
}

fn shadowed(value: &Value) -> bool {
    matches!(
        ability_kind(value),
        Some("Activated" | "Spell" | "Mechanic" | "Casting")
    ) && payments::declared(&value["args"]["cost"])
}

/// Local payment choices have already become BoundValue before this pass.
/// Fresh definitions never inherit X just because their creator used X.
fn walk(value: &mut Value, mut context: Context, inverse: bool) -> Result<(), String> {
    match ability_kind(value) {
        Some("Triggered") => {
            context.activation_x = activation(value);
            if context.activation_x {
                crate::functions::branch_bounds(value)?;
            }
        }
        Some(
            "Spell"
            | "Activated"
            | "Static"
            | "Replacement"
            | "Casting"
            | "Mechanic"
            | "CreateTrigger"
            | "CreateDelayedTrigger"
            | "ReflexiveTrigger"
            | "CreateReplacement",
        ) => {
            context.activation_x = false;
        }
        _ => {}
    }
    if context.activation_x {
        if !inverse && crate::functions::is_x(value) {
            *value = node!({"kind":"EventActivationX"});
            return Ok(());
        }
        if inverse && *value == node!({"kind":"EventActivationX"}) {
            *value = node!({"kind":"AnnouncedX"});
            return Ok(());
        }
    }
    if shadowed(value) {
        context.origin = Origin::Unbound;
    }
    if !inverse && crate::functions::is_x(value) {
        if let Some(number) = number(context.origin) {
            *value = number;
        }
        return Ok(());
    }
    if inverse
        && matches!(context.origin, Origin::Cast)
        && *value == node!({"kind":"CastX", "args":{"kind":"Source"}})
    {
        *value = node!({"kind":"AnnouncedX"});
        return Ok(());
    }
    // Announced-cost readings spend an inherited value. Chosen payment costs
    // already use ManaWithX{x:null}, with BoundValue uses in their continuation.
    if !inverse
        && let Some(mana) = value.get("Mana").and_then(Value::as_array)
        && mana.iter().any(|symbol| symbol == "X")
        && !matches!(context.origin, Origin::OwnCast)
        && let Some(number) = number(context.origin)
    {
        *value = if matches!(context.origin, Origin::Gained) {
            let mana: Vec<_> = mana
                .iter()
                .map(|symbol| {
                    if symbol == "X" {
                        node!({"Generic":0})
                    } else {
                        symbol.clone()
                    }
                })
                .collect();
            node!({"Mana":mana})
        } else {
            node!({"ManaWithX":{"mana":mana,"x":number}})
        };
        return Ok(());
    }
    if inverse
        && let Some(part) = value.get("ManaWithX")
        && matches!(context.origin, Origin::Cast)
        && part["x"] == node!({"kind":"CastX", "args":{"kind":"Source"}})
    {
        *value = node!({"Mana":part["mana"]});
        return Ok(());
    }
    let grant = matches!(ability_kind(value), Some("GrantAbility"));
    let emblem = ability_kind(value) == Some("CreateEmblem");
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                let mut next = Context {
                    abilities: key == "Defined" || emblem && key == "args",
                    ..context
                };
                if grant && key == "args" {
                    next.origin = Origin::Gained;
                    next.activation_x = false;
                } else if context.abilities && key == "abilities" {
                    next.origin = Origin::Unbound;
                    next.activation_x = false;
                }
                walk(child, next, inverse)?;
            }
        }
        Value::Array(items) => {
            for child in items {
                walk(child, context, inverse)?;
            }
        }
        _ => {}
    }
    // References and X are now concrete. Reuse this existing postorder walk;
    // unmarked abilities need no additional tree traversal.
    if !inverse && ability_kind(value) == Some("Triggered") {
        crate::functions::trigger_batches::finish(value)?;
    }
    Ok(())
}

#[cfg(test)]
mod cycling_tests {
    use super::*;

    fn cycling() -> Value {
        node!({"Discard":{"players":{"kind":"One","args":{"kind":"AbilityController"}},
            "cards":{"kind":"Any"},"source_only":true,"kind":"Cycling","grouping":"Card"}})
    }
    fn trigger(event: Value) -> Value {
        node!({"kind":"Triggered","args":{"event":event,
            "announcement":{"targets":[{"count":{"UpTo":{"kind":"AnnouncedX"}}}]},
            "body":{"amount":{"kind":"AnnouncedX"},"local":{"kind":"BoundValue","args":7},
                "holder":{"kind":"Source"},"creator":{"kind":"GrantingObject"}}}})
    }

    #[test]
    fn typed_cycling_event_owns_announcement_filter_and_body_values() {
        let mut value = trigger(cycling());
        value["args"]["announcement"]["filter"] =
            node!({"kind":"ManaValue","args":{"value":{"kind":"AnnouncedX"}}});
        let original = value.clone();
        assert!(activation(&value));
        bind(&mut value).unwrap();
        assert_eq!(
            value["args"]["announcement"]["targets"][0]["count"]["UpTo"],
            node!({"kind":"EventActivationX"})
        );
        assert_eq!(
            value["args"]["announcement"]["filter"]["args"]["value"],
            node!({"kind":"EventActivationX"})
        );
        assert_eq!(
            value["args"]["body"]["amount"],
            node!({"kind":"EventActivationX"})
        );
        assert_eq!(
            value["args"]["body"]["local"],
            original["args"]["body"]["local"]
        );
        assert_eq!(
            value["args"]["body"]["holder"],
            original["args"]["body"]["holder"]
        );
        assert_eq!(
            value["args"]["body"]["creator"],
            original["args"]["body"]["creator"]
        );
        surface(&mut value).unwrap();
        assert_eq!(value, original);
    }

    #[test]
    fn ordinary_discard_and_mixed_event_alternatives_do_not_own_activation_x() {
        let mut discard = cycling();
        discard["Discard"]["kind"] = node!("Any");
        for event in [discard.clone(), node!({"AnyOf":[cycling(),discard]})] {
            let mut value = trigger(event);
            let old = value.clone();
            assert!(!activation(&value));
            bind(&mut value).unwrap();
            assert_eq!(value, old);
        }
        let mut value = trigger(node!({"FirstEachTurn":cycling()}));
        assert!(activation(&value));
        bind(&mut value).unwrap();
        assert_eq!(
            value["args"]["body"]["amount"],
            node!({"kind":"EventActivationX"})
        );
    }

    #[test]
    fn fresh_ability_and_replacement_frames_reset_the_enclosing_activation_value() {
        for kind in [
            "Spell",
            "Activated",
            "Static",
            "Replacement",
            "CreateTrigger",
            "CreateDelayedTrigger",
            "ReflexiveTrigger",
            "CreateReplacement",
        ] {
            let mut value = trigger(cycling());
            value["args"]["body"]["child"] = node!({"kind":kind,"args":{
                "cost":{"parts":[{"Mana":["X"]}]},"amount":{"kind":"AnnouncedX"}
            }});
            bind(&mut value).unwrap();
            assert_eq!(
                value["args"]["body"]["amount"],
                node!({"kind":"EventActivationX"})
            );
            assert_eq!(
                value["args"]["body"]["child"]["args"]["amount"],
                node!({"kind":"AnnouncedX"}),
                "{kind}"
            );
            assert_eq!(
                value["args"]["body"]["child"]["args"]["cost"]["parts"],
                node!([{"Mana":["X"]}])
            );
        }
    }

    #[test]
    fn gained_cycling_trigger_establishes_its_own_event_but_token_abilities_do_not_inherit_it() {
        let mut gained = node!({"kind":"GrantAbility","args":trigger(cycling())});
        bind(&mut gained).unwrap();
        assert_eq!(
            gained["args"]["args"]["body"]["amount"],
            node!({"kind":"EventActivationX"})
        );
        let mut value = trigger(cycling());
        value["args"]["body"]["token"] = node!({"Defined":{"power_toughness":[{"kind":"AnnouncedX"},{"kind":"AnnouncedX"}],
            "abilities":[{"kind":"Activated","args":{"cost":{"parts":[{"Mana":["X"]}]},"amount":{"kind":"AnnouncedX"}}}]}});
        bind(&mut value).unwrap();
        let defined = &value["args"]["body"]["token"]["Defined"];
        assert_eq!(
            defined["power_toughness"],
            node!([{"kind":"EventActivationX"},{"kind":"EventActivationX"}])
        );
        assert_eq!(
            defined["abilities"][0]["args"]["amount"],
            node!({"kind":"AnnouncedX"})
        );
    }

    #[test]
    fn activation_proof_and_owned_transform_are_bounded() {
        let mut event = cycling();
        for _ in 0..130 {
            event = node!({"FirstEachTurn":event});
        }
        assert!(!activation(&trigger(event)));
        let mut value = trigger(cycling());
        value["args"]["body"]["oversized"] = node!(vec![0; 16_384]);
        assert!(bind(&mut value).is_err());
    }

    #[test]
    fn end_to_end_native_cycling_x_and_independent_announcements_preflight() {
        use crate::engine::canonical_abilities;
        let engine = crate::test_support::engine();
        let fixtures: Vec<Value> = serde_json::from_str(include_str!(
            "../../tests/fixtures/cycling-activation-x.json"
        ))
        .unwrap();
        for case in fixtures {
            let name = case["name"].as_str().unwrap();
            let parsed = engine.parse(name, case["text"].as_str().unwrap()).unwrap();
            assert_eq!(
                parsed.readings,
                vec![crate::bind::normal_form(&case["expected"])],
                "{name}"
            );
            if let Some(old) = case.get("rejected_reading") {
                assert!(
                    !parsed.readings.contains(&canonical_abilities(old).unwrap()),
                    "{name}: old announced X is not the cycling activation"
                );
            }
        }
    }

    #[test]
    fn end_to_end_cycling_event_x_inverse_preflight() {
        let engine = crate::test_support::engine();
        let family: Value =
            serde_json::from_str(include_str!("../../families/cycling-activation-x.json")).unwrap();
        for case in family["cases"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let text = case["text"].as_str().unwrap();
            let expected = crate::bind::normal_form(&case["expected"]);
            let trail = engine
                .trail_of(name, &expected, text)
                .unwrap()
                .expect("cycling activation X prints as lexical X");
            let printed = engine
                .print_trail(name, &expected, &trail)
                .unwrap()
                .expect("verified cycling inverse");
            assert_eq!(printed, text);
            assert!(
                engine
                    .parse(name, &printed)
                    .unwrap()
                    .readings
                    .contains(&expected)
            );
        }
    }
}
