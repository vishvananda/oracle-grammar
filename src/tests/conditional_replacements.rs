//! Any replacement can wait for a condition or for a turn.
use super::*;
use crate::model::{ir::Characteristics, mtg_types::CardType};

const REPLACEMENTS: [&str; 9] = [
    "if you would gain life, you gain twice that much life instead.",
    "if you would gain life, you gain that much life plus 1 instead.",
    "if a creature you control would die, exile it instead.",
    "if a creature an opponent controls would die, exile it instead.",
    "if you would lose the game, draw a card instead.",
    "if you would draw a card, draw two cards instead.",
    "if a source would deal damage to you, prevent 1 of that damage.",
    "if one or more tokens would be created under your control, twice that many of those tokens \
     are created instead.",
    "if one or more +1/+1 counters would be put on a creature you control, twice that many +1/+1 \
     counters are put on it instead.",
];

fn only(text: &str) -> serde_json::Value {
    let context = Characteristics {
        card_types: vec![CardType::Enchantment],
        supertypes: Vec::new(),
        subtypes: Vec::new(),
        mana_cost: None,
        color_indicator: Vec::new(),
        power_toughness: None,
        loyalty: None,
        defense: None,
    };
    let readings = engine()
        .parse_card("Example", text, &context)
        .unwrap_or_else(|error| panic!("{text}: {error:?}"))
        .readings;
    assert_eq!(readings.len(), 1, "{text}");
    serde_json::to_value(&readings[0].abilities[0]).unwrap()
}

#[test]
fn any_replacement_can_wait_for_a_condition() {
    for replacement in REPLACEMENTS {
        let mut capital = replacement.to_owned();
        capital[..1].make_ascii_uppercase();
        let plain = only(&capital);
        assert_eq!(plain["kind"], "Replacement", "{capital}");
        for (lead, inside) in [
            (
                "As long as you control a Goblin",
                "while you control a Goblin",
            ),
            ("During your turn", "during your turn"),
        ] {
            let gated = only(&format!("{lead}, {replacement}"));
            assert_eq!(gated["kind"], "Conditional", "{lead}, {replacement}");
            assert_eq!(gated["args"]["then"][0], plain, "{lead}, {replacement}");
            let embedded = capital.replacen(',', &format!(" {inside},"), 1);
            assert_eq!(only(&embedded), gated, "{embedded}");
        }
    }
}

#[test]
fn a_duration_installs_the_same_event_and_program_until_expiry() {
    for replacement in REPLACEMENTS {
        let mut capital = replacement.to_owned();
        capital[..1].make_ascii_uppercase();
        let plain = compositional(&capital);
        let spell = compositional(&format!("Until end of turn, {replacement}"));
        assert_eq!(spell[0]["kind"], "Spell");
        let operation = &spell[0]["args"]["body"]["instructions"][0]["args"]["operation"];
        assert_eq!(operation["kind"], "CreateReplacement");
        let created = &operation["args"];
        assert_eq!(created["limit"], "UntilExpired");
        assert_eq!(created["duration"], "EndOfTurn");
        for key in ["event", "body"] {
            assert_eq!(created[key], plain[0]["args"][key], "{replacement}");
        }
    }
}

#[test]
fn life_gain_keeps_the_pending_amount_and_prints_the_edited_bonus() {
    let mut frame =
        compositional("If you would gain life, you gain that much life plus 1 instead.");
    let steps = &mut frame[0]["args"]["body"]["instructions"];
    assert_eq!(steps[0]["args"]["operation"]["args"]["change"], "Cancel");
    let gain = &mut steps[1]["args"]["operation"];
    assert_eq!(gain["kind"], "GainLife");
    let amount = &mut gain["args"]["amount"];
    assert_eq!(amount["kind"], "Add");
    assert_eq!(amount["args"][0]["kind"], "EventAmount");
    amount["args"][1]["args"] = node!(3);
    let text = printed_types(&frame, &["Enchantment"]);
    assert!(text.contains("plus 3"), "{text}");
}

#[test]
fn replacing_an_opponents_death_keeps_the_creature_and_token_creator_distinct() {
    let frame = compositional(
        "If a creature an opponent controls would die, exile it and create a Treasure token instead.",
    );
    let replacement = &frame[0]["args"];
    let objects = &replacement["event"]["ZoneChange"]["objects"];
    assert_eq!(objects["args"][1]["args"]["kind"], "OpponentsOf");
    let steps = &replacement["body"]["instructions"];
    assert_eq!(
        steps[0]["args"]["operation"]["args"]["change"]["SetDestination"],
        "Exile"
    );
    let create = &steps[1]["args"]["operation"];
    assert_eq!(create["kind"], "CreateTokens");
    assert_eq!(
        create["args"]["players"]["args"]["kind"],
        "AbilityController"
    );
}
