//! Any replacement can wait for a condition or for a turn.
use super::*;
use crate::model::{ir::Characteristics, mtg_types::CardType};

const REPLACEMENTS: &[&str] = &[
    "if enchanted creature would be destroyed, regenerate it.",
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
    "if an opponent would lose life, they lose twice that much life instead.",
    "if a player would lose life, that player loses that much life plus 1 instead.",
    "if an opponent would gain life, that player gains no life instead.",
    "if a player would draw a card, that player draws two cards instead.",
    "if a creature you control would die, put two +1/+1 counters on it instead.",
    "if this creature would die, shuffle it into its owner's library instead.",
    "if a card would be put into an opponent's graveyard from anywhere, exile it instead.",
    "if you would discard a card, put it on top of your library instead.",
    "if a land you control would be tapped for mana, it produces twice as much of that mana instead.",
    "if you would create one or more tokens, create twice that many of those tokens instead.",
    "if an effect would create one or more tokens, it creates twice that many of those tokens instead.",
    "if you would flip a coin, instead flip two coins and ignore one.",
    "if each opponent would flip a coin, instead that player flips two coins and ignores one.",
    "if a player would flip a coin, instead that player flips two coins and ignores one.",
    "if you would roll one or more dice, instead roll that many dice plus one and ignore the lowest roll.",
    "if you would roll one or more planar dice, instead roll that many planar dice plus one and ignore one.",
    "if you would roll one or more six-sided dice, instead roll them and you may exchange one result with this creature's base power or base toughness.",
    "if a creature you control would explore, instead you scry 1, then that creature explores.",
    "if a creature you control would untap during your untap step, put two +1/+1 counters on it instead.",
    "if a Zombie you control would deal combat damage to a player, instead that player mills that many cards.",
    "if damage would be dealt to you, prevent that damage and draw a card.",
    "if you would create a Food token, instead create a Food token and a Treasure token.",
    "if you would copy a spell one or more times, instead copy it that many times plus an additional time. You may choose new targets for the additional copy.",
    "if a card would be put into an opponent's graveyard from anywhere, exile that card with an ice counter on it instead.",
    "if this creature would die, put it on the bottom of its owner's library instead.",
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
    for &replacement in REPLACEMENTS {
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
    for &replacement in REPLACEMENTS {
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
fn regeneration_follows_the_object_facing_destruction() {
    let mut host = compositional("If enchanted creature would be destroyed, regenerate it.");
    let args = &mut host[0]["args"];
    let event = &mut args["event"]["Object"];
    assert_eq!(event["event"], "Destroyed");
    assert_eq!(event["objects"]["kind"], "SameObject");
    assert_eq!(event["objects"]["args"]["kind"], "AttachedTo");
    let op = &args["body"]["instructions"][0]["args"]["operation"];
    assert_eq!(op["kind"], "CreateRegenerationShields");
    assert_eq!(
        op["args"]["objects"],
        node!({"kind":"One","args":{"kind":"EventSubject"}})
    );

    // The current event alone proves "it" is the source after this edit.
    args["event"]["Object"]["objects"]["args"] = node!({"kind":"Source"});
    let own = "If this creature would be destroyed, regenerate it.";
    assert_eq!(printed(&host), own);
    let frame = compositional(own);
    let op = &frame[0]["args"]["body"]["instructions"][0]["args"]["operation"];
    assert_eq!(op["args"]["objects"]["args"]["kind"], "Source");
}

#[test]
fn pronouns_in_the_replacement_refer_to_the_pending_player() {
    for (event, they, third, kind) in [
        ("draw a card", "draw two cards", "draws two cards", "Draw"),
        (
            "lose life",
            "lose that much life plus 1",
            "loses that much life plus 1",
            "LoseLife",
        ),
    ] {
        let start = format!("If an opponent would {event},");
        let mut frame = compositional(&format!("{start} they {they} instead."));
        assert_eq!(
            frame,
            compositional(&format!("{start} that player {third} instead."))
        );
        let args = &mut frame[0]["args"];
        assert_eq!(args["event"]["Player"]["players"]["kind"], "OpponentsOf");
        let steps = &mut args["body"]["instructions"];
        assert_eq!(steps[0]["args"]["operation"]["args"]["change"], "Cancel");
        let op = &mut steps[1]["args"]["operation"];
        assert_eq!(op["kind"], kind);
        assert_eq!(op["args"]["players"]["args"]["kind"], "EventSubject");
        let amount = &mut op["args"]["amount"];
        if kind == "LoseLife" {
            assert_eq!(amount["kind"], "Add");
            assert_eq!(amount["args"][0]["kind"], "EventAmount");
            amount["args"][1]["args"] = node!(3);
            let text = printed_types(&frame, &["Enchantment"]);
            assert!(text.contains("plus 3"), "{text}");
        }
    }
}

#[test]
fn token_multipliers_preserve_who_creates_and_who_controls() {
    for (event, outcome, creator, controller, effect) in [
        (
            "you would create one or more tokens",
            "create twice that many of those tokens",
            true,
            false,
            false,
        ),
        (
            "one or more tokens would be created under your control",
            "twice that many of those tokens are created",
            false,
            true,
            false,
        ),
        (
            "an effect would create one or more tokens under your control",
            "it creates twice that many of those tokens",
            false,
            true,
            true,
        ),
    ] {
        let mut frame = compositional(&format!("If {event}, {outcome} instead."));
        let args = &mut frame[0]["args"];
        let tokens = &args["event"]["Tokens"];
        for (role, bound) in [("creators", creator), ("controllers", controller)] {
            if bound {
                assert_eq!(tokens[role]["args"]["kind"], "AbilityController");
            } else {
                assert!(tokens[role].is_null());
            }
        }
        assert_eq!(tokens["effect_only"], effect);
        let change = &mut args["body"]["instructions"][0]["args"]["operation"]["args"]["change"];
        assert_eq!(change["ReplaceTokens"]["copies"], 2);
        change["ReplaceTokens"]["copies"] = node!(3);
        let text = printed_types(&frame, &["Enchantment"]);
        assert!(text.contains("three times"), "{text}");
    }
}

#[test]
fn the_source_of_mana_is_distinct_from_the_player_tapping_it() {
    let frame = compositional(
        "If a land you control would be tapped for mana, it produces twice as much of that mana instead.",
    );
    let mana = &frame[0]["args"]["event"]["ProduceMana"];
    assert!(mana["by"].is_null());
    let sources = &mana["sources"]["args"];
    assert_eq!(sources[0]["args"], "Land");
    assert_eq!(sources[1]["kind"], "ControlledBy");
    assert_eq!(sources[1]["args"]["args"]["kind"], "AbilityController");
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

#[test]
fn scrying_before_an_exploration_keeps_the_explorer() {
    let text =
        "If a creature you control would explore, instead you scry 1, then that creature explores.";
    let mut frame = compositional(text);
    let args = &mut frame[0]["args"];
    assert_eq!(args["event"]["Object"]["event"], "Explores");
    let body = &mut args["body"]["instructions"];
    let explore = &body[2]["args"]["operation"]["args"];
    assert_eq!(
        explore["action"]["Explore"]["object"]["kind"],
        "EventSubject"
    );
    assert_eq!(explore["actor"]["args"]["kind"], "AbilityController");
    let scry = &mut body[1]["args"]["operation"];
    assert_eq!(scry["kind"], "Scry");
    scry["args"]["amount"]["args"] = node!(3);
    assert_eq!(
        printed_types(&frame, &["Enchantment"]),
        text.replace("scry 1", "scry 3")
    );
}
