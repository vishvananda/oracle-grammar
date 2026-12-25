//! Another player can stop an action by paying, and any price fits any action. Most
//! sentences here are on no card.
use super::{compositional, printed, printed_types};
use crate::model::value::{Value, node, to_value};

fn readings(text: &str) -> Vec<Value> {
    let types = ["Creature".to_string()];
    crate::test_support::engine()
        .parse_types("Test Card", text, &types)
        .map(|parsed| {
            parsed
                .readings
                .iter()
                .map(|r| to_value(r).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

fn only(text: &str) -> String {
    let readings = readings(text);
    assert_eq!(readings.len(), 1, "{text}");
    readings[0].to_string()
}

/// Each price as "its controller ..." says it and as "they ..." says it.
const PRICES: [(&str, &str); 16] = [
    ("pays {2}", "pay {2}"),
    ("has you draw a card", "have you draw a card"),
    ("pays 3 life", "pay 3 life"),
    ("pays {1} and 2 life", "pay {1} and 2 life"),
    ("pays {B} or {3}", "pay {B} or {3}"),
    ("discards a card", "discard a card"),
    ("mills two cards", "mill two cards"),
    ("discards an artifact card", "discard an artifact card"),
    ("discards two land cards", "discard two land cards"),
    ("discards a card at random", "discard a card at random"),
    (
        "mills three cards or discards a creature card",
        "mill three cards or discard a creature card",
    ),
    (
        "discards two land cards or mills a card",
        "discard two land cards or mill a card",
    ),
    (
        "discards two cards at random or pays 3 life",
        "discard two cards at random or pay 3 life",
    ),
    (
        "sacrifices a creature of their choice",
        "sacrifice a creature of their choice",
    ),
    (
        "discards a card or pays 3 life",
        "discard a card or pay 3 life",
    ),
    (
        "sacrifices a nonland permanent of their choice or discards a card",
        "sacrifice a nonland permanent of their choice or discard a card",
    ),
];

#[test]
fn the_controller_of_what_is_affected_pays_any_price() {
    for action in [
        "counter target spell",
        "counter target activated or triggered ability",
        "destroy target creature",
        "tap target creature",
        "gain control of target artifact",
        "return target creature to its owner's hand",
    ] {
        for (price, _) in PRICES {
            let read = only(&format!(
                "When this creature enters, {action} unless its controller {price}."
            ));
            assert!(read.contains("PaymentChosen"), "{action}: {price}");
        }
    }
}

#[test]
fn a_price_can_define_its_x() {
    for action in ["Counter target spell", "Destroy target creature"] {
        only(&format!(
            "{{T}}: {action} unless its controller pays {{X}}, where X is the number of \
             artifacts you control."
        ));
    }
}

#[test]
fn a_named_player_pays_the_same_prices() {
    for (that_player, they) in PRICES {
        for action in ["loses 3 life", "discards two cards", "mills four cards"] {
            let start = format!("When this creature enters, target opponent {action} unless ");
            let named = only(&format!("{start}that player {that_player}."));
            assert_eq!(
                named,
                only(&format!("{start}they {they}.")),
                "{action}: {they}"
            );
        }
    }
}

#[test]
fn each_player_decides_alone() {
    let start = "At the beginning of your end step, each opponent loses 3 life unless ";
    for (that_player, they) in PRICES {
        let each = only(&format!("{start}they {they}."));
        assert!(each.contains("ForEachPlayer"), "{they}");
        if that_player == "sacrifices a creature of their choice" {
            continue;
        }
        assert_eq!(
            each,
            only(&format!("{start}that player {that_player}.")),
            "{they}"
        );
    }
}

#[test]
fn the_controller_of_a_countered_spell_pays_not_yours() {
    let read = only(
        "Whenever this creature becomes the target of a spell an opponent controls, counter \
         that spell unless its controller pays 3 life.",
    );
    assert!(read.contains("EventStackObject"), "{read}");
}

#[test]
fn an_offer_comes_after_the_payment() {
    let read = only(
        "Whenever an opponent casts a spell, you may draw a card unless that player \
                     sacrifices a creature of their choice.",
    );
    let (payment, offer) = (read.find("PayCost"), read.find("Optional"));
    assert!(payment < offer, "{read}");
}

#[test]
fn a_restriction_with_a_price_is_a_tax() {
    let text = "Whenever this creature attacks, it can't be blocked this turn unless defending \
                player pays 3 life.";
    assert!(readings(text).is_empty(), "{text}");
}

#[test]
fn payer_actor_and_damage_source_are_separate_operands() {
    let start = "When this creature enters, target opponent loses 3 life unless ";
    let frame = compositional(&format!("{start}they have you draw a card."));
    let payment = &frame[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"];
    assert_eq!(payment["player"]["kind"], "Target");
    let action = &payment["cost"]["parts"][0]["PlayerAction"];
    assert_eq!(action["player"]["kind"], "AbilityController");
    let draw = &action["body"]["instructions"][0]["args"]["operation"];
    assert_eq!(draw["kind"], "Draw");
    assert_eq!(draw["args"]["players"]["args"], action["player"]);

    let end = "this creature deal 3 damage to them.";
    let frame = compositional(&format!("{start}they have {end}"));
    assert_eq!(
        frame,
        compositional(&format!("{start}that player has {end}"))
    );
    let payment = &frame[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"];
    let action = &payment["cost"]["parts"][0]["PlayerAction"];
    assert_eq!(payment["player"], action["player"]);
    let damage = &action["body"]["instructions"][0]["args"]["operation"]["args"];
    assert_eq!(damage["source"]["kind"], "Source");
    assert_eq!(damage["recipients"]["args"]["args"], payment["player"]);
}

#[test]
fn alternative_actions_retain_their_own_counts_and_filters() {
    let mut frame = compositional(
        "When this creature enters, target opponent loses 3 life unless they mill three cards or discard a creature card.",
    );
    let steps = &mut frame[0]["args"]["body"]["instructions"];
    let payer = steps[0]["args"]["operation"]["args"]["player"].clone();
    assert_eq!(payer["kind"], "Target");
    let loss = &steps[1]["args"]["then"]["instructions"][0]["args"]["operation"];
    assert_eq!(loss["args"]["players"]["args"], payer);
    let payment = &mut steps[0]["args"]["operation"]["args"];
    let options = &mut payment["cost"]["parts"][0]["Choice"];
    assert_eq!(options[0]["parts"][0]["Mill"]["count"]["args"], 3);
    let discard = &options[1]["parts"][0]["Discard"];
    assert_eq!(discard["count"]["args"], 1);
    assert_eq!(
        discard["filter"],
        node!({"kind":"CardType","args":"Creature"})
    );
    options[0]["parts"][0]["Mill"]["count"]["args"] = node!(5);
    let text = printed(&frame);
    assert!(text.contains("five cards"), "{text}");
}

#[test]
fn a_counter_price_uses_the_current_targets_controller_throughout() {
    for (price, zone) in [
        ("discards their hand", "Hand"),
        ("exiles all cards from their graveyard", "Graveyard"),
    ] {
        let text = format!(
            "Tap target creature. Counter target activated or triggered ability unless its controller {price}."
        );
        let frame = compositional(&text);
        let steps = &frame[0]["args"]["body"]["instructions"];
        let pay = &steps[1]["args"]["operation"]["args"];
        let player = &pay["player"];
        assert_eq!(player["kind"], "ControllerOf");
        assert_eq!(player["args"]["args"]["slot"], 1);
        let counter = &steps[2]["args"]["then"]["instructions"][0]["args"]["operation"];
        assert_eq!(counter["kind"], "Counter");
        assert_eq!(counter["args"]["objects"]["args"], player["args"]);
        let part = &pay["cost"]["parts"][0];
        let cards = if zone == "Hand" {
            let actor = &part["PlayerAction"];
            assert_eq!(&actor["player"], player);
            let discard = &actor["body"]["instructions"][0]["args"]["operation"];
            assert_eq!(&discard["args"]["players"]["args"], player);
            &discard["args"]["amount"]["args"]
        } else {
            &part["Move"]["selections"][0]["objects"]
        };
        let scope = &cards["args"]["scope"]["Players"];
        assert_eq!(scope["zone"], zone);
        assert_eq!(&scope["players"]["args"], player);
        assert!(printed_types(&frame, &["Instant"]).contains(price));
        let named = format!(
            "Whenever an opponent casts a spell, counter that spell unless its controller {price}."
        );
        assert!(readings(&named).is_empty(), "{named}");
    }
}
