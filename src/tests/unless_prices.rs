//! Another player can stop an action by paying, and any price fits any action. Most
//! sentences here are on no card.
use crate::model::value::{Value, to_value};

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
const PRICES: [(&str, &str); 9] = [
    ("pays {2}", "pay {2}"),
    ("has you draw a card", "have you draw a card"),
    ("pays 3 life", "pay 3 life"),
    ("pays {1} and 2 life", "pay {1} and 2 life"),
    ("pays {B} or {3}", "pay {B} or {3}"),
    ("discards a card", "discard a card"),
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
    for (_, they) in PRICES {
        let read = only(&format!(
            "At the beginning of your end step, each opponent loses 3 life unless they {they}."
        ));
        assert!(read.contains("ForEachPlayer"), "{they}");
    }
    let start = "At the beginning of your end step, each opponent loses 3 life unless ";
    for (that_player, they) in PRICES
        .into_iter()
        .filter(|(p, _)| p.contains("s a") && p.contains(" or "))
    {
        let named = only(&format!("{start}that player {that_player}."));
        assert_eq!(named, only(&format!("{start}they {they}.")), "{they}");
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
    let frame = super::compositional(&format!("{start}they have you draw a card."));
    let payment = &frame[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"];
    assert_eq!(payment["player"]["kind"], "Target");
    let action = &payment["cost"]["parts"][0]["PlayerAction"];
    assert_eq!(action["player"]["kind"], "AbilityController");
    let draw = &action["body"]["instructions"][0]["args"]["operation"];
    assert_eq!(draw["kind"], "Draw");
    assert_eq!(draw["args"]["players"]["args"], action["player"]);

    let end = "this creature deal 3 damage to them.";
    let frame = super::compositional(&format!("{start}they have {end}"));
    assert_eq!(
        frame,
        super::compositional(&format!("{start}that player has {end}"))
    );
    let payment = &frame[0]["args"]["body"]["instructions"][0]["args"]["operation"]["args"];
    let action = &payment["cost"]["parts"][0]["PlayerAction"];
    assert_eq!(payment["player"], action["player"]);
    let damage = &action["body"]["instructions"][0]["args"]["operation"]["args"];
    assert_eq!(damage["source"]["kind"], "Source");
    assert_eq!(damage["recipients"]["args"]["args"], payment["player"]);
}
